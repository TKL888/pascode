//! 同步层错误类型。
//!
//! 库层错误统一用 [`SyncError`]（thiserror），携带足够上下文以便定位与展示；
//! 应用层（GUI/CLI）可自行包装为 anyhow，但库内不使用 anyhow 吞掉上下文（规范 A2）。

use thiserror::Error;

/// lavcode-sync 统一错误类型。
#[derive(Debug, Error)]
pub enum SyncError {
    /// HTTP 传输层失败（DNS、连接、TLS、超时等）。
    #[error("HTTP 请求失败：{0}")]
    Http(#[from] reqwest::Error),

    /// 服务端返回了非成功的 HTTP 状态码（已按语义分流到更具体的变体）。
    #[error("服务端返回 HTTP {status}（{context}）")]
    HttpStatus {
        /// HTTP 状态码。
        status: u16,
        /// 操作上下文（含服务端响应体摘要，便于定位）。
        context: String,
    },

    /// 远程资源不存在（404）。
    #[error("远程资源不存在：{0}")]
    NotFound(String),

    /// 认证失败或权限不足（401/403，非限速场景）。
    #[error("认证失败或权限不足：{0}")]
    Unauthorized(String),

    /// API 调用配额耗尽（429，或 403 且 `X-RateLimit-Remaining: 0`）。
    #[error("触发限速：API 调用配额耗尽，请稍后重试")]
    RateLimited,

    /// 远程文件自版本快照后已被修改，保守策略拒绝自动覆盖。
    ///
    /// 由 [`crate::conflict::upload_conservative`] 或 GitHub 服务端 sha 校验
    /// （PUT 携带过期 sha → 409）产生。
    #[error("远程已被修改，拒绝自动覆盖（期望 {expected}，实际 {actual}）")]
    RemoteChanged {
        /// 期望的版本描述。
        expected: String,
        /// 实际的版本描述。
        actual: String,
    },

    /// 服务器不支持所需的操作（如 HEAD/ETag 缺失、超出 Contents API 单文件限制）。
    #[error("不支持的操作：{0}")]
    Unsupported(String),

    /// 非法配置或远程路径。
    #[error("非法配置：{0}")]
    InvalidConfig(String),

    /// 响应体 JSON 解析失败。
    #[error("JSON 解析错误：{0}")]
    Json(#[from] serde_json::Error),

    /// Base64 解码失败（GitHub Contents API 的 content 字段）。
    #[error("Base64 解码失败：{0}")]
    Base64(#[from] base64::DecodeError),

    /// IO 错误。
    #[error("IO 错误：{0}")]
    Io(#[from] std::io::Error),
}

/// 库内统一 Result 别名。
pub type Result<T> = std::result::Result<T, SyncError>;
