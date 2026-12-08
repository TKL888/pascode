//! WebDAV 真实服务器端到端测试（收尾阶段任务 2：同步端到端验证）。
//!
//! 单元级打桩测试在 `webdav.rs`（mockito，验证请求形状与错误映射）；本文件
//! 对**真实 HTTP 服务器**验证：真实 socket、真实 reqwest/hyper 客户端栈、
//! Basic Auth、内容哈希 ETag。服务器由 `scripts/webdav_e2e_server.py` 提供
//! （本机无 Docker，bytemark/webdav 不可用，stdlib 实现为替代方案），
//! 经 `scripts/webdav_e2e.sh` 编排启动并注入环境变量。
//!
//! 未设置 `LAVCODE_E2E_WEBDAV_URL` / `LAVCODE_E2E_WEBDAV_USER` /
//! `LAVCODE_E2E_WEBDAV_PASS` 时全部测试打印跳过说明并直接返回——
//! `cargo test --workspace` 因此不依赖任何外部进程。

use std::time::Duration;

use lavcode_sync::backend::RemoteVersion;
use lavcode_sync::conflict::{UploadOutcome, upload_conservative};
use lavcode_sync::{SyncBackend, SyncError, WebDavBackend, WebDavConfig};
use secrecy::SecretString;

/// 读取 e2e 环境变量三元组；任一缺失即视为未编排。
fn env_triple() -> Option<(String, String, String)> {
    Some((
        std::env::var("LAVCODE_E2E_WEBDAV_URL").ok()?,
        std::env::var("LAVCODE_E2E_WEBDAV_USER").ok()?,
        std::env::var("LAVCODE_E2E_WEBDAV_PASS").ok()?,
    ))
}

fn skip_notice() {
    eprintln!("skipped: 未设置 LAVCODE_E2E_WEBDAV_URL/USER/PASS——请经 scripts/webdav_e2e.sh 运行");
}

fn backend(url: &str, user: &str, pass: &str) -> WebDavBackend {
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(30))
        .build()
        .expect("reqwest 客户端构造不应失败");
    WebDavBackend::with_client(
        client,
        WebDavConfig {
            base_url: url.to_string(),
            username: user.to_string(),
            password: SecretString::from(pass.to_string()),
        },
    )
    .expect("环境提供的配置应当合法")
}

fn backend_from_env() -> Option<WebDavBackend> {
    let (url, user, pass) = env_triple()?;
    Some(backend(&url, &user, &pass))
}

/// 字节级往返完整性：1 MiB 确定性载荷上传 → 下载必须逐字节一致。
#[tokio::test]
async fn e2e_roundtrip_is_byte_identical() {
    let Some(b) = backend_from_env() else {
        skip_notice();
        return;
    };
    let path = "Lavcode/e2e-roundtrip.lc";
    let _ = b.delete(path).await; // 清理可能的残留（幂等）。

    let payload: Vec<u8> = (0..1024 * 1024).map(|i| (i % 251) as u8).collect();
    b.upload(path, &payload).await.unwrap();
    assert!(b.exists(path).await.unwrap(), "上传后 exists 应为 true");

    let downloaded = b.download(path).await.unwrap();
    assert_eq!(downloaded.len(), payload.len(), "下载长度应一致");
    assert_eq!(downloaded, payload, "1 MiB 往返必须逐字节一致");

    b.delete(path).await.unwrap();
    assert!(!b.exists(path).await.unwrap(), "删除后 exists 应为 false");
}

/// MKCOL 初始化语义（原版 `DavSyncHelper.Init()` 等价）：首次创建 201，
/// 目录已存在 405——两次都必须映射为 Ok（凭据有效即初始化目的达成）。
#[tokio::test]
async fn e2e_mkcol_is_reentrant() {
    let Some(b) = backend_from_env() else {
        skip_notice();
        return;
    };
    b.ensure_remote_dir("Lavcode").await.unwrap();
    b.ensure_remote_dir("Lavcode").await.unwrap();
}

/// 真实服务器上的冲突检测：ETag 快照过期 → Refused 且远端保持他人版本；
/// 重取快照 → Uploaded；盲覆盖（snapshot=None，原版“本地覆盖云端”）→ 恒 Uploaded。
#[tokio::test]
async fn e2e_conflict_detection_with_real_etag() {
    let Some(b) = backend_from_env() else {
        skip_notice();
        return;
    };
    let path = "Lavcode/e2e-conflict.lc";
    let _ = b.delete(path).await;

    // 设备 A 上传 v1 并取版本快照。
    b.upload(path, b"device-a-v1").await.unwrap();
    let snapshot = b.stat(path).await.unwrap();
    assert!(
        matches!(snapshot, Some(RemoteVersion::Etag(_))),
        "测试服务器应提供 ETag 版本标识，实际：{snapshot:?}"
    );

    // 设备 B 覆盖为 v2（模拟并发编辑，盲 PUT）。
    b.upload(path, b"device-b-v2").await.unwrap();

    // 设备 A 持过期快照保守上传 → 必须拒绝，且远端保持 B 的版本。
    let outcome = upload_conservative(&b, path, b"device-a-edited", snapshot.as_ref())
        .await
        .unwrap();
    match outcome {
        UploadOutcome::Refused { expected, actual } => {
            assert_eq!(expected, snapshot, "expected 应是下载时的快照");
            assert_ne!(actual, snapshot, "actual 应是远端当前新版本");
        }
        UploadOutcome::Uploaded => panic!("过期快照的保守上传必须被拒绝"),
    }
    assert_eq!(
        &b.download(path).await.unwrap(),
        b"device-b-v2",
        "拒绝后远端必须保持设备 B 的内容"
    );

    // 重取快照 → 保守上传成功。
    let fresh = b.stat(path).await.unwrap();
    let outcome = upload_conservative(&b, path, b"device-a-merged", fresh.as_ref())
        .await
        .unwrap();
    assert_eq!(outcome, UploadOutcome::Uploaded, "新鲜快照应上传成功");
    assert_eq!(&b.download(path).await.unwrap(), b"device-a-merged");

    // 盲覆盖 → 无论远端状态如何都成功（原版语义）。
    let outcome = upload_conservative(&b, path, b"forced-overwrite", None)
        .await
        .unwrap();
    assert_eq!(outcome, UploadOutcome::Uploaded);
    assert_eq!(&b.download(path).await.unwrap(), b"forced-overwrite");

    b.delete(path).await.unwrap();
}

/// 错误密码：服务器 401 必须映射为 Unauthorized。
/// （同时验证测试服务器在 401 前消费了请求体——keep-alive 连接不被污染，
/// 客户端拿到的是语义化错误而非传输层错误。）
#[tokio::test]
async fn e2e_wrong_password_is_unauthorized() {
    let Some((url, user, _)) = env_triple() else {
        skip_notice();
        return;
    };
    let bad = backend(&url, &user, "definitely-wrong-password");
    match bad.upload("Lavcode/e2e-auth.lc", b"x").await {
        Err(SyncError::Unauthorized(_)) => {}
        other => panic!("错误密码应映射为 Unauthorized，实际：{other:?}"),
    }
}

/// ETag 跟踪内容变化（冲突检测的基础）：不同内容 → 不同版本标识。
#[tokio::test]
async fn e2e_etag_tracks_content_changes() {
    let Some(b) = backend_from_env() else {
        skip_notice();
        return;
    };
    let path = "Lavcode/e2e-etag.lc";
    let _ = b.delete(path).await;

    b.upload(path, b"v1").await.unwrap();
    let v1 = b.stat(path).await.unwrap();
    b.upload(path, b"v2-different-content").await.unwrap();
    let v2 = b.stat(path).await.unwrap();

    assert!(matches!(v1, Some(RemoteVersion::Etag(_))));
    assert_ne!(v1, v2, "内容变化后 ETag 必须变化");

    b.delete(path).await.unwrap();
}
