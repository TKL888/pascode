//! LAVCODE2 “创建 → 加密 → 解密 → 编辑 → 保存”端到端示例（Rust 侧一环）。
//!
//! 配合 `scripts/vault-verify/run_roundtrip.sh` 使用：本 example 负责
//! Rust 侧的完整回路，Node 独立脚本（`scripts/vault-verify/verify_lavcode2.mjs`，
//! hash-wasm + node:crypto，不依赖本 crate）负责把产出的文件读回并断言
//! “编辑差异符合预期、其余数据无损坏”。
//!
//! 编辑动作（与 GUI `save_item` 的内存更新语义一致）：
//! 1. 修改一个条目的密码值；
//! 2. 新增一个条目；
//! 3. 追加一个删除墓碑；
//! 4. `Vault::touch()` 推进 ModifiedAt。
//!
//! 用法：
//! `cargo run -p lavcode-core --example vault_edit_roundtrip -- <v1> <v2> <主密码>`
//!
//! stdout 输出编辑摘要 JSON（不含任何密码明文），供脚本核对。

use lavcode_core::{
    DeletedItem, Folder, Icon, KeyValuePair, PasswordItem, StorageType, Vault, decrypt_vault,
    encrypt_vault,
};
use secrecy::{ExposeSecret, SecretString};

const FOLDER_ID: &str = "11111111-1111-4111-8111-111111111111";
const ITEM_ID: &str = "33333333-3333-4333-8333-333333333333";
const TOMBSTONE_ID: &str = "77777777-7777-4777-8777-777777777777";

fn main() {
    if let Err(err) = run() {
        eprintln!("错误：{err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [v1_path, v2_path, password] = <[String; 3]>::try_from(args.clone()).map_err(|_| {
        format!(
            "用法：vault_edit_roundtrip <v1> <v2> <主密码>（收到 {} 个参数）",
            args.len()
        )
    })?;

    // ---------- 1. 构造 v1：2 文件夹 / 3 条目（含键值对）/ 1 墓碑 ----------
    let mut vault = Vault::new();
    vault.folders.push(Folder {
        id: FOLDER_ID.to_string(),
        name: "工作".to_string(),
        order: 0,
        updated_at: chrono::DateTime::from_timestamp(1_764_585_630, 0).ok_or("固定时间戳无效")?,
        icon: Icon::default_for(StorageType::Folder),
    });
    vault.folders.push(Folder::new("个人", 1));

    let mut item = PasswordItem::new(FOLDER_ID, "GitHub", "initial-password", 0);
    item.key_value_pairs.push(KeyValuePair {
        id: uuid::Uuid::new_v4().to_string(),
        password_id: item.id.clone(),
        key: "账号".to_string(),
        value: SecretString::from("user@example.com"),
    });
    vault.passwords.push(item);
    vault
        .passwords
        .push(PasswordItem::new(FOLDER_ID, "邮箱", "mail-password", 1));
    let personal_folder_id = vault
        .folders
        .last()
        .map_or(FOLDER_ID, |f| f.id.as_str())
        .to_string();
    vault.passwords.push(PasswordItem::new(
        personal_folder_id,
        "示例",
        "sample-password",
        0,
    ));
    vault.deleted_items.push(DeletedItem {
        id: TOMBSTONE_ID.to_string(),
        storage_type: StorageType::Password,
    });

    // ---------- 2. 加密落盘 v1，再按 GUI 流程解密读回 ----------
    let bytes_v1 = encrypt_vault(&vault, &password)?;
    std::fs::write(&v1_path, &bytes_v1)?;
    let mut vault2 = decrypt_vault(&std::fs::read(&v1_path)?, &password)?;

    // ---------- 3. 编辑：改一个密码 + 新增条目 + 追加墓碑 + touch ----------
    let edited = vault2
        .passwords
        .iter_mut()
        .find(|p| p.id == ITEM_ID || p.title == "GitHub")
        .ok_or("v1 中未找到待编辑条目")?;
    edited.value = SecretString::from("rotated-password");
    let added = PasswordItem::new(FOLDER_ID, "新增条目", "brand-new-password", 9);
    let added_id = added.id.clone();
    vault2.passwords.push(added);
    vault2.deleted_items.push(DeletedItem {
        id: uuid::Uuid::new_v4().to_string(),
        storage_type: StorageType::Folder,
    });
    vault2.touch();

    // ---------- 4. 保存 v2 ----------
    let bytes_v2 = encrypt_vault(&vault2, &password)?;
    std::fs::write(&v2_path, &bytes_v2)?;

    // 回路自检：v2 能解密且编辑生效（Node 脚本随后做独立断言）。
    let reloaded = decrypt_vault(&std::fs::read(&v2_path)?, &password)?;
    let rotated = reloaded
        .passwords
        .iter()
        .find(|p| p.title == "GitHub")
        .map(|p| p.value.expose_secret() == "rotated-password")
        .unwrap_or(false);
    if !rotated {
        return Err("v2 读回后密码编辑未生效".into());
    }

    // 编辑摘要（stdout，JSON；不含敏感值）。
    println!(
        "{}",
        serde_json::json!({
            "v1_bytes": bytes_v1.len(),
            "v2_bytes": bytes_v2.len(),
            "v1_items": vault.passwords.len(),
            "v2_items": reloaded.passwords.len(),
            "edited_title": "GitHub",
            "added_id": added_id,
            "added_title": "新增条目",
            "tombstone_id": TOMBSTONE_ID,
        })
    );
    Ok(())
}
