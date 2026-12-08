//! GithubBackend 集成测试（mockito 打桩 Contents API）。
//!
//! 覆盖：base64 解码下载、sha 乐观并发（更新携 sha / 409 → RemoteChanged）、
//! 限速与认证错误映射、幂等删除、版本快照、大文件 Unsupported。

use lavcode_sync::backend::RemoteVersion;
use lavcode_sync::{GithubBackend, GithubConfig, SyncBackend, SyncError};
use mockito::Server;
use secrecy::SecretString;

const API_PATH: &str = "/repos/lav/LavcodeStorage/contents/Lavcode/sync1.lc";

fn backend_for(server: &Server) -> GithubBackend {
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    GithubBackend::with_client(
        client,
        GithubConfig {
            token: SecretString::from("ghp_test".to_string()),
            owner: "lav".into(),
            repo: "LavcodeStorage".into(),
            api_base: Some(server.url()),
        },
    )
    .unwrap()
}

fn entry_json(content_b64: &str, sha: &str, size: u64) -> String {
    format!(r#"{{"content":"{content_b64}","encoding":"base64","sha":"{sha}","size":{size}}}"#)
}

#[tokio::test]
async fn download_decodes_base64_with_bearer_auth() {
    let mut server = Server::new_async().await;
    let m = server
        .mock("GET", API_PATH)
        .match_header("authorization", "Bearer ghp_test")
        .with_status(200)
        .with_body(entry_json("aGVsbG8=", "abc123", 5))
        .create();
    let backend = backend_for(&server);
    assert_eq!(
        backend.download("Lavcode/sync1.lc").await.unwrap(),
        b"hello"
    );
    m.assert_async().await;
}

#[tokio::test]
async fn download_missing_is_not_found() {
    let mut server = Server::new_async().await;
    server.mock("GET", API_PATH).with_status(404).create();
    let backend = backend_for(&server);
    match backend.download("Lavcode/sync1.lc").await {
        Err(SyncError::NotFound(_)) => {}
        other => panic!("404 应映射为 NotFound，实际：{other:?}"),
    }
}

#[tokio::test]
async fn oversized_file_is_unsupported_not_silent_empty() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", API_PATH)
        .with_status(200)
        // 超出 Contents API 限制时 encoding 非 base64 且 content 为空。
        .with_body(r#"{"content":"","encoding":"none","sha":"big1","size":5242880}"#)
        .create();
    let backend = backend_for(&server);
    match backend.download("Lavcode/sync1.lc").await {
        Err(SyncError::Unsupported(_)) => {}
        other => panic!("大文件应为 Unsupported，不能静默返回空内容：{other:?}"),
    }
}

#[tokio::test]
async fn upload_update_carries_current_sha() {
    let mut server = Server::new_async().await;
    let get = server
        .mock("GET", API_PATH)
        .with_status(200)
        .with_body(entry_json("b2xk", "abc123", 3))
        .create();
    let put = server
        .mock("PUT", API_PATH)
        .match_request(|request| {
            let body = request.utf8_lossy_body().unwrap_or_default();
            body.contains(r#""sha":"abc123""#) && body.contains(r#""content":"aGVsbG8=""#)
        })
        .with_status(200)
        .create();
    let backend = backend_for(&server);
    backend.upload("Lavcode/sync1.lc", b"hello").await.unwrap();
    get.assert_async().await;
    put.assert_async().await;
}

#[tokio::test]
async fn upload_creates_when_file_missing() {
    let mut server = Server::new_async().await;
    let get = server.mock("GET", API_PATH).with_status(404).create();
    let put = server.mock("PUT", API_PATH).with_status(201).create();
    let backend = backend_for(&server);
    backend.upload("Lavcode/sync1.lc", b"new").await.unwrap();
    get.assert_async().await;
    put.assert_async().await;
}

#[tokio::test]
async fn upload_conflict_maps_to_remote_changed() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", API_PATH)
        .with_status(200)
        .with_body(entry_json("b2xk", "stale-sha", 3))
        .create();
    server
        .mock("PUT", API_PATH)
        .with_status(409)
        .with_body(r#"{"message":"Conflict"}"#)
        .create();
    let backend = backend_for(&server);
    match backend.upload("Lavcode/sync1.lc", b"hello").await {
        Err(SyncError::RemoteChanged { .. }) => {}
        other => panic!("409 应映射为 RemoteChanged，实际：{other:?}"),
    }
}

#[tokio::test]
async fn delete_removes_with_sha_and_is_idempotent() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/repos/lav/LavcodeStorage/contents/Lavcode/a.lc")
        .with_status(200)
        .with_body(entry_json("", "del-sha", 0))
        .create();
    let del = server
        .mock("DELETE", "/repos/lav/LavcodeStorage/contents/Lavcode/a.lc")
        .match_request(|request| {
            request
                .utf8_lossy_body()
                .unwrap_or_default()
                .contains(r#""sha":"del-sha""#)
        })
        .with_status(200)
        .create();
    // 不存在的路径：GET 404 → 直接 Ok；若实现误发 DELETE 会拿到 500 而失败。
    server
        .mock("GET", "/repos/lav/LavcodeStorage/contents/Lavcode/gone.lc")
        .with_status(404)
        .create();
    server
        .mock(
            "DELETE",
            "/repos/lav/LavcodeStorage/contents/Lavcode/gone.lc",
        )
        .with_status(500)
        .create();
    let backend = backend_for(&server);

    backend.delete("Lavcode/a.lc").await.unwrap();
    backend.delete("Lavcode/gone.lc").await.unwrap();
    del.assert_async().await;
}

#[tokio::test]
async fn rate_limit_and_forbidden_mapping() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/repos/lav/LavcodeStorage/contents/rl.lc")
        .with_status(403)
        .with_header("x-ratelimit-remaining", "0")
        .with_body(r#"{"message":"API rate limit exceeded"}"#)
        .create();
    server
        .mock("GET", "/repos/lav/LavcodeStorage/contents/fb.lc")
        .with_status(403)
        .with_body(r#"{"message":"Resource not accessible by integration"}"#)
        .create();
    let backend = backend_for(&server);

    match backend.download("rl.lc").await {
        Err(SyncError::RateLimited) => {}
        other => panic!("403+remaining=0 应为 RateLimited，实际：{other:?}"),
    }
    match backend.download("fb.lc").await {
        Err(SyncError::Unauthorized(_)) => {}
        other => panic!("普通 403 应为 Unauthorized，实际：{other:?}"),
    }
}

#[tokio::test]
async fn exists_and_stat_use_contents_entry() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/repos/lav/LavcodeStorage/contents/here.lc")
        .with_status(200)
        .with_body(entry_json("eA==", "sha-here", 1))
        .create();
    server
        .mock("GET", "/repos/lav/LavcodeStorage/contents/gone.lc")
        .with_status(404)
        .create();
    let backend = backend_for(&server);

    assert!(backend.exists("here.lc").await.unwrap());
    assert!(!backend.exists("gone.lc").await.unwrap());
    assert_eq!(
        backend.stat("here.lc").await.unwrap(),
        Some(RemoteVersion::Sha("sha-here".into()))
    );
    assert_eq!(backend.stat("gone.lc").await.unwrap(), None);
}

#[tokio::test]
async fn invalid_config_is_rejected() {
    let backend = GithubBackend::new(GithubConfig {
        token: SecretString::from("t".to_string()),
        owner: "  ".into(),
        repo: "r".into(),
        api_base: None,
    });
    match backend {
        Err(SyncError::InvalidConfig(_)) => {}
        other => panic!("空 owner 应为 InvalidConfig，实际：{other:?}"),
    }
}
