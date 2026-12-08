//! 同步后端抽象：[`SyncBackend`] trait 与 [`RemoteVersion`] 版本快照。

use async_trait::async_trait;

use crate::error::{Result, SyncError};

/// 远程文件版本快照，用于冲突检测（见 [`crate::conflict`]）。
///
/// 各后端取自己最可靠的版本标识：WebDAV 用 ETag（退化到 Last-Modified），
/// GitHub 用 blob SHA。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RemoteVersion {
    /// WebDAV `ETag` 响应头。
    Etag(String),
    /// GitHub Contents API 的 blob SHA。
    Sha(String),
    /// `Last-Modified` 响应头（无 ETag 时的退化）。
    LastModified(String),
}

impl RemoteVersion {
    /// 版本种类标识（`"etag"` / `"sha"` / `"last-modified"`）。
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Etag(_) => "etag",
            Self::Sha(_) => "sha",
            Self::LastModified(_) => "last-modified",
        }
    }

    /// 版本值。
    pub fn value(&self) -> &str {
        match self {
            Self::Etag(v) | Self::Sha(v) | Self::LastModified(v) => v,
        }
    }
}

impl std::fmt::Display for RemoteVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}={}", self.kind(), self.value())
    }
}

/// 文件级同步后端的最小抽象。
///
/// 设计要点：
/// - 所有方法为 async 且 Future 为 `Send`，可直接交给 `tokio::spawn`
///   （架构决策 §5.1：网络层 async、业务核心保持同步）。
/// - 在任务的四个最小方法之外增加了 [`SyncBackend::stat`]：冲突检测
///   （[`crate::conflict`]）需要版本快照，两个后端都能以近零成本提供
///   （HEAD 响应头 / Contents API 的 sha 字段）。
/// - [`SyncBackend::delete`] 语义为幂等：删除不存在的路径也返回 `Ok`。
#[async_trait]
pub trait SyncBackend: Send + Sync {
    /// 上传（整体覆盖）文件内容。
    async fn upload(&self, remote_path: &str, data: &[u8]) -> Result<()>;

    /// 下载整个文件内容；不存在时返回
    /// [`SyncError::NotFound`](crate::error::SyncError::NotFound)。
    async fn download(&self, remote_path: &str) -> Result<Vec<u8>>;

    /// 远程路径是否存在。
    async fn exists(&self, remote_path: &str) -> Result<bool>;

    /// 删除远程路径；幂等（删除不存在的路径返回 `Ok`）。
    async fn delete(&self, remote_path: &str) -> Result<()>;

    /// 版本快照：`Some(version)` = 存在且可确定版本；`None` = 不存在。
    ///
    /// 服务器无法提供任何可用版本标识时返回
    /// [`SyncError::Unsupported`](crate::error::SyncError::Unsupported)——
    /// 由调用方决定降级为“盲覆盖”还是提示用户，库内不静默吞掉不确定性。
    async fn stat(&self, remote_path: &str) -> Result<Option<RemoteVersion>>;
}

/// 规范化并校验远程路径：去掉首尾 `/`，拒绝空路径与 `..` 段。
///
/// 路径按原样拼入 URL（不做百分号编码），调用方需保证路径字符 URL-safe
/// （原版固定路径 `Lavcode/sync1.lc` 满足此约束）。
pub(crate) fn normalized_remote_path(remote_path: &str) -> Result<String> {
    let path = remote_path.trim_matches('/');
    if path.is_empty() {
        return Err(SyncError::InvalidConfig("remote_path 不能为空".into()));
    }
    if path.split('/').any(|seg| seg == "..") {
        return Err(SyncError::InvalidConfig(format!(
            "remote_path 不能包含 `..` 段：{remote_path}"
        )));
    }
    Ok(path.to_owned())
}
