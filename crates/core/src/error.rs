//! 错误类型。
//!
//! 库层错误统一用 [`CoreError`]（thiserror），携带足够上下文以便定位与展示；
//! 应用层（GUI/CLI）可自行包装为 anyhow，但库内不使用 anyhow 吞掉上下文。

use thiserror::Error;

/// lavcode-core 统一错误类型。
#[derive(Debug, Error)]
pub enum CoreError {
    /// 文件头魔数不正确（不是 LAVCODE2 密码箱文件）。
    #[error("无效的密码箱文件：魔数错误（收到 {0:?}）")]
    InvalidMagic(Vec<u8>),

    /// 文件截断或头部结构损坏（含不支持的版本、KDF 参数越界）。
    #[error("无效的密码箱文件：头部损坏（{0}）")]
    MalformedHeader(String),

    /// 解密认证失败：主密码错误，或密文/头部被篡改。
    ///
    /// 认证加密（AES-GCM）无法区分“密码错误”与“数据损坏”，两者合并为此错误；
    /// 文件头部结构层面的损坏则返回 [`CoreError::MalformedHeader`]。
    #[error("解密失败：主密码错误或密码箱数据已损坏")]
    AuthFailure,

    /// 密码箱正文（JSON 文档）反序列化失败。
    #[error("密码箱内容解析错误：{0}")]
    VaultParse(String),

    /// 加密过程错误。
    #[error("加密失败：{0}")]
    Encryption(String),

    /// 密钥派生（KDF）错误。
    #[error("密钥派生失败：{0}")]
    Kdf(String),

    /// 非法参数配置（如未勾选任何字符集、长度不足）。
    #[error("非法配置：{0}")]
    InvalidConfig(String),

    /// 操作系统随机源（CSPRNG）失败。
    #[error("随机源错误：{0}")]
    Random(String),

    /// IO 错误。
    #[error("IO 错误：{0}")]
    Io(#[from] std::io::Error),

    /// JSON 序列化错误。
    #[error("JSON 序列化错误：{0}")]
    Json(#[from] serde_json::Error),
}

/// 库内统一 Result 别名。
pub type Result<T> = std::result::Result<T, CoreError>;
