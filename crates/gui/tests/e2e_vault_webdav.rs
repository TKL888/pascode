//! 全链路端到端测试：LAVCODE2 加密（lavcode-core）→ WebDAV 同步
//! （lavcode-sync）→ 解密读回，验证**加密密码箱文件**在真实同步链路中
//! 无损往返，且冲突护栏对真实密码箱数据生效。
//!
//! 本文件放在 gui crate：它是 workspace 中唯一同时依赖 core 与 sync 的
//! crate（集成点，架构决策 §5.1 的组装层）；测试本身不启动 Tauri，
//! 只使用两个库的公共 API。
//!
//! 经 `scripts/webdav_e2e.sh` 编排运行（本机无 Docker，测试服务器为
//! Python stdlib 实现）；未设置 `LAVCODE_E2E_WEBDAV_URL` / `..._USER` /
//! `..._PASS` 时打印跳过说明并直接返回。默认 reqwest 客户端经编排脚本
//! 导出的 `no_proxy` 环境变量直连 127.0.0.1。

use std::time::Duration;

use lavcode_core::{
    DeletedItem, Folder, KeyValuePair, PasswordItem, StorageType, Vault, decrypt_vault,
    encrypt_vault,
};
use lavcode_sync::conflict::{UploadOutcome, upload_conservative};
use lavcode_sync::{SyncBackend, WebDavBackend, WebDavConfig};
use secrecy::{ExposeSecret, SecretString};

/// 测试用主密码（虚构值，仅 e2e 使用）。
const PASSWORD: &str = "e2e-vault-password";

/// 每个测试用独立远程路径：cargo test 同进程并行跑用例，共享路径会
/// 互相覆盖版本（ETag 竞态导致冲突护栏误报）。
fn roundtrip_path() -> &'static str {
    "Lavcode/e2e-vault-roundtrip.lc"
}

fn conflict_path() -> &'static str {
    "Lavcode/e2e-vault-conflict.lc"
}

/// 构造确定性测试密码箱（虚构数据）：2 文件夹 / 3 条目（含键值对）/ 1 墓碑。
fn sample_vault() -> Vault {
    let mut vault = Vault::new();
    vault.folders.push(Folder::new("工作", 0));
    vault.folders.push(Folder::new("个人", 1));
    let folder_id = vault.folders[0].id.clone();

    let mut item = PasswordItem::new(&folder_id, "GitHub", "s3cret!-a", 0);
    item.key_value_pairs.push(KeyValuePair {
        id: "44444444-4444-4444-8444-444444444444".to_string(),
        password_id: item.id.clone(),
        key: "账号".to_string(),
        value: SecretString::from("user@example.com"),
    });
    vault.passwords.push(item);
    vault
        .passwords
        .push(PasswordItem::new(&folder_id, "邮箱", "mail-pwd", 1));
    vault
        .passwords
        .push(PasswordItem::new(&folder_id, "示例", "sample-pwd", 2));
    vault.deleted_items.push(DeletedItem {
        id: "77777777-7777-4777-8777-777777777777".to_string(),
        storage_type: StorageType::Password,
    });
    vault
}

fn backend_from_env() -> Option<WebDavBackend> {
    let url = std::env::var("LAVCODE_E2E_WEBDAV_URL").ok()?;
    let user = std::env::var("LAVCODE_E2E_WEBDAV_USER").ok()?;
    let pass = std::env::var("LAVCODE_E2E_WEBDAV_PASS").ok()?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(60))
        .build()
        .expect("reqwest 客户端构造不应失败");
    Some(
        WebDavBackend::with_client(
            client,
            WebDavConfig {
                base_url: url,
                username: user,
                password: SecretString::from(pass),
            },
        )
        .expect("环境提供的配置应当合法"),
    )
}

fn skip_notice() {
    eprintln!("skipped: 未设置 LAVCODE_E2E_WEBDAV_URL/USER/PASS——请经 scripts/webdav_e2e.sh 运行");
}

/// 全链路往返：构造 → LAVCODE2 加密 → 盲上传（原版“本地覆盖云端”语义）→
/// 下载 → 解密 → 与原密码箱逐字段等价（Vault PartialEq 覆盖全部字段，
/// SecretString 按键值比较）。
#[tokio::test]
async fn e2e_encrypted_vault_roundtrips_through_webdav() {
    let Some(b) = backend_from_env() else {
        skip_notice();
        return;
    };
    let path = roundtrip_path();
    let _ = b.delete(path).await;

    let vault = sample_vault();
    let encrypted = encrypt_vault(&vault, PASSWORD).unwrap();
    assert!(
        encrypted.starts_with(b"LAVCODE2"),
        "上传的应是 LAVCODE2 容器（整体加密字节流）"
    );

    // 盲上传（snapshot=None）。
    let outcome = upload_conservative(&b, path, &encrypted, None)
        .await
        .unwrap();
    assert_eq!(outcome, UploadOutcome::Uploaded);

    // 下载 → 密文逐字节一致 → 解密 → 与原件等价。
    let downloaded = b.download(path).await.unwrap();
    assert_eq!(downloaded, encrypted, "远端密文应与本地逐字节一致");
    let restored = decrypt_vault(&downloaded, PASSWORD).unwrap();
    assert_eq!(restored, vault, "解密后的密码箱应与原件逐字段一致");

    // 敏感字段抽查（防止等价断言掩盖字段损坏）。
    assert_eq!(restored.passwords[0].value.expose_secret(), "s3cret!-a");
    assert_eq!(
        restored.passwords[0].key_value_pairs[0]
            .value
            .expose_secret(),
        "user@example.com"
    );
    assert_eq!(restored.deleted_items.len(), 1);

    b.delete(path).await.unwrap();
}

/// 编辑 → 带快照重同步 → 冲突护栏：第二台设备盲覆盖后，第一台设备持
/// 过期快照的上传必须被拒绝（远端保持第二台版本）；重取快照后上传成功，
/// 最终远端解密结果包含第一台的编辑。
#[tokio::test]
async fn e2e_edit_resync_and_conflict_guard() {
    let Some(b) = backend_from_env() else {
        skip_notice();
        return;
    };
    let path = conflict_path();
    let _ = b.delete(path).await;

    // 第一台设备：上传原件并取快照。
    let vault = sample_vault();
    let encrypted = encrypt_vault(&vault, PASSWORD).unwrap();
    upload_conservative(&b, path, &encrypted, None)
        .await
        .unwrap();
    let snapshot = b.stat(path).await.unwrap();
    assert!(snapshot.is_some(), "上传后应能取到版本快照");

    // 第一台设备编辑：改一个密码 + 新增条目 + touch。
    let mut edited = vault.clone();
    edited.passwords[0].value = SecretString::from("rotated-pwd");
    edited.passwords.push(PasswordItem::new(
        edited.folders[0].id.clone(),
        "新增条目",
        "new-pwd",
        9,
    ));
    edited.touch();
    let edited_bytes = encrypt_vault(&edited, PASSWORD).unwrap();
    let outcome = upload_conservative(&b, path, &edited_bytes, snapshot.as_ref())
        .await
        .unwrap();
    assert_eq!(outcome, UploadOutcome::Uploaded, "快照未变应上传成功");

    // 第二台设备不知情，盲上传一个不同版本（改“邮箱”条目标题）。
    let mut other = sample_vault();
    other.passwords[1].title = "邮箱-设备B".to_string();
    other.touch();
    let other_bytes = encrypt_vault(&other, PASSWORD).unwrap();
    b.upload(path, &other_bytes).await.unwrap();

    // 第一台设备仍持**旧快照**继续上传 → 必须拒绝，远端保持第二台版本。
    let outcome = upload_conservative(&b, path, &edited_bytes, snapshot.as_ref())
        .await
        .unwrap();
    match outcome {
        UploadOutcome::Refused { .. } => {}
        UploadOutcome::Uploaded => {
            panic!("远端已被设备 B 覆盖，第一台设备持过期快照的上传必须被拒绝")
        }
    }
    let remote = b.download(path).await.unwrap();
    assert_eq!(remote, other_bytes, "拒绝后远端必须保持设备 B 的版本");

    // 重取快照后上传编辑版（简化合并策略：以最新编辑为准）。
    let fresh = b.stat(path).await.unwrap();
    let outcome = upload_conservative(&b, path, &edited_bytes, fresh.as_ref())
        .await
        .unwrap();
    assert_eq!(outcome, UploadOutcome::Uploaded);

    // 最终远端解密：包含第一台设备的编辑（4 条目 + 改过的密码）。
    let final_vault = decrypt_vault(&b.download(path).await.unwrap(), PASSWORD).unwrap();
    assert_eq!(final_vault.passwords.len(), 4);
    assert_eq!(
        final_vault.passwords[0].value.expose_secret(),
        "rotated-pwd"
    );
    assert!(
        final_vault.passwords.iter().any(|p| p.title == "新增条目"),
        "最终远端应包含新增条目"
    );

    b.delete(path).await.unwrap();
}
