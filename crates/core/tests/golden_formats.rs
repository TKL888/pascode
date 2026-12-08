//! Golden 文件格式测试：对由**项目外部独立工具链**构造的样本文件，
//! 验证 LAVCODE 格式行为（规范 D6 行为一致性验证的格式层落点）。
//!
//! 样本来源与生成方法详见 `docs/compatibility-verification.md`：
//! - `testdata/lavcode1_plain_db.lc`：明文 SQLite 五表密码箱
//!   （sqlite3 CLI 按 `docs/data-model.md` §2.2 重建）→ Rust 版应优雅拒绝；
//! - `testdata/lavcode1_backup_sample.lc`：LAVCODE1 规范加密备份
//!   （openssl：MD5 派生 key + AES-256-CBC + 固定 IV + 72 字节头）
//!   → Rust 版应报 `InvalidMagic`（产品决策：LAVCODE2 不与 LAVCODE1 互通）；
//! - `testdata/lavcode2_node_sample.lc2`：Node（hash-wasm Argon2id +
//!   node:crypto AES-256-GCM）按 LAVCODE2 规范独立创建
//!   → Rust 版应正确解密且内容与脚本写入的固定值一致。
//!
//! 样本缺失时测试给出明确的再生成指引，而不是静默跳过。

use lavcode_core::{CoreError, IconType, StorageType, decrypt_vault};
use secrecy::ExposeSecret;

/// 样本密码（所有 testdata 样本统一使用；均为虚构值）。
const SAMPLE_PASSWORD: &str = "lavcode-test-2026";

fn testdata_path(name: &str) -> std::path::PathBuf {
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("../../testdata");
    path.push(name);
    path
}

fn read_sample(name: &str) -> Vec<u8> {
    let path = testdata_path(name);
    std::fs::read(&path).unwrap_or_else(|err| {
        panic!(
            "缺少样本文件 {}：{err}。请先运行 scripts/make_lavcode1_sample.sh \
             与 scripts/vault-verify/create_lavcode2.mjs 生成样本。",
            path.display()
        )
    })
}

/// LAVCODE1 加密备份：产品决策为不兼容（见 crypto.rs 模块文档），
/// 必须报 `InvalidMagic` 结构化拒绝——不能 panic，也不能误解密出垃圾数据。
#[test]
fn lavcode1_backup_is_gracefully_rejected() {
    let bytes = read_sample("lavcode1_backup_sample.lc");
    match decrypt_vault(&bytes, SAMPLE_PASSWORD) {
        Err(CoreError::InvalidMagic(magic)) => {
            assert_eq!(
                &magic, b"LAVCODE1",
                "拒绝原因应是 LAVCODE1 魔数，实际收到 {magic:?}"
            );
        }
        other => panic!("LAVCODE1 样本应报 InvalidMagic，实际：{other:?}"),
    }
}

/// 明文 SQLite `.lc`（原版本地库形态）：Rust 版密码箱是 LAVCODE2 容器，
/// 对 SQLite 文件同样必须结构化拒绝（魔数不匹配）。
#[test]
fn plain_sqlite_lc_is_gracefully_rejected() {
    let bytes = read_sample("lavcode1_plain_db.lc");
    assert!(
        bytes.starts_with(b"SQLite format 3\0"),
        "样本应是明文 SQLite 库（前 16 字节为格式标识）"
    );
    match decrypt_vault(&bytes, SAMPLE_PASSWORD) {
        Err(CoreError::InvalidMagic(_)) => {}
        other => panic!("明文 SQLite 样本应报 InvalidMagic，实际：{other:?}"),
    }
}

/// Node 独立创建的 LAVCODE2 文件：Rust 版必须能解密，且解析结果与
/// 脚本写入的固定内容一致——证明解析实现的是规范本身而非私有自洽。
#[test]
fn node_made_lavcode2_decrypts_to_expected_content() {
    let bytes = read_sample("lavcode2_node_sample.lc2");
    let vault = decrypt_vault(&bytes, SAMPLE_PASSWORD)
        .expect("Node 独立创建的 LAVCODE2 文件应能被 Rust 版解密");

    assert_eq!(vault.format_version, 1);
    assert_eq!(vault.created_at.to_rfc3339(), "2026-12-01T10:20:30+00:00");
    assert_eq!(vault.modified_at.to_rfc3339(), "2026-12-02T11:22:33+00:00");

    assert_eq!(vault.folders.len(), 1);
    let folder = &vault.folders[0];
    assert_eq!(folder.id, "11111111-1111-4111-8111-111111111111");
    assert_eq!(folder.name, "NodeCreatedFolder");
    assert_eq!(folder.order, 0);
    assert_eq!(folder.icon.icon_type, IconType::Path);
    assert_eq!(folder.icon.value, "M0 0h1v1H0z");

    assert_eq!(vault.passwords.len(), 1);
    let item = &vault.passwords[0];
    assert_eq!(item.id, "33333333-3333-4333-8333-333333333333");
    assert_eq!(item.folder_id, folder.id);
    assert_eq!(item.title, "NodeMadeItem");
    assert_eq!(item.value.expose_secret(), "node-made-password");
    assert_eq!(item.order, 0);
    assert_eq!(item.icon.icon_type, IconType::Path);
    assert_eq!(item.key_value_pairs.len(), 1);
    let kvp = &item.key_value_pairs[0];
    assert_eq!(kvp.id, "44444444-4444-4444-8444-444444444444");
    assert_eq!(kvp.password_id, item.id);
    assert_eq!(kvp.key, "账号");
    assert_eq!(kvp.value.expose_secret(), "node@example.com");

    assert_eq!(vault.deleted_items.len(), 1);
    assert_eq!(
        vault.deleted_items[0].id,
        "77777777-7777-4777-8777-777777777777"
    );
    assert_eq!(vault.deleted_items[0].storage_type, StorageType::Password);
}

/// 错误密码读取 golden 文件：AES-GCM 认证应拒绝（不产生垃圾明文）。
#[test]
fn node_made_lavcode2_wrong_password_is_auth_failure() {
    let bytes = read_sample("lavcode2_node_sample.lc2");
    match decrypt_vault(&bytes, "wrong-password") {
        Err(CoreError::AuthFailure) => {}
        other => panic!("错误密码应报 AuthFailure，实际：{other:?}"),
    }
}
