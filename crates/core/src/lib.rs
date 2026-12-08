//! # lavcode-core
//!
//! Lavcode Linux 版核心层：密码箱数据模型、加密与解密、密码生成器。
//!
//! ## 模块
//! - [`model`]：数据模型（字段名与原 C# 模型 / JSON 格式 1:1 对齐）
//! - [`crypto`]：加密层（`LAVCODE2` 容器 = Argon2id + AES-256-GCM，`VaultCipher` 可替换）
//! - [`generator`]：OS CSPRNG 密码生成器 + zxcvbn 强度评估
//! - [`error`]：库层错误类型（thiserror）
//!
//! ## 格式兼容性
//!
//! 本 crate 使用新格式 `LAVCODE2`（Argon2id KDF + AES-256-GCM 认证加密），
//! 与原版 Windows 备份文件 `LAVCODE1`（MD5 派生密钥 + AES-256-CBC、固定 IV、
//! 无认证标签）**不字节兼容**——按产品决策采用更强算法，详见
//! `docs/architecture-decision.md` §2。旧格式读取可后续以 [`crypto::VaultCipher`]
//! 的另一个实现接入，公共 API 不变。
//!
//! ## 约定
//! - 敏感字段（密码值、键值对值）用 `secrecy::SecretString` 包装：
//!   `Debug` 输出脱敏，drop 时清零。
//! - 库层错误用 [`error::CoreError`]（thiserror），不使用 anyhow。
//! - 随机源只用 OS 级 CSPRNG（rand 0.10 的 `SysRng`，即原 `OsRng`），禁止 PRNG。

pub mod crypto;
pub mod error;
pub mod generator;
pub mod model;

pub use crypto::{
    ARGON2_MEMORY_KIB, ARGON2_PARALLELISM, ARGON2_TIME_COST, Argon2AesGcmCipher, EncryptedVault,
    FORMAT_VERSION, MAGIC, SALT_LEN, VaultCipher, decrypt_vault, decrypt_vault_with, encrypt_vault,
    encrypt_vault_with,
};
pub use error::{CoreError, Result};
pub use generator::{
    PasswordGeneratorConfig, PasswordStrength, SYMBOLS, StrengthReport, evaluate_strength,
    generate_password,
};
pub use model::{
    DEFAULT_FOLDER_ICON, DEFAULT_PASSWORD_ICON, DeletedItem, Folder, Icon, IconType, KeyValuePair,
    PasswordItem, Provider, StorageType, Vault,
};
