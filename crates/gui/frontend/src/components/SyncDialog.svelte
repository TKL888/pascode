<script lang="ts">
  /**
   * 云同步对话框（GitHub / WebDAV 共用）：
   * - 打开时只读查询远端状态；
   * - 显式二选一：上传（本地覆盖云端）/ 下载（云端覆盖本地）；
   * - 下载成功后通知主界面重新加载密码箱。
   */
  import {
    getSyncStatus,
    syncDownload,
    syncUpload,
    type SyncStatusDto,
  } from "../lib/api";
  import UiIcon from "./UiIcon.svelte";

  let {
    open,
    onClose,
    onOpenSettings,
    onDownloaded,
  }: {
    open: boolean;
    onClose: () => void;
    onOpenSettings: () => void;
    onDownloaded: () => void;
  } = $props();

  let status = $state<SyncStatusDto | null>(null);
  let loading = $state(false);
  let busy = $state(false);
  let pending = $state<null | "upload" | "download">(null);
  let message = $state("");
  let messageIsError = $state(false);
  let successTitle = $state("");
  let successDetail = $state("");

  let wasOpen = false;

  $effect(() => {
    if (open && !wasOpen) {
      wasOpen = true;
      void refresh();
    }
    if (!open) {
      wasOpen = false;
      status = null;
      pending = null;
      message = "";
      successTitle = "";
      successDetail = "";
    }
  });

  async function refresh() {
    loading = true;
    message = "";
    try {
      status = await getSyncStatus();
    } catch (err) {
      message = String(err);
      messageIsError = true;
    } finally {
      loading = false;
    }
  }

  async function run() {
    if (!pending || busy) return;
    const action = pending;
    busy = true;
    message = "";
    messageIsError = false;
    successTitle = "";
    successDetail = "";
    try {
      if (action === "upload") {
        successDetail = await syncUpload();
        successTitle = "成功上传云端";
      } else {
        await syncDownload();
        successTitle = "已从云端恢复";
        successDetail = "本地密码箱已替换为云端版本";
        onDownloaded();
      }
      pending = null;
      await refresh();
    } catch (err) {
      message = String(err);
      messageIsError = true;
      successTitle = "";
      successDetail = "";
    } finally {
      busy = false;
    }
  }
</script>

{#if open}
  <div class="scrim" onclick={onClose}></div>
  <div class="dialog" role="dialog" aria-modal="true" aria-label="云同步">
    <div class="head">
      <h2>云同步</h2>
      <button type="button" class="close" title="关闭" onclick={onClose}>✕</button>
    </div>

    {#if loading && !status}
      <p class="loading">正在读取远端状态…</p>
    {:else if status}
      <div class="provider">
        <span class="provider-label">{status.label}</span>
        {#if status.target}
          <span class="provider-target">{status.target}</span>
        {/if}
        <span class="badge" class:ok={status.configured}>
          {status.configured ? "已配置" : "未配置"}
        </span>
      </div>

      <p class="detail" class:error={!status.configured}>{status.detail}</p>
      {#if status.remoteVersion}
        <p class="version">远端版本：{status.remoteVersion}…</p>
      {/if}

      {#if !status.configured}
        <div class="notice">
          <p>
            {#if status.provider === "github"}
              请先在设置中填写 Owner/Repo 与 OAuth App Client ID，并点击“使用 GitHub 登录”（也可手动填写 PAT）。
            {:else if status.provider === "webdav"}
              请先在设置中填写 WebDAV 网址、账号与密码。
            {:else}
              请先在设置中选择同步提供方（GitHub 或 WebDAV），再填写对应凭据。
            {/if}
          </p>
          <button type="button" class="accent" onclick={onOpenSettings}>打开设置</button>
        </div>
      {:else}
        <div class="actions">
          <button
            type="button"
            class="accent"
            disabled={busy}
            onclick={() => (pending = "upload")}
          >
            <UiIcon name="upload" size={16} />
            <span>上传到云端</span>
          </button>
          <button
            type="button"
            class="ghost action"
            disabled={busy}
            onclick={() => (pending = "download")}
          >
            <UiIcon name="download" size={16} />
            <span>从云端下载</span>
          </button>
        </div>
        <p class="hint">
          上传 = 本地覆盖云端；下载 = 云端覆盖本地。首次使用请先在设置中“保存并测试连接”。
        </p>
      {/if}

      {#if pending}
        <div class="confirm">
          <p class="confirm-text">
            {pending === "upload"
              ? "确认用本地密码箱覆盖云端文件？"
              : "确认用云端文件覆盖本地密码箱？"}
          </p>
          <div class="confirm-actions">
            <button
              type="button"
              class="ghost"
              disabled={busy}
              onclick={() => (pending = null)}
            >
              取消
            </button>
            <button type="button" class="accent" disabled={busy} onclick={run}>
              {busy ? "同步中…" : "确认覆盖"}
            </button>
          </div>
        </div>
      {/if}

      {#if successTitle}
        <div class="success-banner" role="status">
          <span class="success-icon" aria-hidden="true">✓</span>
          <div class="success-text">
            <span class="success-title">{successTitle}</span>
            {#if successDetail}
              <span class="success-detail">{successDetail}</span>
            {/if}
          </div>
        </div>
      {/if}
    {/if}

    {#if message}
      <p class="message" class:error={messageIsError} role="status">{message}</p>
    {/if}

    <div class="foot">
      <button type="button" class="ghost" disabled={loading || busy} onclick={refresh}>
        刷新状态
      </button>
      <button type="button" class="ghost" onclick={onClose}>关闭</button>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 70;
    background: rgba(0, 0, 0, 0.25);
  }

  .dialog {
    position: fixed;
    z-index: 71;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: 440px;
    max-width: 92vw;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 20px 24px 18px;
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--line);
    border-radius: 8px;
    box-shadow: var(--shadow-flyout);
  }

  .head {
    display: flex;
    align-items: center;
  }

  .head h2 {
    margin: 0;
    font-size: 20px;
    font-weight: 600;
  }

  .close {
    margin-left: auto;
    width: 30px;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--danger);
    font-size: 14px;
    border-radius: var(--radius-control);
  }

  .close:hover {
    background: var(--hover);
  }

  .loading {
    margin: 6px 0 2px;
    font-size: 13px;
    color: var(--text-dim);
  }

  .provider {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }

  .provider-label {
    font-size: 15px;
    font-weight: 600;
    flex-shrink: 0;
  }

  .provider-target {
    min-width: 0;
    font-size: 12px;
    color: var(--text-dim);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .badge {
    margin-left: auto;
    flex-shrink: 0;
    padding: 2px 8px;
    font-size: 11px;
    color: var(--text-dim);
    background: var(--card-solid);
    border-radius: var(--radius-pill);
  }

  .badge.ok {
    color: var(--accent);
    background: var(--accent-soft);
  }

  .detail {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--text-dim);
  }

  .detail.error {
    color: var(--danger);
  }

  .version {
    margin: 0;
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-faint);
  }

  .actions {
    display: flex;
    gap: 8px;
    margin-top: 4px;
  }

  .actions button {
    flex: 1;
  }

  .accent,
  .ghost {
    height: 34px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 0 14px;
    font-size: 14px;
    border-radius: var(--radius-control);
  }

  .accent {
    color: var(--on-accent);
    background: var(--accent);
    border: 1px solid transparent;
  }

  .accent:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .ghost {
    color: var(--text);
    background: transparent;
    border: 1px solid var(--line);
  }

  .ghost:hover:not(:disabled) {
    background: var(--hover);
  }

  .accent:disabled,
  .ghost:disabled {
    opacity: 0.55;
  }

  .hint {
    margin: 0;
    font-size: 11.5px;
    line-height: 1.5;
    color: var(--text-faint);
  }

  .notice {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    background: var(--card);
    border-radius: var(--radius-card);
  }

  .notice p {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--text-dim);
  }

  .notice .accent {
    align-self: flex-start;
  }

  .confirm {
    margin-top: 2px;
    padding: 10px 12px;
    border: 1px solid color-mix(in srgb, var(--danger) 40%, transparent);
    background: color-mix(in srgb, var(--danger) 8%, transparent);
    border-radius: var(--radius-card);
  }

  .confirm-text {
    margin: 0 0 8px;
    font-size: 13px;
    color: var(--text);
  }

  .confirm-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .confirm-actions .accent {
    background: var(--danger);
    color: #ffffff;
  }

  .success-banner {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    margin-top: 2px;
    padding: 10px 12px;
    border: 1px solid color-mix(in srgb, var(--success) 42%, transparent);
    background: color-mix(in srgb, var(--success) 10%, transparent);
    border-radius: var(--radius-card);
    animation: success-in 0.18s ease-out;
  }

  .success-icon {
    width: 20px;
    height: 20px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    font-weight: 700;
    color: var(--success);
    border: 1px solid var(--success);
    border-radius: 50%;
  }

  .success-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .success-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--success);
  }

  .success-detail {
    font-size: 11.5px;
    line-height: 1.4;
    color: var(--text-dim);
    word-break: break-word;
  }

  @keyframes success-in {
    from {
      opacity: 0;
      transform: translateY(-3px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .message {
    margin: 2px 0 0;
    font-size: 12px;
    color: var(--success);
  }

  .message.error {
    color: var(--danger);
  }

  .foot {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 6px;
  }
</style>
