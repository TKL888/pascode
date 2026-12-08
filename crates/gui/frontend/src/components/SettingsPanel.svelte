<script lang="ts">
  /**
   * 原版 SettingSplitView：右侧滑出的“设置”面板（Header + 分隔线 + 设置行）。
   * 保留本应用的同步/外观配置能力，行样式对齐 UWP SettingCell。
   */
  import {
    getSettings,
    getVaultInfo,
    saveSettings,
    testSyncConnection,
    type AppSettingsDto,
    type VaultInfo,
  } from "../lib/api";
  import { applyAppearance } from "../lib/theme";
  import UiIcon from "./UiIcon.svelte";
  import GitHubLogin from "./GitHubLogin.svelte";

  let {
    open,
    onClose,
  }: {
    open: boolean;
    onClose: () => void;
  } = $props();

  let settings = $state<AppSettingsDto | null>(null);
  let vaultInfo = $state<VaultInfo | null>(null);
  let loadError = $state("");

  let webdavPassword = $state("");
  let githubToken = $state("");
  let syncPassword = $state("");

  let saving = $state(false);
  let testing = $state(false);
  let message = $state("");
  let messageIsError = $state(false);
  let showSync = $state(false);

  let loaded = false;

  $effect(() => {
    if (open && !loaded) {
      loaded = true;
      void load();
    }
    if (!open) {
      loaded = false;
    }
  });

  async function load() {
    loadError = "";
    try {
      settings = await getSettings();
      vaultInfo = await getVaultInfo();
      // 已选择同步提供方时默认展开，减少从同步对话框跳转后的点击。
      if (settings.sync.provider !== "none") {
        showSync = true;
      }
    } catch (err) {
      loadError = String(err);
    }
  }

  function setMessage(text: string, isError = false) {
    message = text;
    messageIsError = isError;
    if (!isError) {
      setTimeout(() => (message = ""), 2000);
    }
  }

  async function persist() {
    if (!settings) return;
    await saveSettings(
      settings,
      webdavPassword || null,
      githubToken || null,
      syncPassword || null,
    );
    webdavPassword = "";
    githubToken = "";
    syncPassword = "";
    applyAppearance(settings);
  }

  async function setTheme(mode: "system" | "light" | "dark") {
    if (!settings || saving) return;
    settings.theme = mode;
    saving = true;
    try {
      await persist();
      setMessage("已保存");
    } catch (err) {
      setMessage(String(err), true);
    } finally {
      saving = false;
    }
  }

  async function setFont(font: "system" | "serif" | "mono") {
    if (!settings || saving) return;
    settings.font = font;
    saving = true;
    try {
      await persist();
      setMessage("已保存");
    } catch (err) {
      setMessage(String(err), true);
    } finally {
      saving = false;
    }
  }

  async function saveAndTest() {
    if (!settings || saving || testing) return;
    testing = true;
    setMessage("");
    try {
      await persist();
      setMessage(await testSyncConnection());
    } catch (err) {
      setMessage(String(err), true);
    } finally {
      testing = false;
    }
  }

  function providerLabel(): string {
    switch (settings?.sync.provider) {
      case "webdav":
        return "WebDAV";
      case "github":
        return "GitHub";
      default:
        return "未配置";
    }
  }
</script>

{#if open}
  <div class="panel-scrim" onclick={onClose}></div>
  <aside class="settings-panel" aria-label="设置">
    <header class="panel-head">
      <h2>设置</h2>
      <button type="button" class="close-btn" title="关闭" onclick={onClose}>✕</button>
    </header>

    <div class="panel-body">
      {#if loadError}
        <p class="error" role="alert">{loadError}</p>
      {:else if settings}
        <div class="cell">
          <span class="cell-label">主题</span>
          <div class="seg">
            <button
              type="button"
              class:active={settings.theme === "system"}
              onclick={() => setTheme("system")}>跟随系统</button
            >
            <button
              type="button"
              class:active={settings.theme === "light"}
              onclick={() => setTheme("light")}>浅色</button
            >
            <button
              type="button"
              class:active={settings.theme === "dark"}
              onclick={() => setTheme("dark")}>深色</button
            >
          </div>
        </div>
        <div class="sep"></div>

        <div class="cell">
          <span class="cell-label">字体</span>
          <div class="seg">
            <button
              type="button"
              class:active={settings.font === "system"}
              onclick={() => setFont("system")}>默认</button
            >
            <button
              type="button"
              class:active={settings.font === "serif"}
              onclick={() => setFont("serif")}>衬线</button
            >
            <button
              type="button"
              class:active={settings.font === "mono"}
              onclick={() => setFont("mono")}>等宽</button
            >
          </div>
        </div>
        <div class="sep"></div>

        <button type="button" class="cell link" onclick={() => (showSync = !showSync)}>
          <span class="cell-label">同步</span>
          <span class="cell-value">
            {providerLabel()}
            <UiIcon name="chevronRight" size={14} />
          </span>
        </button>

        {#if showSync}
          <div class="sync-box">
            <div class="radio-row">
              <label class="radio">
                <input type="radio" name="provider" value="none" bind:group={settings.sync.provider} />
                未配置
              </label>
              <label class="radio">
                <input type="radio" name="provider" value="webdav" bind:group={settings.sync.provider} />
                WebDAV
              </label>
              <label class="radio">
                <input type="radio" name="provider" value="github" bind:group={settings.sync.provider} />
                GitHub
              </label>
            </div>

            {#if settings.sync.provider === "webdav"}
              <label class="field">
                <span>网址</span>
                <input bind:value={settings.sync.webdav.baseUrl} placeholder="https://dav.jianguoyun.com/dav" />
              </label>
              <label class="field">
                <span>账号</span>
                <input bind:value={settings.sync.webdav.username} placeholder="网盘账号" />
              </label>
              <label class="field">
                <span>密码</span>
                <input type="password" bind:value={webdavPassword} placeholder="留空保持不变" />
              </label>
            {:else if settings.sync.provider === "github"}
              <label class="field">
                <span>Owner</span>
                <input bind:value={settings.sync.github.owner} placeholder="GitHub 用户名（如 octocat）" />
              </label>
              <label class="field">
                <span>仓库</span>
                <input bind:value={settings.sync.github.repo} placeholder="仓库名（如 LavcodeStorage，不要填 URL）" />
              </label>
              <label class="field">
                <span>Client ID</span>
                <input
                  bind:value={settings.sync.github.clientId}
                  placeholder="OAuth App 的 Client ID"
                />
              </label>
              <GitHubLogin clientId={settings.sync.github.clientId} onPersist={persist} />
              <label class="field">
                <span>Token</span>
                <input type="password" bind:value={githubToken} placeholder="已登录可留空" />
              </label>
              <p class="hint">
                设备码登录：在 GitHub → Settings → Developer settings → OAuth Apps 新建应用（回调地址随便填，如
                http://localhost）并勾选 Enable Device Flow，把 Client ID 填到上方，点“使用 GitHub 登录”。
                仓库需已存在；也可手动填写 PAT。
              </p>
            {/if}

            <label class="field">
              <span>同步密码</span>
              <input
                type="password"
                bind:value={syncPassword}
                placeholder="多设备共用，留空保持不变"
              />
            </label>
            <p class="hint">
              首次上传前设置；多设备填相同密码即可恢复。不设置则用提供方凭据加密（仅本机能恢复）；修改后需重新上传一次。
            </p>

            <div class="sync-actions">
              <button type="button" class="ghost" disabled={saving || testing} onclick={saveAndTest}>
                {testing ? "测试中…" : "保存并测试"}
              </button>
            </div>
          </div>
        {/if}
        <div class="sep"></div>

        <div class="cell static">
          <span class="cell-label">当前密码箱</span>
        </div>
        <div class="vault-info">
          {#if vaultInfo}
            <p class="vault-path">{vaultInfo.path}</p>
            <p class="vault-count">文件夹 {vaultInfo.folderCount} · 条目 {vaultInfo.itemCount}</p>
          {:else}
            <p class="vault-count">当前未解锁任何密码箱。</p>
          {/if}
        </div>
        <div class="sep"></div>

        <a class="cell link" href="https://github.com/hal-wang/Lavcode" target="_blank">
          <span class="cell-label">反馈</span>
          <span class="cell-value"><UiIcon name="chevronRight" size={14} /></span>
        </a>
        <div class="sep"></div>
        <a class="cell link" href="https://lavcode.hal.wang" target="_blank">
          <span class="cell-label">帮助</span>
          <span class="cell-value"><UiIcon name="chevronRight" size={14} /></span>
        </a>
        <div class="sep"></div>
        <a class="cell link" href="https://lavcode.hal.wang" target="_blank">
          <span class="cell-label">隐私政策</span>
          <span class="cell-value"><UiIcon name="chevronRight" size={14} /></span>
        </a>
        <div class="sep"></div>

        {#if message}
          <p class="msg" class:error={messageIsError} role="status">{message}</p>
        {/if}
      {:else}
        <p class="loading">加载中…</p>
      {/if}
    </div>
  </aside>
{/if}

<style>
  .panel-scrim {
    position: fixed;
    inset: 0;
    z-index: 40;
    background: rgba(0, 0, 0, 0.16);
  }

  .settings-panel {
    position: fixed;
    z-index: 41;
    top: 0;
    right: 0;
    bottom: 0;
    width: 380px;
    max-width: 92vw;
    display: flex;
    flex-direction: column;
    background: var(--bg);
    border-left: 1px solid var(--line);
    box-shadow: -8px 0 28px rgba(0, 0, 0, 0.22);
    animation: slide-in 0.16s ease-out;
  }

  @keyframes slide-in {
    from {
      transform: translateX(24px);
    }
    to {
      transform: translateX(0);
    }
  }

  .panel-head {
    flex-shrink: 0;
    height: 56px;
    display: flex;
    align-items: center;
    padding: 0 16px 0 20px;
    border-bottom: 1px solid var(--line-soft);
  }

  .panel-head h2 {
    margin: 0;
    font-size: 20px;
    font-weight: 600;
  }

  .close-btn {
    margin-left: auto;
    width: 32px;
    height: 32px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-dim);
    border-radius: var(--radius-control);
  }

  .close-btn:hover {
    background: var(--hover);
    color: var(--text);
  }

  .panel-body {
    flex: 1;
    overflow-y: auto;
    padding-bottom: 24px;
  }

  .cell {
    min-height: 48px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 0 20px;
    font-size: 14px;
    color: var(--text);
    text-decoration: none;
  }

  .cell.link {
    width: 100%;
    text-align: left;
  }

  .cell.link:hover {
    background: var(--hover);
  }

  .cell-label {
    flex-shrink: 0;
  }

  .cell-value {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 13px;
    color: var(--text-dim);
  }

  .seg {
    display: flex;
    gap: 4px;
  }

  .seg button {
    height: 28px;
    padding: 0 10px;
    font-size: 12px;
    color: var(--text);
    border: 1px solid var(--line);
    border-radius: var(--radius-control);
  }

  .seg button:hover {
    background: var(--hover);
  }

  .seg button.active {
    color: var(--accent);
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  .sep {
    height: 1px;
    margin: 0 10px;
    background: var(--line-soft);
  }

  .sync-box {
    padding: 4px 20px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .radio-row {
    display: flex;
    gap: 16px;
    padding: 4px 0;
  }

  .radio {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    cursor: pointer;
  }

  .radio input {
    accent-color: var(--accent);
  }

  .field {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
  }

  .field span {
    width: 56px;
    flex-shrink: 0;
    color: var(--text-dim);
  }

  .field input {
    flex: 1;
    min-width: 0;
    height: 32px;
    padding: 0 8px;
    font: inherit;
    font-size: 13px;
    color: var(--text);
    background: color-mix(in srgb, var(--text) 5%, transparent);
    border: 1px solid var(--line);
    border-radius: var(--radius-control);
    outline: none;
  }

  .field input:focus {
    border-color: var(--accent);
  }

  .sync-actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 4px;
  }

  .ghost {
    height: 30px;
    padding: 0 14px;
    font-size: 13px;
    color: var(--text);
    border: 1px solid var(--line);
    border-radius: var(--radius-control);
  }

  .ghost:hover:not(:disabled) {
    background: var(--hover);
  }

  .ghost:disabled {
    opacity: 0.55;
  }

  .hint {
    margin: 0;
    font-size: 11.5px;
    line-height: 1.5;
    color: var(--text-faint);
  }

  .vault-info {
    padding: 0 20px 12px;
  }

  .vault-path {
    margin: 0 0 4px;
    font-family: var(--font-mono);
    font-size: 12px;
    word-break: break-all;
    color: var(--text-dim);
  }

  .vault-count {
    margin: 0;
    font-size: 12px;
    color: var(--text-faint);
  }

  .msg {
    margin: 10px 20px 0;
    font-size: 12px;
    color: var(--success);
  }

  .msg.error,
  .error {
    color: var(--danger);
  }

  .error {
    margin: 16px 20px;
    font-size: 13px;
  }

  .loading {
    padding: 24px 20px;
    font-size: 13px;
    color: var(--text-dim);
  }

</style>
