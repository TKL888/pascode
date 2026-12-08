//! # lavcode-sync
//!
//! Lavcode Linux 版同步层：文件级同步后端抽象与实现。
//!
//! ## 模块
//! - [`backend`]：[`SyncBackend`] trait（async，Future 为 `Send`，适配 tokio）
//!   与 [`RemoteVersion`] 版本快照
//! - [`webdav`]：WebDAV 后端（Basic Auth；对应原版 `DavSyncHelper`）
//! - [`github`]：GitHub Contents API 后端（token 认证；Gitee 差异见
//!   `docs/sync-backends.md`）
//! - [`conflict`]：保守冲突策略（检测到远程已修改则拒绝自动覆盖）
//! - [`error`]：库层错误类型（thiserror）
//!
//! ## 与原版及架构决策的关系
//! - 原版同步语义（三按钮 + AutoMerge 四步）与本版策略的完整对照见
//!   [`conflict`] 模块文档与 `docs/sync-backends.md`。
//! - 本 crate 承接架构文档 §5.2 中 backup（WebDAV 客户端）/ git（GitHub REST）
//!   两 crate 的**网络客户端部分**，采用文件级语义；实体级 Issue=表/Comment=行
//!   模型与 `Merge::auto_merge` 属后续 vault/git crate 的立项范围。
//! - 按架构决策 §3.5：reqwest（rustls）手写薄客户端，不引入 octocrab /
//!   dav-xml-client / fast-dav-rs。
//!
//! ## 约定
//! - 敏感凭据（WebDAV 密码、GitHub token）用 `secrecy::SecretString` 包装。
//! - 库层错误用 [`error::SyncError`]（thiserror），不使用 anyhow。
//! - 运行时：Future 均为 `Send`，可直接 `tokio::spawn`；crate 本身不绑定
//!   具体运行时（tokio 仅在 dev-dependencies 中用于测试）。

pub mod backend;
pub mod conflict;
pub mod error;
pub mod github;
pub mod webdav;

pub use backend::{RemoteVersion, SyncBackend};
pub use conflict::{UploadOutcome, upload_conservative};
pub use error::{Result, SyncError};
pub use github::{GithubBackend, GithubConfig};
pub use webdav::{WebDavBackend, WebDavConfig};
