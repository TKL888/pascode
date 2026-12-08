//! WebDAV 同步后端（HTTP Basic Auth）。
//!
//! 对应原版 `Modules/SqliteSync/SyncHelper/DavSyncHelper.cs`：远端固定文件
//! `{base_url}/Lavcode/sync1.lc`；原版 `Init()` 用 `MKCOL` 创建远端目录以验证
//! 凭据；`GET` 下载、`PUT` 上传。预设网盘（坚果云 `https://dav.jianguoyun.com/dav`、
//! Box、Yandex、4Shared、自定义 URL）只是 base_url 的差别。
//!
//! ## 与原版的差异（有意为之，详见 `docs/sync-backends.md`）
//! - 原版上传按 128KB 分块（UWP `HttpWebRequest` 的限制）；这里整包一次请求
//!   （带 `Content-Length`），由 hyper 负责传输，语义一致。
//! - `delete` 幂等：原版没有删除操作；这里 404 也视为成功，便于同步清理。
//! - `exists` / `stat` 用 `HEAD`：服务器不支持（405/501）时返回
//!   [`SyncError::Unsupported`](crate::error::SyncError::Unsupported)，
//!   不静默下载整个文件来探测。

use async_trait::async_trait;
use reqwest::{Client, Method, StatusCode};
use secrecy::{ExposeSecret, SecretString};

use crate::backend::{RemoteVersion, SyncBackend, normalized_remote_path};
use crate::error::{Result, SyncError};

/// WebDAV 后端配置（对应原版 DavAccount / DavPassword + 网盘 URL）。
#[derive(Debug, Clone)]
pub struct WebDavConfig {
    /// WebDAV 服务根 URL，例如 `https://dav.jianguoyun.com/dav`。
    pub base_url: String,
    /// WebDAV 账号。
    pub username: String,
    /// WebDAV 密码（`SecretString`：Debug 脱敏、drop 清零）。
    pub password: SecretString,
}

/// WebDAV 同步后端。
#[derive(Clone, Debug)]
pub struct WebDavBackend {
    client: Client,
    config: WebDavConfig,
}

impl WebDavBackend {
    /// 用默认 reqwest 客户端构造（默认 TLS 栈为 rustls，不依赖 OpenSSL）。
    pub fn new(config: WebDavConfig) -> Result<Self> {
        Self::with_client(Client::new(), config)
    }

    /// 用自定义客户端构造（测试可禁代理/设超时；应用层可注入连接池配置）。
    pub fn with_client(client: Client, config: WebDavConfig) -> Result<Self> {
        if !config.base_url.starts_with("http://") && !config.base_url.starts_with("https://") {
            return Err(SyncError::InvalidConfig(format!(
                "base_url 必须以 http:// 或 https:// 开头：{}",
                config.base_url
            )));
        }
        Ok(Self { client, config })
    }

    /// 配置只读引用。
    pub fn config(&self) -> &WebDavConfig {
        &self.config
    }

    /// 原版 `DavSyncHelper.Init()` 的等价行为：`MKCOL` 创建远端目录。
    ///
    /// 用于验证凭据（401/403 → [`SyncError::Unauthorized`]）；
    /// 目录已存在（405/409）视为成功。
    pub async fn ensure_remote_dir(&self, dir_path: &str) -> Result<()> {
        let url = join_url(&self.config.base_url, dir_path)?;
        let resp = self
            .request(
                // MKCOL 是 RFC 7230 合法方法 token，编译期常量不会失败。
                Method::from_bytes(b"MKCOL").expect("MKCOL 为合法方法 token，from_bytes 不会失败"),
                &url,
            )
            .send()
            .await?;
        match resp.status() {
            s if s.is_success() => Ok(()),
            // 405/409：目录已存在（或服务器不允许再建）——初始化目的已达成。
            StatusCode::METHOD_NOT_ALLOWED | StatusCode::CONFLICT => Ok(()),
            s => Err(status_error(s, "MKCOL 创建远端目录")),
        }
    }

    fn request(&self, method: Method, url: &str) -> reqwest::RequestBuilder {
        self.client.request(method, url).basic_auth(
            &self.config.username,
            Some(self.config.password.expose_secret()),
        )
    }
}

#[async_trait]
impl SyncBackend for WebDavBackend {
    async fn upload(&self, remote_path: &str, data: &[u8]) -> Result<()> {
        let url = join_url(&self.config.base_url, remote_path)?;
        let resp = self
            .request(Method::PUT, &url)
            .body(data.to_vec())
            .send()
            .await?;
        let status = resp.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(status_error(status, "PUT 上传"))
        }
    }

    async fn download(&self, remote_path: &str) -> Result<Vec<u8>> {
        let url = join_url(&self.config.base_url, remote_path)?;
        let resp = self.request(Method::GET, &url).send().await?;
        let status = resp.status();
        if status.is_success() {
            Ok(resp.bytes().await?.to_vec())
        } else {
            Err(status_error(status, "GET 下载"))
        }
    }

    async fn exists(&self, remote_path: &str) -> Result<bool> {
        let url = join_url(&self.config.base_url, remote_path)?;
        let resp = self.request(Method::HEAD, &url).send().await?;
        match resp.status() {
            s if s.is_success() => Ok(true),
            StatusCode::NOT_FOUND => Ok(false),
            StatusCode::METHOD_NOT_ALLOWED | StatusCode::NOT_IMPLEMENTED => Err(
                SyncError::Unsupported("服务器不支持 HEAD，无法判断存在性".into()),
            ),
            s => Err(status_error(s, "HEAD 存在性检查")),
        }
    }

    async fn delete(&self, remote_path: &str) -> Result<()> {
        let url = join_url(&self.config.base_url, remote_path)?;
        let resp = self.request(Method::DELETE, &url).send().await?;
        match resp.status() {
            s if s.is_success() => Ok(()),
            // 幂等语义：目标已不存在 = 删除目的已达成。
            StatusCode::NOT_FOUND => Ok(()),
            s => Err(status_error(s, "DELETE 删除")),
        }
    }

    async fn stat(&self, remote_path: &str) -> Result<Option<RemoteVersion>> {
        let url = join_url(&self.config.base_url, remote_path)?;
        let resp = self.request(Method::HEAD, &url).send().await?;
        match resp.status() {
            s if s.is_success() => {
                let headers = resp.headers();
                if let Some(etag) = headers
                    .get(reqwest::header::ETAG)
                    .and_then(|v| v.to_str().ok())
                {
                    return Ok(Some(RemoteVersion::Etag(etag.to_owned())));
                }
                if let Some(lm) = headers
                    .get(reqwest::header::LAST_MODIFIED)
                    .and_then(|v| v.to_str().ok())
                {
                    return Ok(Some(RemoteVersion::LastModified(lm.to_owned())));
                }
                Err(SyncError::Unsupported(
                    "响应缺少 ETag / Last-Modified 头，无法提供版本快照".into(),
                ))
            }
            StatusCode::NOT_FOUND => Ok(None),
            s => Err(status_error(s, "HEAD 版本快照")),
        }
    }
}

/// 拼接 base_url 与远程路径（路径校验见 [`normalized_remote_path`]）。
fn join_url(base_url: &str, remote_path: &str) -> Result<String> {
    let path = normalized_remote_path(remote_path)?;
    Ok(format!("{}/{}", base_url.trim_end_matches('/'), path))
}

/// HTTP 状态码 → 语义化错误。
fn status_error(status: StatusCode, context: &str) -> SyncError {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
            SyncError::Unauthorized(format!("{context}：HTTP {status}"))
        }
        StatusCode::NOT_FOUND => SyncError::NotFound(context.to_string()),
        s => SyncError::HttpStatus {
            status: s.as_u16(),
            context: context.to_string(),
        },
    }
}
