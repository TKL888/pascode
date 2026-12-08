//! 设置持久化与同步连接测试。
//!
//! 存储分层（架构决策 §4，对原版明文凭据 JSON 的安全改进）：
//! - 非敏感设置（主题/字体/同步提供方/URL/账号名等）→
//!   `$XDG_CONFIG_HOME/lavcode/settings.json`（Unix 下权限收紧为 0600）；
//! - 敏感凭据（WebDAV 密码、GitHub token）→ 系统凭据库（keyring crate，
//!   service 名 `lavcode`，user 名按 provider 区分），**任何位置不落盘明文**。
//!
//! 连接测试直接复用 [`lavcode_sync`] 的真实后端：WebDAV 走 `MKCOL`（原版
//! `DavSyncHelper.Init()` 等价），GitHub 走 Contents API 探测。

use std::path::PathBuf;

// test_connection 通过 trait 方法（exists/ensure_remote_dir 等）探测后端。
use lavcode_sync::SyncBackend;
use serde::{Deserialize, Serialize};

/// 主题模式（与前端 `html[data-theme]` 一一对应：`System` = 移除属性，
/// 回落 `prefers-color-scheme`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeMode {
    /// 跟随系统。
    #[default]
    System,
    /// 浅色。
    Light,
    /// 深色。
    Dark,
}

/// 字体预设（“字体自定义入口”的最小可用集；预设后续可扩展）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FontChoice {
    /// 系统默认字体（theme.css 的 `--font-ui`）。
    #[default]
    System,
    /// 衬线。
    Serif,
    /// 等宽。
    Mono,
}

/// 同步提供方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncProvider {
    /// 未配置同步。
    #[default]
    None,
    /// WebDAV 网盘。
    #[serde(rename = "webdav")]
    WebDav,
    /// GitHub 仓库。
    Github,
}

/// WebDAV 非敏感配置（密码在 keyring）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebDavSettings {
    /// WebDAV 服务根 URL（如 `https://dav.jianguoyun.com/dav`）。
    pub base_url: String,
    /// WebDAV 账号。
    pub username: String,
}

/// GitHub 非敏感配置（token 在 keyring）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubSettings {
    /// 仓库所有者。
    pub owner: String,
    /// 仓库名。
    pub repo: String,
    /// GitHub OAuth App 的 Client ID（公开值，设备码登录用）。
    #[serde(default)]
    pub client_id: String,
}

/// 同步设置（非敏感部分）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncSettings {
    pub provider: SyncProvider,
    pub webdav: WebDavSettings,
    pub github: GithubSettings,
}

/// 应用全量设置（持久化形态；不含凭据）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub font: FontChoice,
    pub sync: SyncSettings,
}

/// keyring service 名（架构决策 §4）。
const KEYRING_SERVICE: &str = "lavcode";

/// keyring user 名：WebDAV 密码。
pub const KEYRING_USER_WEBDAV: &str = "webdav-password";

/// keyring user 名：GitHub token。
pub const KEYRING_USER_GITHUB: &str = "github-token";

/// keyring user 名：云同步加密密码（可选；多设备共用，独立于提供方凭据）。
pub const KEYRING_USER_SYNC: &str = "sync-password";

/// keyring user 名：密码箱加密密钥（keyring 模式自动生成的随机密钥）。
pub const KEYRING_USER_VAULT: &str = "vault-key";

/// 设置文件路径：`$XDG_CONFIG_HOME/lavcode/settings.json`（默认 `~/.config/`）。
pub fn settings_path() -> Result<PathBuf, String> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|h| !h.is_empty())
                .map(|h| PathBuf::from(h).join(".config"))
        })
        .ok_or_else(|| "无法确定配置目录：XDG_CONFIG_HOME 与 HOME 均未设置".to_string())?;
    Ok(base.join("lavcode").join("settings.json"))
}

/// 默认密码箱路径：`$XDG_DATA_HOME/lavcode/vault.lc2`（Unix 下默认
/// `~/.local/share/`）。keyring 模式的用户无需输入路径：应用在此路径
/// 自动创建/打开密码箱。
pub fn vault_path() -> Result<PathBuf, String> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|home| !home.is_empty())
                .map(|home| PathBuf::from(home).join(".local").join("share"))
        })
        .ok_or_else(|| "无法确定数据目录：XDG_DATA_HOME 与 HOME 均未设置".to_string())?;
    Ok(base.join("lavcode").join("vault.lc2"))
}

/// 加载设置；文件不存在时返回默认设置（首次启动语义）。
pub fn load() -> Result<AppSettings, String> {
    let path = settings_path()?;
    if !path.exists() {
        return Ok(AppSettings::default());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("读取设置文件失败：{e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("解析设置文件失败：{e}"))
}

/// 保存非敏感设置（Unix 下权限收紧为 0600）。
pub fn save(settings: &AppSettings) -> Result<(), String> {
    let path = settings_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建设置目录失败：{e}"))?;
    }
    let text =
        serde_json::to_string_pretty(settings).map_err(|e| format!("序列化设置失败：{e}"))?;
    std::fs::write(&path, text).map_err(|e| format!("写入设置文件失败：{e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("收紧设置文件权限失败：{e}"))?;
    }
    Ok(())
}

/// 写入凭据到 keyring（错误原样返回，**不静默降级为明文落盘**）。
pub fn set_secret(user: &str, value: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, user)
        .map_err(|e| format!("无法访问系统凭据库：{e}"))?;
    entry
        .set_password(value)
        .map_err(|e| format!("写入凭据失败：{e}"))
}

/// 读取凭据（所有错误原样上抛——“未配置”与“凭据库不可用”都如实呈现）。
/// pub：lib.rs 的自动解锁命令需要读取 vault 密钥。
pub fn get_secret(user: &str) -> Result<String, String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, user)
        .map_err(|e| format!("无法访问系统凭据库：{e}"))?;
    entry
        .get_password()
        .map_err(|e| format!("读取凭据失败：{e}"))
}

/// 测试同步连接：按已持久化设置构建真实后端并探测。
///
/// - WebDAV：`MKCOL /Lavcode/`（原版 `DavSyncHelper.Init()` 等价，验证凭据）；
/// - GitHub：`exists()` 探测 Contents API（401/403 → 认证失败；限速单独成错误）。
pub async fn test_connection() -> Result<String, String> {
    let settings = load()?;
    match settings.sync.provider {
        SyncProvider::None => Err("请先选择同步提供方".into()),
        SyncProvider::WebDav => {
            let base_url = settings.sync.webdav.base_url.trim().to_string();
            if base_url.is_empty() {
                return Err("请先填写 WebDAV 网址并保存".into());
            }
            let password = get_secret(KEYRING_USER_WEBDAV)
                .map_err(|e| format!("请先设置 WebDAV 密码（{e}）"))?;
            let backend = lavcode_sync::WebDavBackend::new(lavcode_sync::WebDavConfig {
                base_url,
                username: settings.sync.webdav.username.clone(),
                password: secrecy::SecretString::from(password),
            })
            .map_err(|e| format!("WebDAV 配置无效：{e}"))?;
            backend
                .ensure_remote_dir("Lavcode")
                .await
                .map_err(|e| format!("WebDAV 连接失败：{e}"))?;
            Ok("WebDAV 连接成功（凭据有效，远端目录就绪）".into())
        }
        SyncProvider::Github => {
            let owner = settings.sync.github.owner.trim().to_string();
            let repo = settings.sync.github.repo.trim().to_string();
            if owner.is_empty() || repo.is_empty() {
                return Err("请先填写 GitHub Owner/Repo 并保存".into());
            }
            let token = get_secret(KEYRING_USER_GITHUB)
                .map_err(|e| format!("请先设置 GitHub Token（{e}）"))?;
            let backend = lavcode_sync::GithubBackend::new(lavcode_sync::GithubConfig {
                token: secrecy::SecretString::from(token),
                owner,
                repo,
                api_base: None,
            })
            .map_err(|e| format!("GitHub 配置无效：{e}"))?;
            match backend.exists("Lavcode/sync1.lc").await {
                Ok(_) => Ok("GitHub 连接成功（API 可达且凭据有效）".into()),
                Err(e) => Err(format!("GitHub 连接失败：{e}")),
            }
        }
    }
}
