//! GitHub 同步后端（Contents API，token 认证）。
//!
//! 与原版 `GitHubConService.cs` 的关系：原版把数据存进私有仓库 `LavcodeStorage`
//! 的 **Issues + Comments**（Issue=表、Comment=行，四张“表”Folder/Password/Icon/
//! KeyValuePair）；本后端改为在仓库中存**单个文件**（如 `Lavcode/sync1.lc`），
//! 文件级语义与 WebDAV 后端一致，适合 LAVCODE2 备份文件同步。实体级
//! Issue=表/Comment=行模型属后续 git crate 的立项范围（见 `docs/sync-backends.md`）。
//!
//! ## Gitee
//! 未实现。差异点与后续接入方式见 `docs/sync-backends.md` §Gitee。
//!
//! ## 并发语义
//! Contents API 的更新/删除必须携带当前 blob `sha`：本后端先 GET 取 sha 再
//! PUT/DELETE，若并发修改导致 sha 过期，GitHub 返回 409 →
//! [`SyncError::RemoteChanged`](crate::error::SyncError::RemoteChanged)，
//! 不会静默覆盖（服务端乐观并发，弥补客户端 stat→upload 的 TOCTOU 窗口）。

use async_trait::async_trait;
use base64::Engine as _;
use reqwest::{Client, Method, StatusCode};
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;

use crate::backend::{RemoteVersion, SyncBackend, normalized_remote_path};
use crate::error::{Result, SyncError};

/// 默认 GitHub API 地址。
pub const DEFAULT_API_BASE: &str = "https://api.github.com";

/// GitHub 后端配置。
#[derive(Debug, Clone)]
pub struct GithubConfig {
    /// Personal Access Token（需目标仓库的读写权限）。
    pub token: SecretString,
    /// 仓库所有者。
    pub owner: String,
    /// 仓库名（原版会自动创建私有仓库 `LavcodeStorage`；这里由调用方提供）。
    pub repo: String,
    /// API 基地址；`None` = [`DEFAULT_API_BASE`]。
    /// GitHub Enterprise 可指向自有实例，测试可指向打桩服务器。
    pub api_base: Option<String>,
}

/// GitHub Contents API 文件级同步后端。
#[derive(Clone, Debug)]
pub struct GithubBackend {
    client: Client,
    config: GithubConfig,
}

/// Contents API 的文件条目（只取需要的字段；大文件时 content 可能为空）。
#[derive(Debug, Deserialize)]
struct ContentsEntry {
    /// base64 内容（可能含换行）。
    #[serde(default)]
    content: String,
    /// 编码（正常为 `"base64"`；超出 API 限制时为其他值且 content 为空）。
    #[serde(default)]
    encoding: String,
    /// blob SHA（更新/删除必携）。
    #[serde(default)]
    sha: Option<String>,
    /// 文件字节数（仅用于错误信息）。
    #[serde(default)]
    size: u64,
}

impl GithubBackend {
    /// 用默认 reqwest 客户端构造（默认 TLS 栈为 rustls）。
    pub fn new(config: GithubConfig) -> Result<Self> {
        Self::with_client(Client::new(), config)
    }

    /// 用自定义客户端构造（测试可禁代理/设超时）。
    pub fn with_client(client: Client, config: GithubConfig) -> Result<Self> {
        if config.owner.trim().is_empty() || config.repo.trim().is_empty() {
            return Err(SyncError::InvalidConfig("owner / repo 不能为空".into()));
        }
        Ok(Self { client, config })
    }

    /// 配置只读引用。
    pub fn config(&self) -> &GithubConfig {
        &self.config
    }

    fn contents_url(&self, remote_path: &str) -> Result<String> {
        let path = normalized_remote_path(remote_path)?;
        let base = self
            .config
            .api_base
            .as_deref()
            .unwrap_or(DEFAULT_API_BASE)
            .trim_end_matches('/');
        Ok(format!(
            "{base}/repos/{}/{}/contents/{}",
            self.config.owner, self.config.repo, path
        ))
    }

    fn request(&self, method: Method, url: &str) -> reqwest::RequestBuilder {
        self.client
            .request(method, url)
            .bearer_auth(self.config.token.expose_secret())
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            // GitHub 要求所有 API 请求携带 User-Agent，否则 403。
            .header(reqwest::header::USER_AGENT, "Lavcode-Linux/0.1")
            .header("X-GitHub-Api-Version", "2022-11-28")
    }

    /// 仓库预检：存在、Token 可访问、且已有提交。
    ///
    /// 空仓库无法用 Contents API 创建第一个文件（GitHub 返回 404），
    /// 这里提前给出可操作的错误，而不是把 404 原样抛给用户。
    pub async fn ensure_repo_ready(&self) -> Result<()> {
        let base = self
            .config
            .api_base
            .as_deref()
            .unwrap_or(DEFAULT_API_BASE)
            .trim_end_matches('/');
        let repo_url = format!("{base}/repos/{}/{}", self.config.owner, self.config.repo);
        let resp = self.request(Method::GET, &repo_url).send().await?;
        let status = resp.status();
        if status == StatusCode::NOT_FOUND {
            return Err(SyncError::NotFound(format!(
                "仓库 {}/{} 不存在，或 Token 无权访问（私有仓库需要 repo / Contents 权限）",
                self.config.owner, self.config.repo
            )));
        }
        if !status.is_success() {
            return Err(error_from(resp, "GET repo 仓库检查").await);
        }

        // 空仓库的 commits 端点返回 409 "Git Repository is empty."
        let commits_url = format!("{repo_url}/commits?per_page=1");
        let resp = self.request(Method::GET, &commits_url).send().await?;
        match resp.status() {
            s if s.is_success() => Ok(()),
            StatusCode::CONFLICT => Err(SyncError::InvalidConfig(
                "仓库是空的：请先在 GitHub 网页端添加一个 README 初始化仓库，再上传".into(),
            )),
            StatusCode::NOT_FOUND => Err(SyncError::NotFound("仓库不存在或 Token 无权访问".into())),
            _ => Err(error_from(resp, "GET commits 仓库检查").await),
        }
    }

    /// 取当前文件条目；404 → `None`。
    async fn get_entry(&self, remote_path: &str) -> Result<Option<ContentsEntry>> {
        let url = self.contents_url(remote_path)?;
        let resp = self.request(Method::GET, &url).send().await?;
        let status = resp.status();
        if status.is_success() {
            return Ok(Some(resp.json().await?));
        }
        if status == StatusCode::NOT_FOUND {
            // 404 是正常探测结果，不消费响应体。
            return Ok(None);
        }
        Err(error_from(resp, "GET contents").await)
    }
}

#[async_trait]
impl SyncBackend for GithubBackend {
    async fn upload(&self, remote_path: &str, data: &[u8]) -> Result<()> {
        let url = self.contents_url(remote_path)?;
        // 已存在则携 sha 更新（服务端乐观并发：sha 过期 → 409，拒绝覆盖）。
        let sha = self
            .get_entry(remote_path)
            .await?
            .and_then(|entry| entry.sha);
        let mut body = serde_json::json!({
            "message": format!("lavcode-sync: upload {remote_path}"),
            "content": base64::engine::general_purpose::STANDARD.encode(data),
        });
        if let Some(sha) = sha {
            body["sha"] = serde_json::json!(sha);
        }
        let resp = self.request(Method::PUT, &url).json(&body).send().await?;
        let status = resp.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(error_from(resp, "PUT contents 上传").await)
        }
    }

    async fn download(&self, remote_path: &str) -> Result<Vec<u8>> {
        let entry = self
            .get_entry(remote_path)
            .await?
            .ok_or_else(|| SyncError::NotFound(remote_path.to_string()))?;
        decode_content(&entry)
    }

    async fn exists(&self, remote_path: &str) -> Result<bool> {
        Ok(self.get_entry(remote_path).await?.is_some())
    }

    async fn delete(&self, remote_path: &str) -> Result<()> {
        let url = self.contents_url(remote_path)?;
        let Some(entry) = self.get_entry(remote_path).await? else {
            return Ok(()); // 幂等：已不存在 = 删除目的已达成。
        };
        let Some(sha) = entry.sha else {
            return Err(SyncError::HttpStatus {
                status: 422,
                context: "Contents 响应缺少 sha 字段，无法删除".into(),
            });
        };
        let body = serde_json::json!({
            "message": format!("lavcode-sync: delete {remote_path}"),
            "sha": sha,
        });
        let resp = self
            .request(Method::DELETE, &url)
            .json(&body)
            .send()
            .await?;
        let status = resp.status();
        match status {
            s if s.is_success() => Ok(()),
            StatusCode::NOT_FOUND => Ok(()),
            _ => Err(error_from(resp, "DELETE contents 删除").await),
        }
    }

    async fn stat(&self, remote_path: &str) -> Result<Option<RemoteVersion>> {
        match self.get_entry(remote_path).await? {
            None => Ok(None),
            Some(entry) => entry
                .sha
                .map(|sha| Some(RemoteVersion::Sha(sha)))
                .ok_or_else(|| {
                    SyncError::Unsupported("Contents 响应缺少 sha，无法提供版本快照".into())
                }),
        }
    }
}

/// 解码 Contents API 的 content 字段。
fn decode_content(entry: &ContentsEntry) -> Result<Vec<u8>> {
    if entry.encoding != "base64" {
        return Err(SyncError::Unsupported(format!(
            "Contents API 未返回 base64 内容（encoding={:?}，size={}）：\
             文件可能超出该 API 单文件限制，需改走 Git Blob API（未实现）",
            entry.encoding, entry.size
        )));
    }
    // GitHub 返回的 base64 可能含换行，先压缩再解码。
    let compact: String = entry
        .content
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    Ok(base64::engine::general_purpose::STANDARD.decode(compact)?)
}

/// 非成功响应 → 语义化错误（限速 / 认证 / 409 冲突 / 其他带响应体摘要）。
async fn error_from(resp: reqwest::Response, context: &str) -> SyncError {
    let status = resp.status();
    if status == StatusCode::TOO_MANY_REQUESTS {
        return SyncError::RateLimited;
    }
    if status == StatusCode::FORBIDDEN {
        let remaining = resp
            .headers()
            .get("x-ratelimit-remaining")
            .and_then(|v| v.to_str().ok());
        if remaining == Some("0") {
            return SyncError::RateLimited;
        }
        let body = resp.text().await.unwrap_or_default();
        return SyncError::Unauthorized(format!("{context}：HTTP 403 {}", summarize(&body)));
    }
    if status == StatusCode::CONFLICT {
        // sha 过期：并发修改被服务端拒绝。
        return SyncError::RemoteChanged {
            expected: "提交的 blob sha".into(),
            actual: "服务端当前 sha（409 Conflict）".into(),
        };
    }
    let body = resp.text().await.unwrap_or_default();
    SyncError::HttpStatus {
        status: status.as_u16(),
        context: format!("{context}：{}", summarize(&body)),
    }
}

/// 截取响应体前 200 字符作为错误上下文（避免超长 body 进错误消息）。
fn summarize(body: &str) -> String {
    let trimmed: String = body.chars().take(200).collect();
    if trimmed.is_empty() {
        "(无响应体)".to_string()
    } else {
        trimmed
    }
}
