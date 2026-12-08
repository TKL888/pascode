//! WebDavBackend 集成测试（mockito 打桩服务器）。
//!
//! 覆盖：Basic Auth 请求、PUT/GET/HEAD/DELETE/MKCOL 各动词、状态码 → 语义化
//! 错误映射、ETag/Last-Modified 版本快照、路径校验、base_url 规范化。

use base64::Engine as _;
use lavcode_sync::backend::RemoteVersion;
use lavcode_sync::{SyncBackend, SyncError, WebDavBackend, WebDavConfig};
use mockito::Server;
use secrecy::SecretString;

const PATH: &str = "/dav/Lavcode/sync1.lc";

fn basic_auth(username: &str, password: &str) -> String {
    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(format!("{username}:{password}"))
    )
}

fn backend_for(server: &Server) -> WebDavBackend {
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    WebDavBackend::with_client(
        client,
        WebDavConfig {
            base_url: format!("{}/dav", server.url()),
            username: "alice".into(),
            password: SecretString::from("s3cret".to_string()),
        },
    )
    .unwrap()
}

#[tokio::test]
async fn upload_puts_body_with_basic_auth() {
    let mut server = Server::new_async().await;
    let m = server
        .mock("PUT", PATH)
        .match_header("authorization", basic_auth("alice", "s3cret").as_str())
        .match_body("vault-bytes")
        .with_status(201)
        .create();
    let backend = backend_for(&server);
    backend
        .upload("Lavcode/sync1.lc", b"vault-bytes")
        .await
        .unwrap();
    m.assert_async().await;
}

#[tokio::test]
async fn download_returns_bytes() {
    let mut server = Server::new_async().await;
    let m = server
        .mock("GET", PATH)
        .with_status(200)
        .with_body("hello-vault")
        .create();
    let backend = backend_for(&server);
    assert_eq!(
        backend.download("Lavcode/sync1.lc").await.unwrap(),
        b"hello-vault"
    );
    m.assert_async().await;
}

#[tokio::test]
async fn download_missing_is_not_found() {
    let mut server = Server::new_async().await;
    server.mock("GET", PATH).with_status(404).create();
    let backend = backend_for(&server);
    match backend.download("Lavcode/sync1.lc").await {
        Err(SyncError::NotFound(_)) => {}
        other => panic!("404 应映射为 NotFound，实际：{other:?}"),
    }
}

#[tokio::test]
async fn unauthorized_maps_to_error() {
    let mut server = Server::new_async().await;
    server
        .mock("PUT", PATH)
        .with_status(401)
        .with_body("wrong credentials")
        .create();
    let backend = backend_for(&server);
    match backend.upload("Lavcode/sync1.lc", b"x").await {
        Err(SyncError::Unauthorized(_)) => {}
        other => panic!("401 应映射为 Unauthorized，实际：{other:?}"),
    }
}

#[tokio::test]
async fn exists_true_and_false() {
    let mut server = Server::new_async().await;
    server
        .mock("HEAD", "/dav/Lavcode/sync1.lc")
        .with_status(200)
        .create();
    server
        .mock("HEAD", "/dav/Lavcode/gone.lc")
        .with_status(404)
        .create();
    let backend = backend_for(&server);
    assert!(backend.exists("Lavcode/sync1.lc").await.unwrap());
    assert!(!backend.exists("Lavcode/gone.lc").await.unwrap());
}

#[tokio::test]
async fn delete_is_idempotent() {
    let mut server = Server::new_async().await;
    server
        .mock("DELETE", "/dav/Lavcode/a.lc")
        .with_status(204)
        .create();
    server
        .mock("DELETE", "/dav/Lavcode/b.lc")
        .with_status(404)
        .create();
    let backend = backend_for(&server);
    backend.delete("Lavcode/a.lc").await.unwrap();
    // 幂等语义：404 也视为成功。
    backend.delete("Lavcode/b.lc").await.unwrap();
}

#[tokio::test]
async fn stat_prefers_etag_then_last_modified() {
    let mut server = Server::new_async().await;
    server
        .mock("HEAD", "/dav/Lavcode/etag.lc")
        .with_status(200)
        .with_header("etag", "\"v1\"")
        .with_header("last-modified", "Wed, 21 Oct 2026 07:28:00 GMT")
        .create();
    server
        .mock("HEAD", "/dav/Lavcode/lm.lc")
        .with_status(200)
        .with_header("last-modified", "Wed, 21 Oct 2026 07:28:00 GMT")
        .create();
    server
        .mock("HEAD", "/dav/Lavcode/noversion.lc")
        .with_status(200)
        .create();
    server
        .mock("HEAD", "/dav/Lavcode/missing.lc")
        .with_status(404)
        .create();
    let backend = backend_for(&server);

    assert_eq!(
        backend.stat("Lavcode/etag.lc").await.unwrap(),
        Some(RemoteVersion::Etag("\"v1\"".into()))
    );
    assert_eq!(
        backend.stat("Lavcode/lm.lc").await.unwrap(),
        Some(RemoteVersion::LastModified(
            "Wed, 21 Oct 2026 07:28:00 GMT".into()
        ))
    );
    // 无任何版本头 → 显式 Unsupported，不静默降级。
    match backend.stat("Lavcode/noversion.lc").await {
        Err(SyncError::Unsupported(_)) => {}
        other => panic!("无版本头应为 Unsupported，实际：{other:?}"),
    }
    assert_eq!(backend.stat("Lavcode/missing.lc").await.unwrap(), None);
}

#[tokio::test]
async fn ensure_remote_dir_mkcol_semantics() {
    let mut server = Server::new_async().await;
    server
        .mock("MKCOL", "/dav/Lavcode")
        .match_header("authorization", basic_auth("alice", "s3cret").as_str())
        .with_status(201)
        .create();
    server
        .mock("MKCOL", "/dav/Lavcode2")
        .with_status(405)
        .create();
    server
        .mock("MKCOL", "/dav/Lavcode3")
        .with_status(401)
        .create();
    let backend = backend_for(&server);

    backend.ensure_remote_dir("Lavcode").await.unwrap();
    // 405：目录已存在 = 初始化目的已达成。
    backend.ensure_remote_dir("Lavcode2").await.unwrap();
    // 401：凭据错误必须报出（原版 Init 的验证语义）。
    match backend.ensure_remote_dir("Lavcode3").await {
        Err(SyncError::Unauthorized(_)) => {}
        other => panic!("MKCOL 401 应为 Unauthorized，实际：{other:?}"),
    }
}

#[tokio::test]
async fn base_url_trailing_slash_and_path_slashes_are_normalized() {
    let mut server = Server::new_async().await;
    let m = server.mock("PUT", PATH).with_status(201).create();
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let backend = WebDavBackend::with_client(
        client,
        WebDavConfig {
            // base_url 带尾斜杠、remote_path 带首尾斜杠：应规范化为单斜杠。
            base_url: format!("{}/dav/", server.url()),
            username: "alice".into(),
            password: SecretString::from("s3cret".to_string()),
        },
    )
    .unwrap();
    backend.upload("/Lavcode/sync1.lc/", b"x").await.unwrap();
    m.assert_async().await;
}

#[tokio::test]
async fn invalid_paths_and_base_url_are_rejected() {
    // 本测试不注册 mock，只用 server.url() 拼 base_url，无需 mut。
    let server = Server::new_async().await;
    let backend = backend_for(&server);

    match backend.upload("", b"x").await {
        Err(SyncError::InvalidConfig(_)) => {}
        other => panic!("空路径应为 InvalidConfig，实际：{other:?}"),
    }
    match backend.upload("../etc/passwd", b"x").await {
        Err(SyncError::InvalidConfig(_)) => {}
        other => panic!("`..` 路径应为 InvalidConfig，实际：{other:?}"),
    }

    let bad = WebDavBackend::new(WebDavConfig {
        base_url: "ftp://dav.example.com".into(),
        username: "alice".into(),
        password: SecretString::from("s3cret".to_string()),
    });
    match bad {
        Err(SyncError::InvalidConfig(_)) => {}
        other => panic!("非 http(s) base_url 应为 InvalidConfig，实际：{other:?}"),
    }
}
