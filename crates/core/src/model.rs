//! 密码箱数据模型。
//!
//! 字段命名与原 Lavcode（C#）模型及 JSON 格式 1:1 对齐：
//! - PascalCase 键名（Newtonsoft 默认）；
//! - C# 属性 `UpdatedAt` 序列化为 `LastEditTime`，`PasswordId` 序列化为 `SourceId`；
//! - 枚举序列化为整数（Newtonsoft 对字段less 枚举的默认行为）。
//!
//! 依据：`docs/data-model.md` §2（本地库五表）与 §4（Git 行 JSON 格式）。

use chrono::{DateTime, Utc};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};

/// Serde 序列化器：SecretString 明文序列化。
///
/// secrecy 0.10 刻意不为 `SecretString` 提供 `Serialize`（防止意外经序列化通道泄密），
/// 但密码箱文档在落盘/传输前整体加密，中间 JSON 形态的明文序列化是安全的。
fn serialize_secret_string<S: serde::Serializer>(
    secret: &SecretString,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    secret.expose_secret().serialize(serializer)
}

/// 图标类型（对齐原 `IconType`，序列化为整数 1/2/3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum IconType {
    /// Segoe MDL2 符号（Value = 单个 Unicode 码位字符）
    SegoeMDL2 = 1,
    /// 图片（Value = Base64 字符串）
    Img = 2,
    /// SVG path（Value = path 数据，视图盒约定 1024×1024）
    Path = 3,
}

impl TryFrom<u8> for IconType {
    type Error = CoreError;

    fn try_from(value: u8) -> std::result::Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::SegoeMDL2),
            2 => Ok(Self::Img),
            3 => Ok(Self::Path),
            other => Err(CoreError::VaultParse(format!(
                "未知的 IconType 值：{other}"
            ))),
        }
    }
}

impl From<IconType> for u8 {
    fn from(value: IconType) -> u8 {
        value as u8
    }
}

impl std::fmt::Display for IconType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            Self::SegoeMDL2 => "SegoeMDL2",
            Self::Img => "Img",
            Self::Path => "Path",
        };
        f.write_str(name)
    }
}

impl Serialize for IconType {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_u8(*self as u8)
    }
}

impl<'de> Deserialize<'de> for IconType {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        let value = u8::deserialize(deserializer)?;
        Self::try_from(value).map_err(serde::de::Error::custom)
    }
}

/// 删除墓碑的目标类型（对齐原 `StorageType`，序列化为整数 1/2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum StorageType {
    /// 文件夹
    Folder = 1,
    /// 密码条目
    Password = 2,
}

impl TryFrom<u8> for StorageType {
    type Error = CoreError;

    fn try_from(value: u8) -> std::result::Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Folder),
            2 => Ok(Self::Password),
            other => Err(CoreError::VaultParse(format!(
                "未知的 StorageType 值：{other}"
            ))),
        }
    }
}

impl From<StorageType> for u8 {
    fn from(value: StorageType) -> u8 {
        value as u8
    }
}

impl Serialize for StorageType {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_u8(*self as u8)
    }
}

impl<'de> Deserialize<'de> for StorageType {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        let value = u8::deserialize(deserializer)?;
        Self::try_from(value).map_err(serde::de::Error::custom)
    }
}

/// 存储提供方（对齐原 `Provider` 枚举）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum Provider {
    /// 本地 SQLite 文件
    Sqlite,
    /// GitHub 私有仓库
    GitHub,
    /// Gitee 私有仓库
    Gitee,
    /// 自建 API
    Api,
}

/// 内置默认密码图标（与原版 `IconModel.DefaultPasswordIcon` 完全一致）。
pub const DEFAULT_PASSWORD_ICON: &str = "M571.3 703.6c3.9-53.1-10.1-105.9-39.4-149.7l60-60 87.2 87.2c18.1 18.1 45.3 18.1 63.3 0 18.1-18.1 18.1-45.3 0-63.3l-87.2-87.2 106.3-106.3 87.2 87.2c18.1 18.1 45.3 18.1 63.3 0 18.1-18.1 18.1-45.3 0-63.3L824.8 261l28.1-28.1c17.5-17.5 16.9-45.4-1.2-63.6-18.2-18.2-46.2-18.8-63.7-1.4L465.3 490.6c-43.7-30.8-97-45.8-151.2-42.4-58 3.7-111.7 28.4-151.1 69.6-22.8 22.8-40.5 49-52.8 78.1C98.1 624.6 92 654.6 92 685.1c0 30.4 6.1 60.3 18.2 89.1 12.3 29.1 30 55.4 52.8 78.2l3.3 3.3c44.2 44.2 102.5 68.7 164.6 69.2 63.2 0.4 123.7-24 170.3-68.9l0.2-0.1c40.9-41 65.7-95.1 69.9-152.3z m-133 85.6C379 848.5 284 850 226.5 792.6c-29.7-29.7-45.7-68.5-45.1-109.2 0.6-39 16.6-75.3 45-102.1l0.2-0.2c56.7-56.7 151.7-56.7 211.8 0.1 28.1 28.1 44.2 66 44.2 104 0 37.9-16.2 75.9-44.3 104z";

/// 内置默认文件夹图标（与原版 `IconModel.DefaultFolderIcon` 完全一致）。
pub const DEFAULT_FOLDER_ICON: &str = "M510.4 243.2c8 27.2 33.6 44.8 60.8 44.8h259.2c0-35.2-28.8-64-64-64H504l6.4 19.2zM484.8 160h281.6c70.4 0 128 57.6 128 128v25.6c30.4 24 51.2 60.8 51.2 102.4v384c0 70.4-57.6 128-128 128H208c-70.4 0-128-57.6-128-128V224c0-70.4 57.6-128 128-128h164.8c46.4 0 89.6 25.6 112 64z m-112 0H208c-35.2 0-64 28.8-64 64v576c0 35.2 28.8 64 64 64h608c35.2 0 64-28.8 64-64V416c0-35.2-28.8-64-64-64H574.4c-56 0-105.6-36.8-121.6-89.6l-19.2-57.6c-8-27.2-32-44.8-60.8-44.8zM272 704h256c17.6 0 32 14.4 32 32s-14.4 32-32 32H272c-17.6 0-32-14.4-32-32s14.4-32 32-32z";

/// 图标（对齐原 `IconModel`）。
///
/// 原设计中 `Id` 复用宿主条目（文件夹/密码）的 Id，构成 1:1 关系。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Icon {
    /// 宿主条目（文件夹/密码）的 Id
    pub id: String,
    pub icon_type: IconType,
    /// 图标内容：符号字符 / Base64 图片 / SVG path（由 [`IconType`] 决定）
    pub value: String,
}

impl Icon {
    /// 内置默认图标（对齐原 `IconModel.GetDefault`）。
    pub fn default_for(kind: StorageType) -> Self {
        Self {
            id: String::new(),
            icon_type: IconType::Path,
            value: match kind {
                StorageType::Folder => DEFAULT_FOLDER_ICON.to_string(),
                StorageType::Password => DEFAULT_PASSWORD_ICON.to_string(),
            },
        }
    }

    /// 是否为内置默认图标（对齐原 `IconModel.IsDefault` 语义）。
    pub fn is_default(&self) -> bool {
        self.id.is_empty()
            && self.icon_type == IconType::Path
            && (self.value == DEFAULT_FOLDER_ICON || self.value == DEFAULT_PASSWORD_ICON)
    }
}

/// 文件夹（对齐原 `FolderModel`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Folder {
    /// Guid 字符串
    pub id: String,
    pub name: String,
    /// 显示顺序（拖拽排序后回写 0..n-1）
    pub order: i32,
    /// 最近编辑时间（原属性名 `UpdatedAt`）
    #[serde(rename = "LastEditTime")]
    pub updated_at: DateTime<Utc>,
    pub icon: Icon,
}

impl Folder {
    /// 新建文件夹（生成 Guid、使用默认文件夹图标）。
    pub fn new(name: impl Into<String>, order: i32) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.into(),
            order,
            updated_at: Utc::now(),
            icon: Icon::default_for(StorageType::Folder),
        }
    }
}

/// 键值对（对齐原 `KeyValuePairModel`；原属性 `PasswordId` 序列化为 `SourceId`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct KeyValuePair {
    /// Guid 字符串（原实现每次保存都会重新生成）
    pub id: String,
    /// 所属密码条目 Id（原属性名 `PasswordId`）
    #[serde(rename = "SourceId")]
    pub password_id: String,
    /// 字段名（默认池：账号/邮箱/手机号/网址/用途 + 自定义）
    pub key: String,
    /// 字段值。可能承载敏感数据（如 API 密钥），用 SecretString 防止 Debug/日志泄露。
    #[serde(serialize_with = "serialize_secret_string")]
    pub value: SecretString,
}

impl PartialEq for KeyValuePair {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.password_id == other.password_id
            && self.key == other.key
            && self.value.expose_secret() == other.value.expose_secret()
    }
}

/// 密码条目（对齐原 `PasswordModel`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PasswordItem {
    /// Guid 字符串
    pub id: String,
    /// 所属文件夹 Id
    pub folder_id: String,
    pub title: String,
    /// 密码值（敏感字段：SecretString 保证 Debug 输出脱敏、drop 时清零）
    #[serde(serialize_with = "serialize_secret_string")]
    pub value: SecretString,
    pub remark: String,
    pub order: i32,
    /// 最近编辑时间（原属性名 `UpdatedAt`）
    #[serde(rename = "LastEditTime")]
    pub updated_at: DateTime<Utc>,
    pub icon: Icon,
    pub key_value_pairs: Vec<KeyValuePair>,
}

impl PartialEq for PasswordItem {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.folder_id == other.folder_id
            && self.title == other.title
            && self.value.expose_secret() == other.value.expose_secret()
            && self.remark == other.remark
            && self.order == other.order
            && self.updated_at == other.updated_at
            && self.icon == other.icon
            && self.key_value_pairs == other.key_value_pairs
    }
}

impl PasswordItem {
    /// 新建密码条目（生成 Guid、使用默认密码图标、空键值对）。
    pub fn new(
        folder_id: impl Into<String>,
        title: impl Into<String>,
        value: impl Into<String>,
        order: i32,
    ) -> Self {
        let id = uuid::Uuid::new_v4().to_string();
        Self {
            id: id.clone(),
            folder_id: folder_id.into(),
            title: title.into(),
            value: SecretString::from(value.into()),
            remark: String::new(),
            order,
            updated_at: Utc::now(),
            icon: Icon {
                id,
                icon_type: IconType::Path,
                value: DEFAULT_PASSWORD_ICON.to_string(),
            },
            key_value_pairs: Vec::new(),
        }
    }
}

/// 删除墓碑（对齐原 `DelectedItem`，保留原拼写）。
///
/// 合并算法用：一端删除的条目记录在此，合并时传播删除。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct DeletedItem {
    /// 被删条目的原 Id
    pub id: String,
    pub storage_type: StorageType,
}

/// 密码箱文档根（本地库与备份文件的 JSON 文档形态）。
///
/// 注意：文档在落盘/传输前整体加密（见 [`crate::crypto`]），任何位置都不存在明文副本。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Vault {
    /// 格式版本（当前 1，对应 `LAVCODE2` 容器）
    pub format_version: u32,
    pub created_at: DateTime<Utc>,
    pub modified_at: DateTime<Utc>,
    pub folders: Vec<Folder>,
    pub passwords: Vec<PasswordItem>,
    pub deleted_items: Vec<DeletedItem>,
}

impl PartialEq for Vault {
    fn eq(&self, other: &Self) -> bool {
        self.format_version == other.format_version
            && self.created_at == other.created_at
            && self.modified_at == other.modified_at
            && self.folders == other.folders
            && self.passwords == other.passwords
            && self.deleted_items == other.deleted_items
    }
}

impl Vault {
    /// 创建空密码箱。
    pub fn new() -> Self {
        let now = Utc::now();
        Self {
            format_version: crate::crypto::FORMAT_VERSION,
            created_at: now,
            modified_at: now,
            folders: Vec::new(),
            passwords: Vec::new(),
            deleted_items: Vec::new(),
        }
    }

    /// 内容变更后更新修改时间（对齐原实现写库时刷新 `UpdatedAt` 的语义）。
    pub fn touch(&mut self) {
        self.modified_at = Utc::now();
    }

    /// 序列化为 JSON 字节（加密前的中间形态）。
    pub fn to_json(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(self)?)
    }

    /// 从 JSON 字节解析（[`Vault::to_json`] 的逆操作）。
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(|e| CoreError::VaultParse(e.to_string()))
    }
}

impl Default for Vault {
    fn default() -> Self {
        Self::new()
    }
}

/// 构造一份包含多文件夹、多条目、墓碑的样例密码箱（测试与示例共用）。
#[cfg(test)]
pub(crate) fn sample_vault() -> Vault {
    let mut v = Vault::new();

    let f1 = "11111111-1111-4111-8111-111111111111".to_string();
    let f2 = "22222222-2222-4222-8222-222222222222".to_string();
    v.folders.push(Folder {
        id: f1.clone(),
        name: "工作".into(),
        order: 0,
        updated_at: Utc::now(),
        icon: Icon::default_for(StorageType::Folder),
    });
    v.folders.push(Folder {
        id: f2.clone(),
        name: "个人".into(),
        order: 1,
        updated_at: Utc::now(),
        icon: Icon::default_for(StorageType::Folder),
    });

    let p1 = "33333333-3333-4333-8333-333333333333".to_string();
    v.passwords.push(PasswordItem {
        id: p1.clone(),
        folder_id: f1,
        title: "GitHub".into(),
        value: SecretString::from("s3cret!"),
        remark: "主仓库".into(),
        order: 0,
        updated_at: Utc::now(),
        icon: Icon {
            id: p1.clone(),
            icon_type: IconType::Path,
            value: DEFAULT_PASSWORD_ICON.into(),
        },
        key_value_pairs: vec![
            KeyValuePair {
                id: "44444444-4444-4444-8444-444444444444".into(),
                password_id: p1.clone(),
                key: "账号".into(),
                value: SecretString::from("me@example.com"),
            },
            KeyValuePair {
                id: "55555555-5555-4555-8555-555555555555".into(),
                password_id: p1,
                key: "网址".into(),
                value: SecretString::from("https://github.com"),
            },
        ],
    });

    let p2 = "66666666-6666-4666-8666-666666666666".to_string();
    v.passwords.push(PasswordItem {
        id: p2.clone(),
        folder_id: f2,
        title: "邮箱".into(),
        value: SecretString::from("P@ssw0rd-2026"),
        remark: String::new(),
        order: 0,
        updated_at: Utc::now(),
        icon: Icon {
            id: p2.clone(),
            icon_type: IconType::Img,
            value: "aW1nLWJhc2U2NA==".into(),
        },
        key_value_pairs: Vec::new(),
    });

    v.deleted_items.push(DeletedItem {
        id: "77777777-7777-4777-8777-777777777777".into(),
        storage_type: StorageType::Password,
    });

    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_vault_json_roundtrip() {
        let v = Vault::new();
        let json = v.to_json().expect("序列化不应失败");
        let back = Vault::from_json(&json).expect("反序列化不应失败");
        assert_eq!(v, back);
        assert!(back.folders.is_empty());
        assert!(back.passwords.is_empty());
        assert!(back.deleted_items.is_empty());
    }

    #[test]
    fn complex_vault_json_roundtrip() {
        let v = sample_vault();
        let json = v.to_json().expect("序列化不应失败");
        let back = Vault::from_json(&json).expect("反序列化不应失败");
        assert_eq!(v, back);
        assert_eq!(back.folders.len(), 2);
        assert_eq!(back.passwords.len(), 2);
        assert_eq!(back.passwords[0].key_value_pairs.len(), 2);
        assert_eq!(back.passwords[0].value.expose_secret(), "s3cret!");
    }

    /// 序列化键名必须与原格式（Newtonsoft PascalCase + 两个特例）一致。
    #[test]
    fn serde_keys_match_original_format() {
        let v = sample_vault();
        let val: serde_json::Value =
            serde_json::from_slice(&v.to_json().expect("序列化不应失败")).expect("JSON 应合法");

        assert!(val["FormatVersion"].is_u64());
        assert!(val["CreatedAt"].is_string());
        assert!(val["Folders"][0]["Id"].is_string());
        assert_eq!(val["Folders"][0]["Name"], "工作");
        assert!(val["Folders"][0]["Order"].is_i64());
        // UpdatedAt → LastEditTime（原 Newtonsoft 行为）
        assert!(val["Folders"][0]["LastEditTime"].is_string());
        assert!(val["Passwords"][0]["FolderId"].is_string());
        assert!(val["Passwords"][0]["Value"].is_string());
        assert!(val["Passwords"][0]["KeyValuePairs"][0]["SourceId"].is_string());
        // 枚举序列化为整数
        assert_eq!(val["Passwords"][0]["Icon"]["IconType"], 3);
        assert_eq!(val["Passwords"][1]["Icon"]["IconType"], 2);
        assert_eq!(val["DeletedItems"][0]["StorageType"], 2);
    }

    /// 按原格式键名手写的 JSON 必须能反序列化（兼容性方向）。
    #[test]
    fn deserializes_original_style_json() {
        let json = r#"{
            "FormatVersion": 1,
            "CreatedAt": "2026-01-01T00:00:00Z",
            "ModifiedAt": "2026-01-02T00:00:00Z",
            "Folders": [
                {"Id": "f1", "Name": "工作", "Order": 0,
                 "LastEditTime": "2026-01-01T00:00:00Z",
                 "Icon": {"Id": "f1", "IconType": 3, "Value": "M1"}}
            ],
            "Passwords": [
                {"Id": "p1", "FolderId": "f1", "Title": "t", "Value": "v", "Remark": "",
                 "Order": 0, "LastEditTime": "2026-01-01T00:00:00Z",
                 "Icon": {"Id": "p1", "IconType": 1, "Value": "z"},
                 "KeyValuePairs": [{"Id": "k1", "SourceId": "p1", "Key": "账号", "Value": "u"}]}
            ],
            "DeletedItems": []
        }"#;
        let v = Vault::from_json(json.as_bytes()).expect("原格式 JSON 应能解析");
        assert_eq!(v.folders.len(), 1);
        assert_eq!(v.folders[0].icon.icon_type, IconType::Path);
        assert_eq!(v.passwords[0].icon.icon_type, IconType::SegoeMDL2);
        assert_eq!(v.passwords[0].key_value_pairs[0].password_id, "p1");
        assert_eq!(v.passwords[0].key_value_pairs[0].key, "账号");
    }

    /// 未知枚举值必须返回解析错误而不是 panic。
    #[test]
    fn unknown_enum_values_are_parse_errors() {
        let bad_icon = r#"{"FormatVersion":1,"CreatedAt":"2026-01-01T00:00:00Z","ModifiedAt":"2026-01-01T00:00:00Z","Folders":[{"Id":"f","Name":"n","Order":0,"LastEditTime":"2026-01-01T00:00:00Z","Icon":{"Id":"f","IconType":99,"Value":""}}],"Passwords":[],"DeletedItems":[]}"#;
        assert!(matches!(
            Vault::from_json(bad_icon.as_bytes()).unwrap_err(),
            CoreError::VaultParse(_)
        ));

        let bad_storage = r#"{"FormatVersion":1,"CreatedAt":"2026-01-01T00:00:00Z","ModifiedAt":"2026-01-01T00:00:00Z","Folders":[],"Passwords":[],"DeletedItems":[{"Id":"x","StorageType":7}]}"#;
        assert!(matches!(
            Vault::from_json(bad_storage.as_bytes()).unwrap_err(),
            CoreError::VaultParse(_)
        ));
    }

    /// 非法 JSON 返回 VaultParse 错误而不是 panic。
    #[test]
    fn invalid_json_is_parse_error() {
        assert!(matches!(
            Vault::from_json(b"not json at all").unwrap_err(),
            CoreError::VaultParse(_)
        ));
    }

    /// Debug 输出不得泄露密码明文（SecretString 脱敏）。
    #[test]
    fn secrets_are_redacted_in_debug() {
        let v = sample_vault();
        let dbg = format!("{v:?}");
        assert!(!dbg.contains("s3cret!"), "Debug 输出泄露了密码明文");
        assert!(!dbg.contains("P@ssw0rd-2026"), "Debug 输出泄露了密码明文");
        assert!(
            !dbg.contains("me@example.com"),
            "Debug 输出泄露了键值对敏感值"
        );
    }

    #[test]
    fn default_icons_match_original() {
        assert!(Icon::default_for(StorageType::Folder).value == DEFAULT_FOLDER_ICON);
        assert!(Icon::default_for(StorageType::Password).value == DEFAULT_PASSWORD_ICON);
        assert!(Icon::default_for(StorageType::Folder).is_default());
    }

    #[test]
    fn builders_assign_ids_and_default_icon() {
        let f = Folder::new("默认文件夹", 0);
        assert!(!f.id.is_empty());
        assert!(f.icon.is_default());

        let p = PasswordItem::new(&f.id, "测试", "pw", 0);
        assert!(!p.id.is_empty());
        assert_eq!(p.folder_id, f.id);
        // 图标 Id 复用宿主条目 Id（原设计 1:1 关系），内容为默认密码图标
        assert_eq!(
            p.icon,
            Icon {
                id: p.id.clone(),
                icon_type: IconType::Path,
                value: DEFAULT_PASSWORD_ICON.to_string(),
            }
        );
        // 注意：原版 IsDefault 语义是 Id 为空（null）才是默认——
        // 已绑定宿主 Id 的图标即使内容默认也不算 IsDefault，与原版行为一致
        assert!(!p.icon.is_default());
        assert!(p.key_value_pairs.is_empty());
    }
}
