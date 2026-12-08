//! # lavcode-gui
//!
//! Lavcode Linux 版 GUI 壳（Tauri 2）。前端为 Vite + TypeScript + Svelte 5
//! （`frontend/`，手写 CSS，无重型组件库）；Rust 侧通过 `#[tauri::command]`
//! 调用 lavcode-core（密码箱）与 lavcode-sync（同步后端）。
//!
//! ## 状态管理
//! [`VaultState`]（`Mutex` 管理）持有当前解锁的密码箱：命令层在 Rust 侧
//! 完成解密/加密，前端只拿到不含密码明文的 [`VaultSummary`]；密码字段的
//! 显隐由页面级命令控制（后续页面实现）。
//!
//! ## 页面
//! 见 `frontend/src/pages/`（解锁页 / 主界面 / 条目编辑 / 密码生成器 / 设置页）。

pub mod settings;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use lavcode_core::{DeletedItem, Folder, Icon, KeyValuePair, PasswordItem, StorageType, Vault};
use lavcode_sync::SyncBackend;
use rand::{TryRng, rngs::SysRng};
use secrecy::{ExposeSecret, SecretString};

/// 当前打开的密码箱状态（`None` = 未解锁）。
#[derive(Default)]
pub struct VaultState {
    /// 密码箱文件路径（创建/打开后记录，供保存使用）。
    pub path: Option<PathBuf>,
    /// 解密后的密码箱内容（敏感字段为 `SecretString`，Debug 输出脱敏）。
    pub vault: Option<Vault>,
    /// 密码箱加密密钥（主密码或 keyring 随机密钥）：编辑后落盘写回需要。
    pub password: Option<SecretString>,
}

/// 解锁后的密码箱摘要（返回给前端；不含任何密码明文）。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultSummary {
    /// 密码箱文件路径。
    pub path: String,
    /// 文件夹数量。
    pub folder_count: usize,
    /// 密码条目数量。
    pub item_count: usize,
}

fn summarize(path: &Path, vault: &Vault) -> VaultSummary {
    VaultSummary {
        path: path.display().to_string(),
        folder_count: vault.folders.len(),
        item_count: vault.passwords.len(),
    }
}

/// 把解锁结果写入托管状态并返回摘要。
///
/// Mutex 中毒（其他线程持锁 panic）按错误返回，不假设不可能发生（规范 A2）。
fn store_unlocked(
    state: &Mutex<VaultState>,
    path: PathBuf,
    vault: Vault,
    password: SecretString,
) -> Result<VaultSummary, String> {
    let summary = summarize(&path, &vault);
    let mut current = lock_state(state)?;
    current.path = Some(path);
    current.vault = Some(vault);
    current.password = Some(password);
    Ok(summary)
}

/// 图标 DTO（前端按 kind 三选一渲染，与 `IconType` 线上值一致）。
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IconDto {
    /// 1=SegoeMDL2 符号、2=Base64 图片、3=SVG path（1024×1024 视图盒）。
    pub kind: u8,
    pub value: String,
}

/// 文件夹 DTO（左侧导航行）。
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderDto {
    pub id: String,
    pub name: String,
    pub order: i32,
    /// RFC3339 时间戳（原 `LastEditTime`/`UpdatedAt`）。
    pub updated_at: String,
    pub icon: IconDto,
}

/// 条目摘要（列表行：名称、用户名、图标、是否有密码；不含密码明文）。
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSummaryDto {
    pub id: String,
    pub folder_id: String,
    pub title: String,
    /// “账号”键值对的值（同时识别 username/account；无则为空）。
    pub username: String,
    /// 密码是否非空（明文不出 IPC；页面 3 用独立命令显隐/复制）。
    pub has_password: bool,
    pub remark: String,
    pub updated_at: String,
    pub icon: IconDto,
}

/// 键值对 DTO（详情页可编辑字段；值按产品需求明文展示）。
/// 同时作为 `save_item` 的入参（camelCase 与前端一致）。
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyValuePairDto {
    pub id: String,
    pub key: String,
    pub value: String,
}

/// 条目详情（get_item 返回；不含密码明文）。
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemDetailDto {
    pub id: String,
    pub folder_id: String,
    pub title: String,
    pub remark: String,
    pub updated_at: String,
    pub icon: IconDto,
    pub key_value_pairs: Vec<KeyValuePairDto>,
    pub has_password: bool,
}

fn icon_dto(icon: &Icon) -> IconDto {
    IconDto {
        kind: icon.icon_type as u8,
        value: icon.value.clone(),
    }
}

/// 从键值对提取“用户名”：优先“账号”字段（识别 username/account），无则空。
///
/// 原版列表行本身只有标题+备注（无用户名列）；此处为 Linux 版任务的展示需求，
/// 数据取自“账号”键值对。
fn username_of(item: &PasswordItem) -> String {
    item.key_value_pairs
        .iter()
        .find(|kvp| {
            matches!(
                kvp.key.trim().to_ascii_lowercase().as_str(),
                "账号" | "username" | "account"
            )
        })
        .map(|kvp| kvp.value.expose_secret().to_string())
        .unwrap_or_default()
}

/// 打开已有密码箱：读文件 → 主密码解密 → 存入托管状态。
///
/// Argon2id 解密是 CPU 密集操作（192 MiB / t=2），放阻塞线程池执行，
/// 不卡 UI（规范 A5：IO/CPU 密集走独立任务，不在主线程持锁跨 await）。
#[tauri::command]
async fn open_vault(
    state: tauri::State<'_, Mutex<VaultState>>,
    path: String,
    password: String,
) -> Result<VaultSummary, String> {
    let (vault, path_buf, password) = tauri::async_runtime::spawn_blocking(move || {
        let path_buf = PathBuf::from(&path);
        let bytes = std::fs::read(&path_buf).map_err(|e| format!("读取密码箱文件失败：{e}"))?;
        let vault = lavcode_core::decrypt_vault(&bytes, &password).map_err(|e| e.to_string())?;
        Ok::<(Vault, PathBuf, SecretString), String>((
            vault,
            path_buf,
            SecretString::from(password),
        ))
    })
    .await
    .map_err(|e| format!("后台任务失败：{e}"))??;

    store_unlocked(state.inner(), path_buf, vault, password)
}

/// 创建新密码箱：空箱以主密码加密写入路径（路径已存在则报错，不静默覆盖）。
#[tauri::command]
async fn create_vault(
    state: tauri::State<'_, Mutex<VaultState>>,
    path: String,
    password: String,
) -> Result<VaultSummary, String> {
    if password.is_empty() {
        return Err("主密码不能为空".into());
    }
    let (vault, path_buf, password) = tauri::async_runtime::spawn_blocking(move || {
        let path_buf = PathBuf::from(&path);
        if path_buf.exists() {
            return Err("文件已存在，请更换路径或打开已有密码箱".to_string());
        }
        let vault = Vault::new();
        let bytes =
            lavcode_core::encrypt_vault(&vault, &password).map_err(|e| format!("加密失败：{e}"))?;
        if let Some(parent) = path_buf.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建父目录失败：{e}"))?;
        }
        std::fs::write(&path_buf, &bytes).map_err(|e| format!("写入密码箱文件失败：{e}"))?;
        Ok::<(Vault, PathBuf, SecretString), String>((
            vault,
            path_buf,
            SecretString::from(password),
        ))
    })
    .await
    .map_err(|e| format!("后台任务失败：{e}"))??;

    store_unlocked(state.inner(), path_buf, vault, password)
}

/// 未解锁密码箱时的统一错误。
const NO_VAULT: &str = "请先解锁密码箱";

fn lock_state(state: &Mutex<VaultState>) -> Result<MutexGuard<'_, VaultState>, String> {
    state
        .lock()
        .map_err(|_| "内部状态锁已中毒，请重启应用".to_string())
}

/// 生成随机 vault 密钥（256-bit hex 字符串）。
///
/// keyring 模式下用户无需记忆主密码：密钥存系统凭据库（keyring），
/// 其解锁门是电脑登录密码（GNOME Keyring / KWallet）。
fn generate_vault_password() -> Result<String, String> {
    let mut rng = SysRng;
    let mut bytes = [0u8; 32];
    rng.try_fill_bytes(&mut bytes)
        .map_err(|e| format!("操作系统随机源失败：{e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// 用已解锁的密钥把内存密码箱写回磁盘（加密 + 写文件）。
///
/// Argon2id 派生（约 1s）在阻塞线程池执行，不卡 UI；调用方已完成内存
/// 变更，写盘失败时由调用方负责回滚。
async fn persist_vault(
    state: &tauri::State<'_, Mutex<VaultState>>,
) -> Result<VaultSummary, String> {
    let (path, vault, password) = {
        let current = lock_state(state.inner())?;
        let path = current.path.clone().ok_or(NO_VAULT)?;
        let vault = current.vault.clone().ok_or(NO_VAULT)?;
        let password = current.password.clone().ok_or(NO_VAULT)?;
        (path, vault, password)
    };
    let summary = summarize(&path, &vault);
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = lavcode_core::encrypt_vault(&vault, password.expose_secret())
            .map_err(|e| e.to_string())?;
        std::fs::write(&path, bytes).map_err(|e| format!("写入密码箱文件失败：{e}"))
    })
    .await
    .map_err(|e| format!("后台任务失败：{e}"))??;
    Ok(summary)
}

/// 内存变更 + 落盘写回；写盘失败时回滚内存状态并返回错误。
async fn mutate_and_persist(
    state: &tauri::State<'_, Mutex<VaultState>>,
    mutate: impl FnOnce(&mut Vault) -> Result<(), String>,
) -> Result<VaultSummary, String> {
    let backup = {
        let mut current = lock_state(state.inner())?;
        let vault = current.vault.as_mut().ok_or(NO_VAULT)?;
        let before = vault.clone();
        mutate(vault)?;
        vault.touch();
        before
    };
    match persist_vault(state).await {
        Ok(summary) => Ok(summary),
        Err(err) => {
            let mut current = lock_state(state.inner())?;
            if let Some(vault) = current.vault.as_mut() {
                *vault = backup;
            }
            Err(err)
        }
    }
}

/// 启动自动解锁（keyring 模式，默认入口）。
///
/// 密码箱固定位于 [`settings::vault_path`]（XDG 数据目录）：首次启动自动生成
/// 随机密钥写入系统凭据库并创建新密码箱；后续启动从 keyring 读密钥解密。
/// 凭据库由电脑登录密码解锁，因此用户的操作只是“打开程序”。
///
/// 失败（凭据库不可用 / 密钥不匹配等）时返回错误，前端回退展示手动解锁页
/// （路径 + 主密码，供恢复与高级场景使用）。
#[tauri::command]
async fn auto_unlock(state: tauri::State<'_, Mutex<VaultState>>) -> Result<VaultSummary, String> {
    let path = settings::vault_path()?;
    // 闭包消耗 path（创建分支要写文件）；store_unlocked 还需要它，故先克隆。
    let unlock_path = path.clone();
    let (vault, password) = tauri::async_runtime::spawn_blocking(move || {
        if !path.exists() {
            let password = generate_vault_password()?;
            settings::set_secret(settings::KEYRING_USER_VAULT, &password)?;
            let vault = Vault::new();
            let bytes = lavcode_core::encrypt_vault(&vault, &password)
                .map_err(|e| format!("加密失败：{e}"))?;
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent).map_err(|e| format!("创建数据目录失败：{e}"))?;
            }
            std::fs::write(&path, &bytes).map_err(|e| format!("写入密码箱文件失败：{e}"))?;
            return Ok::<(Vault, SecretString), String>((vault, SecretString::from(password)));
        }
        let password = settings::get_secret(settings::KEYRING_USER_VAULT)
            .map_err(|e| format!("无法从系统凭据库读取密码箱密钥：{e}"))?;
        let bytes = std::fs::read(&path).map_err(|e| format!("读取密码箱文件失败：{e}"))?;
        let vault = lavcode_core::decrypt_vault(&bytes, &password).map_err(|e| e.to_string())?;
        Ok((vault, SecretString::from(password)))
    })
    .await
    .map_err(|e| format!("后台任务失败：{e}"))??;
    store_unlocked(state.inner(), unlock_path, vault, password)
}

/// 新建文件夹（自动落盘写回）。
#[tauri::command]
async fn create_folder(
    state: tauri::State<'_, Mutex<VaultState>>,
    name: String,
) -> Result<VaultSummary, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("文件夹名称不能为空".into());
    }
    mutate_and_persist(&state, move |vault| {
        let order = vault.folders.len() as i32;
        vault.folders.push(Folder::new(name, order));
        Ok(())
    })
    .await
}

/// 删除文件夹及其全部条目（写墓碑，对齐原版删除语义）；自动落盘写回。
#[tauri::command]
async fn delete_folder(
    state: tauri::State<'_, Mutex<VaultState>>,
    id: String,
) -> Result<VaultSummary, String> {
    mutate_and_persist(&state, move |vault| {
        if !vault.folders.iter().any(|f| f.id == id) {
            return Err(format!("文件夹不存在或已被删除：{id}"));
        }
        vault.folders.retain(|f| f.id != id);
        let removed: Vec<String> = vault
            .passwords
            .iter()
            .filter(|p| p.folder_id == id)
            .map(|p| p.id.clone())
            .collect();
        vault.passwords.retain(|p| p.folder_id != id);
        for item_id in removed {
            vault.deleted_items.push(DeletedItem {
                id: item_id,
                storage_type: StorageType::Password,
            });
        }
        vault.deleted_items.push(DeletedItem {
            id,
            storage_type: StorageType::Folder,
        });
        Ok(())
    })
    .await
}

/// 新建密码条目（账号可空）；自动落盘写回。
#[tauri::command]
async fn create_item(
    state: tauri::State<'_, Mutex<VaultState>>,
    folder_id: String,
    title: String,
    password: String,
    account: String,
) -> Result<VaultSummary, String> {
    let title = title.trim().to_string();
    let account = account.trim().to_string();
    if title.is_empty() {
        return Err("条目标题不能为空".into());
    }
    mutate_and_persist(&state, move |vault| {
        if !vault.folders.iter().any(|f| f.id == folder_id) {
            return Err("目标文件夹不存在".into());
        }
        let order = vault
            .passwords
            .iter()
            .filter(|p| p.folder_id == folder_id)
            .count() as i32;
        let mut item = PasswordItem::new(folder_id.as_str(), title, password, order);
        if !account.is_empty() {
            item.key_value_pairs.push(KeyValuePair {
                id: uuid::Uuid::new_v4().to_string(),
                password_id: item.id.clone(),
                key: "账号".to_string(),
                value: SecretString::from(account),
            });
        }
        vault.passwords.push(item);
        Ok(())
    })
    .await
}

/// 删除密码条目（写墓碑）；自动落盘写回。
#[tauri::command]
async fn delete_item(
    state: tauri::State<'_, Mutex<VaultState>>,
    id: String,
) -> Result<VaultSummary, String> {
    mutate_and_persist(&state, move |vault| {
        if !vault.passwords.iter().any(|p| p.id == id) {
            return Err(format!("条目不存在或已被删除：{id}"));
        }
        vault.passwords.retain(|p| p.id != id);
        vault.deleted_items.push(DeletedItem {
            id,
            storage_type: StorageType::Password,
        });
        Ok(())
    })
    .await
}

/// 列出文件夹（按 order 排序；稳定排序保留同序值的插入顺序）。
#[tauri::command]
fn list_folders(state: tauri::State<'_, Mutex<VaultState>>) -> Result<Vec<FolderDto>, String> {
    let current = lock_state(state.inner())?;
    let vault = current.vault.as_ref().ok_or(NO_VAULT)?;
    let mut folders: Vec<&Folder> = vault.folders.iter().collect();
    folders.sort_by_key(|f| f.order);
    Ok(folders
        .into_iter()
        .map(|f| FolderDto {
            id: f.id.clone(),
            name: f.name.clone(),
            order: f.order,
            updated_at: f.updated_at.to_rfc3339(),
            icon: icon_dto(&f.icon),
        })
        .collect())
}

/// 列出文件夹下的条目（按 order 排序；行内不含密码明文）。
#[tauri::command]
fn list_items(
    state: tauri::State<'_, Mutex<VaultState>>,
    folder_id: String,
) -> Result<Vec<ItemSummaryDto>, String> {
    let current = lock_state(state.inner())?;
    let vault = current.vault.as_ref().ok_or(NO_VAULT)?;
    let mut items: Vec<&PasswordItem> = vault
        .passwords
        .iter()
        .filter(|p| p.folder_id == folder_id)
        .collect();
    items.sort_by_key(|p| p.order);
    Ok(items
        .into_iter()
        .map(|p| ItemSummaryDto {
            id: p.id.clone(),
            folder_id: p.folder_id.clone(),
            title: p.title.clone(),
            username: username_of(p),
            has_password: !p.value.expose_secret().is_empty(),
            remark: p.remark.clone(),
            updated_at: p.updated_at.to_rfc3339(),
            icon: icon_dto(&p.icon),
        })
        .collect())
}

/// 获取条目详情（页面 3 编辑用；不含密码明文）。
#[tauri::command]
fn get_item(
    state: tauri::State<'_, Mutex<VaultState>>,
    id: String,
) -> Result<ItemDetailDto, String> {
    let current = lock_state(state.inner())?;
    let vault = current.vault.as_ref().ok_or(NO_VAULT)?;
    let item = vault
        .passwords
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("条目不存在或已被删除：{id}"))?;
    Ok(ItemDetailDto {
        id: item.id.clone(),
        folder_id: item.folder_id.clone(),
        title: item.title.clone(),
        remark: item.remark.clone(),
        updated_at: item.updated_at.to_rfc3339(),
        icon: icon_dto(&item.icon),
        key_value_pairs: item
            .key_value_pairs
            .iter()
            .map(|kvp| KeyValuePairDto {
                id: kvp.id.clone(),
                key: kvp.key.clone(),
                value: kvp.value.expose_secret().to_string(),
            })
            .collect(),
        has_password: !item.value.expose_secret().is_empty(),
    })
}

/// 保存条目编辑（内存更新 + 自动落盘写回）。
///
/// 落盘走 [`persist_vault`]：Argon2id 派生（约 1s）在阻塞线程池执行；
/// 写盘失败时内存状态回滚（见 [`mutate_and_persist`]）。
///
/// `password`：`None` = 不改密码；`Some(v)` = 设置新密码（空串 = 清空）。
#[tauri::command]
async fn save_item(
    state: tauri::State<'_, Mutex<VaultState>>,
    id: String,
    title: String,
    remark: String,
    key_value_pairs: Vec<KeyValuePairDto>,
    password: Option<String>,
) -> Result<VaultSummary, String> {
    mutate_and_persist(&state, move |vault| {
        let item = vault
            .passwords
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| format!("条目不存在或已被删除：{id}"))?;
        item.title = title;
        item.remark = remark;
        item.key_value_pairs = key_value_pairs
            .into_iter()
            .map(|kvp| KeyValuePair {
                id: kvp.id,
                password_id: id.clone(),
                key: kvp.key,
                value: SecretString::from(kvp.value),
            })
            .collect();
        if let Some(new_password) = password {
            item.value = SecretString::from(new_password);
        }
        item.updated_at = chrono::Utc::now();
        Ok(())
    })
    .await
}

/// 按需揭示条目密码明文（页面 3 掩码切换/复制用；明文只在用户主动触发时过 IPC）。
#[tauri::command]
fn reveal_item_password(
    state: tauri::State<'_, Mutex<VaultState>>,
    id: String,
) -> Result<String, String> {
    let current = lock_state(state.inner())?;
    let vault = current.vault.as_ref().ok_or(NO_VAULT)?;
    let item = vault
        .passwords
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("条目不存在或已被删除：{id}"))?;
    Ok(item.value.expose_secret().to_string())
}

/// 生成随机密码（包装 lavcode-core 生成器，OS 级 CSPRNG）。
///
/// 参数名按 Tauri 约定由前端以 camelCase 传入（`useUppercase` 等）。
#[tauri::command]
fn generate_password(
    length: usize,
    use_uppercase: bool,
    use_lowercase: bool,
    use_numbers: bool,
    use_symbols: bool,
) -> Result<String, String> {
    let config = lavcode_core::PasswordGeneratorConfig {
        length,
        use_uppercase,
        use_lowercase,
        use_numbers,
        use_symbols,
    };
    lavcode_core::generate_password(&config).map_err(|e| e.to_string())
}

/// 密码强度信息（lavcode-core `StrengthReport` 的展示子集）。
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StrengthDto {
    /// zxcvbn score（0-4）。
    pub score: u8,
    /// 强度标签（极弱/弱/中等/强/极强）。
    pub label: String,
}

/// 生成 + 强度评估结果（页面 4 单次 IPC 返回，避免两次调用乱序）。
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedPasswordDto {
    pub password: String,
    pub strength: StrengthDto,
}

/// 生成密码并附带强度评估（页面 4 滑块实时刷新：单次往返 + 前端 token 防乱序）。
///
/// 与 [`generate_password`] 并存：后者供页面 3 的“快速生成”使用。
#[tauri::command]
fn generate_password_assessed(
    length: usize,
    use_uppercase: bool,
    use_lowercase: bool,
    use_numbers: bool,
    use_symbols: bool,
) -> Result<GeneratedPasswordDto, String> {
    let config = lavcode_core::PasswordGeneratorConfig {
        length,
        use_uppercase,
        use_lowercase,
        use_numbers,
        use_symbols,
    };
    let password = lavcode_core::generate_password(&config).map_err(|e| e.to_string())?;
    let report = lavcode_core::evaluate_strength(&password).map_err(|e| e.to_string())?;
    Ok(GeneratedPasswordDto {
        password,
        strength: StrengthDto {
            score: report.score,
            label: report.strength.label().to_string(),
        },
    })
}

/// 获取当前设置（不含凭据；凭据只在保存/测试连接时经 keyring 读写）。
#[tauri::command]
fn get_settings() -> Result<settings::AppSettings, String> {
    settings::load()
}

/// 保存设置：非敏感部分写文件（0600），凭据（非空时）写 keyring。
///
/// `webdav_password` / `github_token`：`None` 或空串 = 保留已存凭据。
#[tauri::command]
fn save_settings(
    settings: settings::AppSettings,
    webdav_password: Option<String>,
    github_token: Option<String>,
    sync_password: Option<String>,
) -> Result<(), String> {
    settings::save(&settings)?;
    if let Some(password) = webdav_password.filter(|p| !p.is_empty()) {
        settings::set_secret(settings::KEYRING_USER_WEBDAV, &password)?;
    }
    if let Some(token) = github_token.filter(|t| !t.is_empty()) {
        settings::set_secret(settings::KEYRING_USER_GITHUB, &token)?;
    }
    if let Some(password) = sync_password.filter(|p| !p.is_empty()) {
        settings::set_secret(settings::KEYRING_USER_SYNC, &password)?;
    }
    Ok(())
}

/// 测试同步连接（lavcode-sync 真实后端探测；作用于**已持久化**的设置，
/// 因此前端入口是“保存并测试连接”）。
#[tauri::command]
async fn test_sync_connection() -> Result<String, String> {
    settings::test_connection().await
}

/// 远端同步文件路径（与原版 `Lavcode/sync1.lc` 一致）。
const SYNC_REMOTE_PATH: &str = "Lavcode/sync1.lc";

/// 同步客户端：按提供方分支，保留 WebDAV 远端目录初始化能力。
enum SyncClient {
    Github(lavcode_sync::GithubBackend),
    WebDav(lavcode_sync::WebDavBackend),
}

impl SyncClient {
    fn label(&self) -> &'static str {
        match self {
            Self::Github(_) => "GitHub",
            Self::WebDav(_) => "WebDAV",
        }
    }

    async fn ensure_ready(&self) -> Result<(), lavcode_sync::SyncError> {
        match self {
            Self::Github(backend) => backend.ensure_repo_ready().await,
            Self::WebDav(_) => Ok(()),
        }
    }

    async fn stat(
        &self,
        remote_path: &str,
    ) -> Result<Option<lavcode_sync::RemoteVersion>, lavcode_sync::SyncError> {
        match self {
            Self::Github(backend) => backend.stat(remote_path).await,
            Self::WebDav(backend) => backend.stat(remote_path).await,
        }
    }

    async fn download(&self, remote_path: &str) -> Result<Vec<u8>, lavcode_sync::SyncError> {
        match self {
            Self::Github(backend) => backend.download(remote_path).await,
            Self::WebDav(backend) => backend.download(remote_path).await,
        }
    }

    async fn upload(&self, remote_path: &str, data: &[u8]) -> Result<(), lavcode_sync::SyncError> {
        match self {
            Self::Github(backend) => backend.upload(remote_path, data).await,
            Self::WebDav(backend) => {
                backend.ensure_remote_dir("Lavcode").await?;
                backend.upload(remote_path, data).await
            }
        }
    }
}

/// 同步配置：客户端 + 远端加密口令 + 展示用目标。
///
/// 远端文件用提供方凭据（GitHub token / WebDAV 密码）加盐派生后重新加密，
/// 与本地 keyring 随机密钥解耦：多台设备只要配置相同的提供方凭据即可互相恢复。
struct SyncSetup {
    client: SyncClient,
    passphrase: String,
    target: String,
}

fn provider_key(provider: settings::SyncProvider) -> &'static str {
    match provider {
        settings::SyncProvider::None => "none",
        settings::SyncProvider::WebDav => "webdav",
        settings::SyncProvider::Github => "github",
    }
}

fn provider_label(provider: settings::SyncProvider) -> &'static str {
    match provider {
        settings::SyncProvider::None => "未配置",
        settings::SyncProvider::WebDav => "WebDAV",
        settings::SyncProvider::Github => "GitHub",
    }
}

fn build_sync_setup() -> Result<SyncSetup, String> {
    let settings = settings::load()?;
    // 可选的同步密码：设置后远端文件用它加密，多设备共用；
    // 未设置则退回提供方凭据（只适合本机备份恢复）。
    let sync_password = settings::get_secret(settings::KEYRING_USER_SYNC)
        .ok()
        .filter(|value| !value.is_empty());

    let passphrase = |provider: &str, credential: &str| match &sync_password {
        Some(password) => format!("lavcode-sync:password:{password}"),
        None => format!("lavcode-sync:{provider}:{credential}"),
    };

    match settings.sync.provider {
        settings::SyncProvider::None => Err("请先在设置中选择 GitHub 或 WebDAV 同步".into()),
        settings::SyncProvider::Github => {
            let owner = settings.sync.github.owner.trim().to_string();
            let repo = settings.sync.github.repo.trim().to_string();
            if owner.is_empty() || repo.is_empty() {
                return Err("请先在设置中填写 GitHub Owner / Repo".into());
            }
            for (value, label) in [(&owner, "Owner"), (&repo, "仓库")] {
                if value.contains("://") || value.contains('/') {
                    return Err(format!(
                        "GitHub {label} 只填名称，不要填完整 URL（当前填写：{value}）"
                    ));
                }
            }
            let token = settings::get_secret(settings::KEYRING_USER_GITHUB)
                .map_err(|e| format!("请先在设置中填写 GitHub Token（{e}）"))?;
            let backend = lavcode_sync::GithubBackend::new(lavcode_sync::GithubConfig {
                token: SecretString::from(token.clone()),
                owner: owner.clone(),
                repo: repo.clone(),
                api_base: None,
            })
            .map_err(|e| format!("GitHub 配置无效：{e}"))?;
            Ok(SyncSetup {
                client: SyncClient::Github(backend),
                passphrase: passphrase("github", &token),
                target: format!("{owner}/{repo}"),
            })
        }
        settings::SyncProvider::WebDav => {
            let base_url = settings.sync.webdav.base_url.trim().to_string();
            if base_url.is_empty() {
                return Err("请先在设置中填写 WebDAV 网址".into());
            }
            let password = settings::get_secret(settings::KEYRING_USER_WEBDAV)
                .map_err(|e| format!("请先在设置中填写 WebDAV 密码（{e}）"))?;
            let backend = lavcode_sync::WebDavBackend::new(lavcode_sync::WebDavConfig {
                base_url: base_url.clone(),
                username: settings.sync.webdav.username.clone(),
                password: SecretString::from(password.clone()),
            })
            .map_err(|e| format!("WebDAV 配置无效：{e}"))?;
            Ok(SyncSetup {
                client: SyncClient::WebDav(backend),
                passphrase: passphrase("webdav", &password),
                target: base_url,
            })
        }
    }
}

/// 云同步状态（前端对话框展示；不含任何凭据）。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatusDto {
    pub provider: String,
    pub label: String,
    pub target: String,
    pub configured: bool,
    pub remote_exists: bool,
    pub remote_version: Option<String>,
    pub detail: String,
}

/// 查询远端同步状态（GET/HEAD；不修改任何数据）。
#[tauri::command]
async fn sync_status() -> Result<SyncStatusDto, String> {
    let settings = settings::load()?;
    let provider = provider_key(settings.sync.provider).to_string();
    if settings.sync.provider == settings::SyncProvider::None {
        return Ok(SyncStatusDto {
            provider,
            label: "未配置".into(),
            target: String::new(),
            configured: false,
            remote_exists: false,
            remote_version: None,
            detail: "尚未配置同步提供方".into(),
        });
    }

    let setup = match build_sync_setup() {
        Ok(setup) => setup,
        Err(err) => {
            return Ok(SyncStatusDto {
                provider,
                label: provider_label(settings.sync.provider).into(),
                target: String::new(),
                configured: false,
                remote_exists: false,
                remote_version: None,
                detail: err,
            });
        }
    };

    let label = setup.client.label().to_string();
    let target = setup.target.clone();
    if let Err(err) = setup.client.ensure_ready().await {
        return Ok(SyncStatusDto {
            provider,
            label,
            target,
            configured: true,
            remote_exists: false,
            remote_version: None,
            detail: format!("仓库检查失败：{err}"),
        });
    }
    match setup.client.stat(SYNC_REMOTE_PATH).await {
        Ok(Some(version)) => Ok(SyncStatusDto {
            provider,
            label,
            target,
            configured: true,
            remote_exists: true,
            remote_version: Some(version.value().chars().take(12).collect()),
            detail: format!("远端已有同步文件（{}）", version.kind()),
        }),
        Ok(None) => Ok(SyncStatusDto {
            provider,
            label,
            target,
            configured: true,
            remote_exists: false,
            remote_version: None,
            detail: "远端暂无同步文件，首次上传会创建".into(),
        }),
        Err(err) => Ok(SyncStatusDto {
            provider,
            label,
            target,
            configured: true,
            remote_exists: false,
            remote_version: None,
            detail: format!("读取远端状态失败：{err}"),
        }),
    }
}

/// 上传当前密码箱到云端（本地覆盖云端）。
///
/// 远端文件使用“提供方凭据派生口令”重新加密，Argon2id 在阻塞线程池执行；
/// GitHub 侧 PUT 自带 blob sha 乐观并发（并发修改返回 409，不静默覆盖）。
#[tauri::command]
async fn sync_upload(state: tauri::State<'_, Mutex<VaultState>>) -> Result<String, String> {
    let vault = {
        let current = lock_state(state.inner())?;
        current.vault.clone().ok_or(NO_VAULT)?
    };
    let setup = build_sync_setup()?;
    setup
        .client
        .ensure_ready()
        .await
        .map_err(|e| format!("{} 仓库检查失败：{e}", setup.client.label()))?;
    let passphrase = setup.passphrase.clone();
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        lavcode_core::encrypt_vault(&vault, &passphrase)
            .map_err(|e| format!("加密同步文件失败：{e}"))
    })
    .await
    .map_err(|e| format!("后台任务失败：{e}"))??;

    let label = setup.client.label();
    setup
        .client
        .upload(SYNC_REMOTE_PATH, &bytes)
        .await
        .map_err(|e| format!("上传到 {label} 失败：{e}"))?;
    Ok(format!(
        "已上传到 {label}（{}，{} 字节）",
        setup.target,
        bytes.len()
    ))
}

/// 从云端下载并覆盖本地密码箱（云端覆盖本地）。
#[tauri::command]
async fn sync_download(state: tauri::State<'_, Mutex<VaultState>>) -> Result<VaultSummary, String> {
    let setup = build_sync_setup()?;
    setup
        .client
        .ensure_ready()
        .await
        .map_err(|e| format!("{} 仓库检查失败：{e}", setup.client.label()))?;
    let label = setup.client.label();
    let bytes = setup
        .client
        .download(SYNC_REMOTE_PATH)
        .await
        .map_err(|e| format!("从 {label} 下载失败：{e}"))?;
    let passphrase = setup.passphrase.clone();
    let vault = tauri::async_runtime::spawn_blocking(move || {
        lavcode_core::decrypt_vault(&bytes, &passphrase).map_err(|e| {
            format!(
                "远端同步文件解密失败：请确认「同步密码」与上传设备一致（未设置同步密码时仅上传设备可解密）：{e}"
            )
        })
    })
    .await
    .map_err(|e| format!("后台任务失败：{e}"))??;

    {
        let mut current = lock_state(state.inner())?;
        if current.path.is_none() || current.password.is_none() {
            return Err(NO_VAULT.into());
        }
        current.vault = Some(vault);
    }
    persist_vault(&state).await
}

/* ---------------- GitHub OAuth 设备码登录 ---------------- */

/// 进行中的设备码登录（device_code 只在 Rust 内存中，不暴露给前端）。
#[derive(Clone)]
struct DeviceFlowPending {
    client_id: String,
    device_code: String,
    interval: u64,
    expires_at: std::time::Instant,
}

/// 设备码信息（前端展示：用户码 + 授权页地址）。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodeDto {
    pub user_code: String,
    pub verification_uri: String,
    pub interval: u64,
    pub expires_in: u64,
}

/// 设备码轮询结果。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevicePollDto {
    /// pending / slow_down / success / expired / denied。
    pub status: String,
    pub message: String,
    pub interval: u64,
}

fn github_error_message(body: &serde_json::Value, prefix: &str) -> String {
    let detail = body
        .get("error_description")
        .and_then(|value| value.as_str())
        .or_else(|| body.get("error").and_then(|value| value.as_str()))
        .unwrap_or("未知错误");
    format!("{prefix}：{detail}")
}

/// 发起 GitHub 设备码登录（OAuth Device Flow）。
///
/// 需要 GitHub OAuth App 的 Client ID（公开值，非密钥），并在 OAuth App
/// 设置中勾选 Enable Device Flow。设备码保存在 Rust 侧状态，前端只拿
/// user_code 与授权页地址。
#[tauri::command]
async fn github_device_start(
    state: tauri::State<'_, Mutex<Option<DeviceFlowPending>>>,
    client_id: Option<String>,
) -> Result<DeviceCodeDto, String> {
    let mut settings = settings::load()?;
    let client_id = client_id
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| settings.sync.github.client_id.trim().to_string());
    if client_id.is_empty() {
        return Err("请先填写 GitHub OAuth App 的 Client ID".into());
    }
    // Client ID 是非敏感配置：随设备码登录一起落盘，方便下次直接复用。
    settings.sync.github.client_id = client_id.clone();
    settings::save(&settings)?;

    let response = reqwest::Client::new()
        .post("https://github.com/login/device/code")
        .header(reqwest::header::ACCEPT, "application/json")
        .header(reqwest::header::USER_AGENT, "Lavcode-Linux/0.1")
        .form(&[("client_id", client_id.as_str()), ("scope", "repo")])
        .send()
        .await
        .map_err(|e| format!("连接 GitHub 失败：{e}"))?;
    let status = response.status();
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("解析 GitHub 响应失败：{e}"))?;
    if !status.is_success() {
        let error = body.get("error").and_then(|value| value.as_str());
        if status == reqwest::StatusCode::NOT_FOUND || error == Some("device_flow_disabled") {
            return Err(
                "GitHub 设备码申请失败：Client ID 无效，或 OAuth App 未启用 Device Flow".into(),
            );
        }
        return Err(github_error_message(&body, "GitHub 设备码申请失败"));
    }
    let device_code = body
        .get("device_code")
        .and_then(|value| value.as_str())
        .ok_or_else(|| github_error_message(&body, "GitHub 未返回 device_code"))?
        .to_string();
    let user_code = body
        .get("user_code")
        .and_then(|value| value.as_str())
        .ok_or("GitHub 未返回 user_code")?
        .to_string();
    let verification_uri = body
        .get("verification_uri")
        .and_then(|value| value.as_str())
        .ok_or("GitHub 未返回 verification_uri")?
        .to_string();
    let interval = body
        .get("interval")
        .and_then(|value| value.as_u64())
        .unwrap_or(5);
    let expires_in = body
        .get("expires_in")
        .and_then(|value| value.as_u64())
        .unwrap_or(900);

    {
        let mut guard = state
            .lock()
            .map_err(|_| "内部状态锁已中毒，请重启应用".to_string())?;
        *guard = Some(DeviceFlowPending {
            client_id,
            device_code,
            interval,
            expires_at: std::time::Instant::now() + std::time::Duration::from_secs(expires_in),
        });
    }

    Ok(DeviceCodeDto {
        user_code,
        verification_uri,
        interval,
        expires_in,
    })
}

/// 轮询 GitHub 设备码授权结果；成功时把 access token 写入 keyring。
#[tauri::command]
async fn github_device_poll(
    state: tauri::State<'_, Mutex<Option<DeviceFlowPending>>>,
) -> Result<DevicePollDto, String> {
    let pending = {
        let mut guard = state
            .lock()
            .map_err(|_| "内部状态锁已中毒，请重启应用".to_string())?;
        let Some(pending) = guard.as_ref() else {
            return Err("没有进行中的 GitHub 登录，请重新发起".into());
        };
        if std::time::Instant::now() >= pending.expires_at {
            *guard = None;
            return Ok(DevicePollDto {
                status: "expired".into(),
                message: "设备码已过期，请重新登录".into(),
                interval: 0,
            });
        }
        pending.clone()
    };

    let response = reqwest::Client::new()
        .post("https://github.com/login/oauth/access_token")
        .header(reqwest::header::ACCEPT, "application/json")
        .header(reqwest::header::USER_AGENT, "Lavcode-Linux/0.1")
        .form(&[
            ("client_id", pending.client_id.as_str()),
            ("device_code", pending.device_code.as_str()),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ])
        .send()
        .await
        .map_err(|e| format!("连接 GitHub 失败：{e}"))?;
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("解析 GitHub 响应失败：{e}"))?;

    if let Some(token) = body.get("access_token").and_then(|value| value.as_str()) {
        settings::set_secret(settings::KEYRING_USER_GITHUB, token)?;
        let mut guard = state
            .lock()
            .map_err(|_| "内部状态锁已中毒，请重启应用".to_string())?;
        *guard = None;
        return Ok(DevicePollDto {
            status: "success".into(),
            message: "GitHub 登录成功，Token 已保存到系统凭据库".into(),
            interval: 0,
        });
    }

    let error = body
        .get("error")
        .and_then(|value| value.as_str())
        .unwrap_or("unknown");
    match error {
        "authorization_pending" => Ok(DevicePollDto {
            status: "pending".into(),
            message: "等待在浏览器中授权…".into(),
            interval: pending.interval,
        }),
        "slow_down" => {
            let interval = body
                .get("interval")
                .and_then(|value| value.as_u64())
                .unwrap_or(pending.interval + 5);
            if let Ok(mut guard) = state.lock() {
                if let Some(current) = guard.as_mut() {
                    current.interval = interval;
                }
            }
            Ok(DevicePollDto {
                status: "slow_down".into(),
                message: "GitHub 要求降低轮询频率，继续等待…".into(),
                interval,
            })
        }
        "expired_token" => {
            if let Ok(mut guard) = state.lock() {
                *guard = None;
            }
            Ok(DevicePollDto {
                status: "expired".into(),
                message: "设备码已过期，请重新登录".into(),
                interval: 0,
            })
        }
        "access_denied" => {
            if let Ok(mut guard) = state.lock() {
                *guard = None;
            }
            Ok(DevicePollDto {
                status: "denied".into(),
                message: "授权已被拒绝".into(),
                interval: 0,
            })
        }
        other => Err(format!(
            "GitHub 登录失败：{}",
            body.get("error_description")
                .and_then(|value| value.as_str())
                .unwrap_or(other)
        )),
    }
}

/// 取消/清理进行中的设备码登录。
#[tauri::command]
fn github_device_cancel(
    state: tauri::State<'_, Mutex<Option<DeviceFlowPending>>>,
) -> Result<(), String> {
    let mut guard = state
        .lock()
        .map_err(|_| "内部状态锁已中毒，请重启应用".to_string())?;
    *guard = None;
    Ok(())
}

/// 用系统浏览器打开 GitHub 授权页（只允许 github.com，避免任意 URL 打开）。
#[tauri::command]
fn github_open_url(url: String) -> Result<(), String> {
    let url = url.trim();
    if !url.starts_with("https://github.com/") {
        return Err("只允许打开 GitHub 授权页".into());
    }

    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("打开浏览器失败：{e}"))?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("打开浏览器失败：{e}"))?;
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(url)
            .spawn()
            .map_err(|e| format!("打开浏览器失败：{e}"))?;
        return Ok(());
    }

    #[allow(unreachable_code)]
    Err("当前系统不支持自动打开浏览器，请手动访问授权页".into())
}

/// 当前已解锁密码箱信息（设置页展示；`None` = 未解锁）。
#[tauri::command]
fn get_vault_info(
    state: tauri::State<'_, Mutex<VaultState>>,
) -> Result<Option<VaultSummary>, String> {
    let current = lock_state(state.inner())?;
    match (&current.path, &current.vault) {
        (Some(path), Some(vault)) => Ok(Some(summarize(path, vault))),
        _ => Ok(None),
    }
}

/// 启动 Tauri 应用（由 `main.rs` 调用）。
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(Mutex::new(VaultState::default()))
        .manage(Mutex::new(None::<DeviceFlowPending>))
        .invoke_handler(tauri::generate_handler![
            auto_unlock,
            open_vault,
            create_vault,
            list_folders,
            list_items,
            get_item,
            save_item,
            create_folder,
            delete_folder,
            create_item,
            delete_item,
            reveal_item_password,
            generate_password,
            generate_password_assessed,
            get_settings,
            save_settings,
            test_sync_connection,
            sync_status,
            sync_upload,
            sync_download,
            github_device_start,
            github_device_poll,
            github_device_cancel,
            github_open_url,
            get_vault_info
        ])
        .run(tauri::generate_context!())
        .expect("Tauri 应用启动失败");
}
