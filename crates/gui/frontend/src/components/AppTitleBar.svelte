<script lang="ts">
  /**
   * 原版 ShellPage 顶栏：48px Logo | 版本号（斜体 15 / Opacity 0.4）|
   * 命令区（搜索/设置/通知/GitHub/云同步）| 200px 系统按钮区。
   * 本应用为 Linux Tauri 原生边框，200px 区留空。
   */
  import Logo from "./Logo.svelte";
  import UiIcon from "./UiIcon.svelte";
  import { CMD_ICONS } from "../lib/icons";

  let {
    openedFile = "",
    searchOpen = false,
    onToggleSearch,
    onOpenSettings,
    onOpenSync,
    onOpenGenerator,
  }: {
    openedFile?: string;
    searchOpen?: boolean;
    onToggleSearch: () => void;
    onOpenSettings: () => void;
    onOpenSync: () => void;
    onOpenGenerator: () => void;
  } = $props();

  function handleCommand(label: string) {
    if (label === "搜索") onToggleSearch();
    else if (label === "设置") onOpenSettings();
    else if (label === "GitHub" || label === "云同步") onOpenSync();
    else if (label === "通知") {
      window.open("https://github.com/hal-wang/Lavcode/issues", "_blank");
    }
  }
</script>

<header class="titlebar acrylic">
  <div class="logo-cell"><Logo size={32} /></div>

  <div class="title-cell">
    <span class="version">Lavcode v 0.1.0</span>
    {#if openedFile}
      <span class="opened-file" title={openedFile}>{openedFile}</span>
    {/if}
  </div>

  <div class="commands">
    {#each CMD_ICONS as cmd (cmd.label)}
      <button
        type="button"
        class="cmd-btn"
        class:active={cmd.label === "搜索" && searchOpen}
        title={cmd.label}
        onclick={() => handleCommand(cmd.label)}
      >
        <svg viewBox="0 0 1024 1024" aria-hidden="true">
          <path d={cmd.d} fill="currentColor" />
        </svg>
      </button>
    {/each}
    <button
      type="button"
      class="cmd-btn"
      title="密码生成器"
      onclick={onOpenGenerator}
    >
      <UiIcon name="sparkles" size={20} />
    </button>
  </div>

  <div class="window-area"></div>
</header>

<style>
  .titlebar {
    position: relative;
    z-index: 2;
    flex-shrink: 0;
    height: 32px;
    display: grid;
    grid-template-columns: 48px minmax(0, 1fr) auto 200px;
    align-items: center;
    border-bottom: 1px solid var(--line-soft);
  }

  .logo-cell {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 100%;
  }

  .title-cell {
    display: flex;
    align-items: center;
    min-width: 0;
    height: 100%;
    padding-left: 10px;
  }

  .version {
    font-size: 15px;
    font-style: italic;
    opacity: 0.4;
    white-space: nowrap;
  }

  .opened-file {
    margin-left: auto;
    margin-right: 10px;
    min-width: 0;
    font-size: 15px;
    font-style: italic;
    opacity: 0.4;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .commands {
    display: flex;
    align-items: center;
    height: 100%;
  }

  .cmd-btn {
    width: 32px;
    height: 32px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text);
    opacity: 0.82;
  }

  .cmd-btn + .cmd-btn {
    margin-left: 12px;
  }

  .cmd-btn svg {
    width: 20px;
    height: 20px;
    display: block;
  }

  .cmd-btn:hover {
    background: var(--hover);
    opacity: 1;
  }

  .cmd-btn.active {
    background: var(--accent-soft);
    color: var(--accent);
    opacity: 1;
  }

  .window-area {
    height: 100%;
  }
</style>
