//! 同步冲突处理。
//!
//! ## 原版 Lavcode 的同步语义（源码侦察结论，详见 `docs/features.md` §C5）
//!
//! 原版“备份与恢复”对话框（`SyncDialog`）给用户提供三个**显式选择**，
//! 没有任何自动冲突检测：
//!
//! | 原版按钮 | 行为 | 本 crate 的文件级等价物 |
//! |---|---|---|
//! | 云端覆盖本地 | 下载远端 → 直接覆盖本地库 | [`SyncBackend::download`] |
//! | 本地覆盖云端 | 本地 → 加密 → 直接上传覆盖 | [`upload_conservative`] 且 snapshot=`None`（显式盲覆盖） |
//! | 合并（AutoMerge） | 实体级四步合并（见下） | 不在本 crate——实体级算法属后续 vault crate |
//!
//! AutoMerge 四步（原版 `Modules/SqliteSync/Merge.cs`）：
//! 1. 合并双方 DeletedItem 墓碑，删除对应条目；
//! 2. 双方都存在的条目按 `UpdatedAt`（列 `LastEditTime`）较新者获胜；
//! 3. 仅一方存在的条目加入结果；
//! 4. 合并后写回本地并重新上传（旧本地内容先备份到 History 目录）。
//!
//! ## 本 crate 的策略：保守默认（检测到远程已修改则拒绝自动覆盖）
//!
//! 原版策略并非“不明确”，而是“每次操作由用户选”——代价是两台设备同时
//! 编辑会静默互相覆盖（仅有 History 备份兜底）。本 crate 在文件级提供
//! [`upload_conservative`] 作为默认护栏：上传前对比版本快照与远端当前
//! 状态，不一致即拒绝写入，把决定权交回上层（上层可呈现原版三按钮语义，
//! 或后续的实体级 AutoMerge）。

use crate::backend::{RemoteVersion, SyncBackend};
use crate::error::Result;

/// [`upload_conservative`] 的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadOutcome {
    /// 上传已完成。
    Uploaded,

    /// 远端状态与快照不一致，已拒绝自动覆盖；**远端内容未被改动**。
    ///
    /// 上层应提示用户选择：重新下载并合并（实体级 AutoMerge，后续 vault
    /// crate）、强制覆盖（以 snapshot=`None` 重试），或放弃本地修改。
    Refused {
        /// 下载时记录的版本快照（`None` = 当时不存在）。
        expected: Option<RemoteVersion>,
        /// 远端当前实际版本（`None` = 已被删除）。
        actual: Option<RemoteVersion>,
    },
}

/// 保守上传：检测到远程自快照后已被修改时拒绝自动覆盖。
///
/// `snapshot` 的四象限语义：
/// - `None`：调用方显式选择“盲覆盖”（原版“本地覆盖云端”语义），直接上传；
/// - `Some(v)` 且远端版本未变：上传；
/// - `Some(v)` 但远端版本已变：[`UploadOutcome::Refused`]，不写远端；
/// - `Some(v)` 但远端已被删除：[`UploadOutcome::Refused`]（`actual = None`）——
///   删除也是一种远程修改。
///
/// 注意：这是客户端侧的 check-then-act，stat 与 upload 之间存在 TOCTOU 窗口。
/// GitHub 后端的 PUT 携带 blob sha，服务端会再做一次乐观并发校验
/// （并发修改 → 409 → [`SyncError::RemoteChanged`](crate::error::SyncError::RemoteChanged)），
/// 因此对 GitHub 实际是双层防护；WebDAV 普通 PUT 无服务端条件写
/// （RFC 4918 `If` + ETag 各服务器支持不一，未启用），窗口存在但极小，
/// 且原版行为本来是无校验覆盖——本策略只严不松。
pub async fn upload_conservative(
    backend: &dyn SyncBackend,
    remote_path: &str,
    data: &[u8],
    snapshot: Option<&RemoteVersion>,
) -> Result<UploadOutcome> {
    let actual = backend.stat(remote_path).await?;
    let Some(expected) = snapshot else {
        // 显式盲覆盖（原版“本地覆盖云端”）。
        backend.upload(remote_path, data).await?;
        return Ok(UploadOutcome::Uploaded);
    };
    match &actual {
        None => Ok(UploadOutcome::Refused {
            expected: Some(expected.clone()),
            actual: None,
        }),
        Some(actual) if actual == expected => {
            backend.upload(remote_path, data).await?;
            Ok(UploadOutcome::Uploaded)
        }
        Some(actual) => Ok(UploadOutcome::Refused {
            expected: Some(expected.clone()),
            actual: Some(actual.clone()),
        }),
    }
}
