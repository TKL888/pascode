<script lang="ts">
  /**
   * GitHub OAuth 设备码登录（Device Flow）：
   * 点“使用 GitHub 登录”→ 申请设备码 → 展示一次性代码并打开授权页 →
   * 轮询直到用户在浏览器授权 → Token 自动写入系统凭据库。
   * 不需要手动创建 PAT；Client ID 由调用方（设置页）提供并保存。
   */
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import {
    githubDeviceCancel,
    githubDevicePoll,
    githubDeviceStart,
    githubOpenUrl,
    type DeviceCodeDto,
  } from "../lib/api";

  let {
    clientId = "",
    onPersist,
    onSuccess,
  }: {
    clientId?: string;
    onPersist?: () => Promise<void> | void;
    onSuccess?: () => void;
  } = $props();

  type Phase = "idle" | "starting" | "waiting" | "success" | "error";

  let phase = $state<Phase>("idle");
  let device = $state<DeviceCodeDto | null>(null);
  let message = $state("");
  let error = $state("");
  let copied = $state(false);

  let interval = 5;
  let pollTimer: ReturnType<typeof setTimeout> | undefined;
  let copiedTimer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    return () => {
      clearTimeout(pollTimer);
      clearTimeout(copiedTimer);
      void githubDeviceCancel();
    };
  });

  function schedule() {
    clearTimeout(pollTimer);
    pollTimer = setTimeout(() => void poll(), interval * 1000);
  }

  async function start() {
    if (phase === "starting" || phase === "waiting") return;
    phase = "starting";
    error = "";
    message = "";
    try {
      // 先保存设置，确保 Client ID / Owner / Repo 已落盘。
      await onPersist?.();
      const code = await githubDeviceStart(clientId);
      device = code;
      interval = Math.max(1, code.interval || 5);
      phase = "waiting";
      message = "等待在浏览器中授权…";
      try {
        await githubOpenUrl(code.verificationUri);
      } catch {
        // 打不开浏览器时保留授权页地址，用户可手动访问。
      }
      schedule();
    } catch (err) {
      phase = "error";
      error = String(err);
    }
  }

  async function poll() {
    if (phase !== "waiting") return;
    try {
      const result = await githubDevicePoll();
      if (result.status === "success") {
        phase = "success";
        message = result.message;
        device = null;
        onSuccess?.();
        return;
      }
      if (result.status === "pending" || result.status === "slow_down") {
        interval = Math.max(1, result.interval || interval);
        message = result.message;
        schedule();
        return;
      }
      phase = "error";
      error = result.message || "GitHub 登录失败";
      device = null;
    } catch (err) {
      phase = "error";
      error = String(err);
    }
  }

  function cancel() {
    clearTimeout(pollTimer);
    void githubDeviceCancel();
    phase = "idle";
    device = null;
    message = "";
  }

  async function openPage() {
    if (!device) return;
    try {
      await githubOpenUrl(device.verificationUri);
    } catch (err) {
      error = String(err);
    }
  }

  async function copyCode() {
    if (!device) return;
    try {
      await writeText(device.userCode);
      copied = true;
      clearTimeout(copiedTimer);
      copiedTimer = setTimeout(() => (copied = false), 1500);
    } catch (err) {
      error = String(err);
    }
  }
</script>

<div class="gh-login">
  {#if phase === "waiting" && device}
    <div class="code-block">
      <span class="code">{device.userCode}</span>
      <button type="button" class="mini" onclick={copyCode}>
        {copied ? "已复制" : "复制代码"}
      </button>
    </div>
    <p class="msg">{message}</p>
    <div class="row">
      <button type="button" class="accent" onclick={openPage}>打开 GitHub 授权页</button>
      <button type="button" class="ghost" onclick={cancel}>取消</button>
    </div>
    <p class="hint">
      在浏览器打开 {device.verificationUri}，输入上方代码并授权。授权完成后本窗口会自动继续。
    </p>
  {:else if phase === "success"}
    <p class="success">GitHub 登录成功，Token 已保存到系统凭据库。</p>
    <button type="button" class="ghost" onclick={start}>重新登录</button>
  {:else}
    <button
      type="button"
      class="accent"
      disabled={phase === "starting"}
      onclick={start}
    >
      {phase === "starting" ? "正在申请设备码…" : "使用 GitHub 登录"}
    </button>
    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}
    <p class="hint">
      需要 GitHub OAuth App 的 Client ID（在应用设置中勾选 Enable Device Flow）。
      登录只需在浏览器输入一次性代码，无需手动创建 Token。
    </p>
  {/if}
</div>

<style>
  .gh-login {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 2px 0;
  }

  .accent,
  .ghost {
    height: 32px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0 14px;
    font-size: 13px;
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

  .accent:disabled {
    opacity: 0.6;
  }

  .ghost {
    color: var(--text);
    border: 1px solid var(--line);
  }

  .ghost:hover {
    background: var(--hover);
  }

  .row {
    display: flex;
    gap: 8px;
  }

  .row .accent {
    flex: 1;
  }

  .code-block {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    background: var(--card);
    border: 1px dashed var(--line);
    border-radius: var(--radius-control);
  }

  .code {
    flex: 1;
    text-align: center;
    font-family: var(--font-mono);
    font-size: 20px;
    font-weight: 600;
    letter-spacing: 3px;
    user-select: text;
  }

  .mini {
    flex-shrink: 0;
    font-size: 12px;
    color: var(--accent);
  }

  .mini:hover {
    text-decoration: underline;
  }

  .msg,
  .hint,
  .success,
  .error {
    margin: 0;
    line-height: 1.5;
  }

  .msg {
    font-size: 12px;
    color: var(--text-dim);
  }

  .hint {
    font-size: 11.5px;
    color: var(--text-faint);
    word-break: break-all;
  }

  .success {
    font-size: 12.5px;
    color: var(--success);
  }

  .error {
    font-size: 12px;
    color: var(--danger);
  }
</style>
