<script lang="ts">
  /**
   * 解锁页（对标原版 AuthPage）：顶栏 Logo + 斜体版本号；
   * 中央 300px 栏：LAVCODE / “开源、免费、丰富” / 轻量输入框 / 强调色登录按钮。
   */
  import { createVault, openVault, type VaultSummary } from "../lib/api";
  import Logo from "../components/Logo.svelte";

  let {
    onUnlocked,
    notice = "",
  }: {
    onUnlocked: (summary: VaultSummary) => void;
    notice?: string;
  } = $props();

  let vaultPath = $state("");
  let password = $state("");
  let showPassword = $state(false);
  let busy = $state<null | "open" | "create">(null);
  let errorMessage = $state("");

  async function submit(mode: "open" | "create") {
    if (busy !== null) return;
    errorMessage = "";
    const path = vaultPath.trim();
    if (!path) {
      errorMessage = "请输入密码箱文件路径";
      return;
    }
    if (!password) {
      errorMessage = "请输入主密码";
      return;
    }
    busy = mode;
    try {
      const summary =
        mode === "open"
          ? await openVault(path, password)
          : await createVault(path, password);
      onUnlocked(summary);
    } catch (err) {
      errorMessage = String(err);
    } finally {
      busy = null;
    }
  }
</script>

<main class="unlock-page">
  <header class="topbar">
    <div class="logo-cell"><Logo size={32} /></div>
    <span class="version">Lavcode v 0.1.0</span>
  </header>

  <div class="center">
    <h1 class="brand">LAVCODE</h1>
    <p class="slogan">开源、免费、丰富</p>

    {#if notice}
      <p class="notice" role="alert">自动解锁失败：{notice}</p>
    {/if}

    <label class="field">
      <span class="field-label">密码箱文件</span>
      <input
        type="text"
        placeholder="/home/用户名/Documents/passwords.lc"
        bind:value={vaultPath}
        disabled={busy !== null}
      />
    </label>

    <label class="field">
      <span class="field-label">主密码</span>
      <span class="password-row">
        <input
          type={showPassword ? "text" : "password"}
          placeholder="输入主密码"
          bind:value={password}
          disabled={busy !== null}
          onkeydown={(e) => {
            if (e.key === "Enter") submit("open");
          }}
        />
        <button
          type="button"
          class="reveal"
          title={showPassword ? "隐藏密码" : "显示密码"}
          onclick={() => (showPassword = !showPassword)}
        >
          {showPassword ? "隐藏" : "显示"}
        </button>
      </span>
    </label>

    {#if errorMessage}
      <p class="error" role="alert">{errorMessage}</p>
    {/if}

    <button
      type="button"
      class="login-btn"
      disabled={busy !== null}
      onclick={() => submit("open")}
    >
      {busy === "open" ? "正在登录" : "登录"}
    </button>
    <button
      type="button"
      class="link-btn"
      disabled={busy !== null}
      onclick={() => submit("create")}
    >
      {busy === "create" ? "正在创建…" : "创建新密码箱"}
    </button>

    <p class="hint">
      启动时应用会自动创建/打开默认密码箱（密钥存系统凭据库，由电脑登录密码解锁）。
      本页仅用于手动恢复；新密码箱使用 LAVCODE2 格式（Argon2id + AES-256-GCM）。
    </p>
  </div>
</main>

<style>
  .unlock-page {
    position: relative;
    z-index: 1;
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .topbar {
    flex-shrink: 0;
    height: 32px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding-left: 0;
  }

  .logo-cell {
    width: 48px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .version {
    font-size: 15px;
    font-style: italic;
    opacity: 0.4;
  }

  .center {
    flex: 1;
    width: 300px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 12px;
    padding-bottom: 60px;
  }

  .brand {
    margin: 0;
    font-size: 22px;
    font-weight: 600;
    letter-spacing: 3px;
    text-align: center;
  }

  .slogan {
    margin: 0 0 12px;
    font-size: 10px;
    text-align: center;
    opacity: 0.6;
  }

  .notice {
    margin: 0;
    padding: 8px 10px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--danger);
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    border-radius: var(--radius-control);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .field-label {
    font-size: 12px;
    color: var(--text-dim);
  }

  .field input {
    min-height: 36px;
    padding: 6px 10px;
    font: inherit;
    font-size: 14px;
    color: var(--text);
    background: color-mix(in srgb, var(--text) 5%, transparent);
    border: 1px solid transparent;
    border-bottom: 1px solid var(--line);
    border-radius: var(--radius-control);
    outline: none;
  }

  .field input:focus {
    border-bottom-color: var(--accent);
  }

  .field input:disabled {
    opacity: 0.55;
  }

  .password-row {
    display: flex;
    gap: 6px;
  }

  .password-row input {
    flex: 1;
    min-width: 0;
  }

  .reveal {
    min-width: 48px;
    font-size: 12px;
    color: var(--text-dim);
    border: 1px solid var(--line);
    border-radius: var(--radius-control);
  }

  .reveal:hover {
    background: var(--hover);
  }

  .error {
    margin: 0;
    font-size: 12px;
    color: var(--danger);
  }

  .login-btn {
    margin-top: 8px;
    min-height: 36px;
    font-size: 14px;
    color: var(--on-accent);
    background: var(--accent);
    border-radius: var(--radius-control);
  }

  .login-btn:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .login-btn:disabled {
    opacity: 0.6;
  }

  .link-btn {
    min-height: 32px;
    font-size: 13px;
    color: var(--accent);
  }

  .link-btn:hover:not(:disabled) {
    text-decoration: underline;
  }

  .hint {
    margin: 8px 0 0;
    font-size: 11px;
    line-height: 1.5;
    color: var(--text-faint);
  }
</style>
