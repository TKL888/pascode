//! 保守冲突策略测试（内存 fake 后端，覆盖 `upload_conservative` 四象限）。

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use lavcode_sync::backend::{RemoteVersion, SyncBackend};
use lavcode_sync::conflict::{UploadOutcome, upload_conservative};
use lavcode_sync::{Result, SyncError};

/// 内存版 SyncBackend：每次上传版本 +1，用于模拟远端演进。
#[derive(Default)]
struct MemBackend {
    files: Mutex<HashMap<String, (Vec<u8>, u64)>>,
}

#[async_trait]
impl SyncBackend for MemBackend {
    async fn upload(&self, remote_path: &str, data: &[u8]) -> Result<()> {
        let mut files = self.files.lock().unwrap();
        let next = files.get(remote_path).map_or(1, |(_, v)| v + 1);
        files.insert(remote_path.to_string(), (data.to_vec(), next));
        Ok(())
    }

    async fn download(&self, remote_path: &str) -> Result<Vec<u8>> {
        let files = self.files.lock().unwrap();
        files
            .get(remote_path)
            .map(|(d, _)| d.clone())
            .ok_or_else(|| SyncError::NotFound(remote_path.to_string()))
    }

    async fn exists(&self, remote_path: &str) -> Result<bool> {
        Ok(self.files.lock().unwrap().contains_key(remote_path))
    }

    async fn delete(&self, remote_path: &str) -> Result<()> {
        self.files.lock().unwrap().remove(remote_path);
        Ok(())
    }

    async fn stat(&self, remote_path: &str) -> Result<Option<RemoteVersion>> {
        Ok(self
            .files
            .lock()
            .unwrap()
            .get(remote_path)
            .map(|(_, v)| RemoteVersion::Sha(format!("v{v}"))))
    }
}

const PATH: &str = "Lavcode/sync1.lc";

/// 象限 1：无快照 = 显式盲覆盖（原版“本地覆盖云端”语义），始终上传。
#[tokio::test]
async fn blind_overwrite_without_snapshot() {
    let backend = MemBackend::default();
    backend.upload(PATH, b"remote-v1").await.unwrap();

    let outcome = upload_conservative(&backend, PATH, b"local", None)
        .await
        .unwrap();
    assert_eq!(outcome, UploadOutcome::Uploaded);
    assert_eq!(&backend.download(PATH).await.unwrap(), b"local");
}

/// 象限 2：快照与远端一致 → 安全上传。
#[tokio::test]
async fn unchanged_snapshot_uploads() {
    let backend = MemBackend::default();
    backend.upload(PATH, b"remote-v1").await.unwrap();
    let snapshot = backend.stat(PATH).await.unwrap();

    let outcome = upload_conservative(&backend, PATH, b"local", snapshot.as_ref())
        .await
        .unwrap();
    assert_eq!(outcome, UploadOutcome::Uploaded);
    assert_eq!(&backend.download(PATH).await.unwrap(), b"local");
}

/// 象限 3：远端已被他人修改 → 拒绝覆盖，且远端内容必须原封不动。
#[tokio::test]
async fn changed_remote_refuses_and_preserves_content() {
    let backend = MemBackend::default();
    backend.upload(PATH, b"remote-v1").await.unwrap();
    let snapshot = backend.stat(PATH).await.unwrap();

    // 另一台设备抢先上传。
    backend.upload(PATH, b"other-device").await.unwrap();

    let outcome = upload_conservative(&backend, PATH, b"local", snapshot.as_ref())
        .await
        .unwrap();
    assert_eq!(
        outcome,
        UploadOutcome::Refused {
            expected: Some(RemoteVersion::Sha("v1".into())),
            actual: Some(RemoteVersion::Sha("v2".into())),
        }
    );
    // 拒绝后远端必须保持他人版本。
    assert_eq!(&backend.download(PATH).await.unwrap(), b"other-device");
}

/// 象限 4：快照存在但远端已被删除 → 同样拒绝（删除也是远程修改）。
#[tokio::test]
async fn deleted_remote_refuses() {
    let backend = MemBackend::default();
    backend.upload(PATH, b"remote-v1").await.unwrap();
    let snapshot = backend.stat(PATH).await.unwrap();
    backend.delete(PATH).await.unwrap();

    let outcome = upload_conservative(&backend, PATH, b"local", snapshot.as_ref())
        .await
        .unwrap();
    assert_eq!(
        outcome,
        UploadOutcome::Refused {
            expected: Some(RemoteVersion::Sha("v1".into())),
            actual: None,
        }
    );
    assert!(!backend.exists(PATH).await.unwrap());
}

/// 新文件 + 无快照 → 直接创建上传。
#[tokio::test]
async fn new_file_without_snapshot_uploads() {
    let backend = MemBackend::default();
    let outcome = upload_conservative(&backend, PATH, b"first", None)
        .await
        .unwrap();
    assert_eq!(outcome, UploadOutcome::Uploaded);
    assert_eq!(&backend.download(PATH).await.unwrap(), b"first");
}
