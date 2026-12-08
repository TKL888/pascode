<script lang="ts">
  /**
   * 应用壳：BackSvg 背景 + 页面切换。
   * 页面：unlock（AuthPage 风格）→ main（ShellPage：标题栏/文件夹标签/列表/详情）。
   */
  import UnlockPage from "./pages/UnlockPage.svelte";
  import MainPage from "./pages/MainPage.svelte";
  import BackSvg from "./components/BackSvg.svelte";
  import { autoUnlock, getSettings, type VaultSummary } from "./lib/api";
  import { applyAppearance } from "./lib/theme";

  type View = "unlock" | "main";

  let view = $state<View>("unlock");
  let vaultPath = $state("");
  /** 启动自动解锁（keyring 模式）进行中；失败回退手动解锁页。 */
  let booting = $state(true);
  let bootError = $state("");

  $effect(() => {
    void (async () => {
      try {
        applyAppearance(await getSettings());
      } catch {
        // 保留默认外观（跟随系统）。
      }
    })();
    void (async () => {
      try {
        handleUnlocked(await autoUnlock());
      } catch (err) {
        bootError = String(err);
      } finally {
        booting = false;
      }
    })();
  });

  function handleUnlocked(next: VaultSummary) {
    vaultPath = next.path;
    view = "main";
  }

</script>

<main class="app-root">
  <BackSvg />
  {#if booting}
    <div class="boot">
      <p class="boot-hint">正在打开…</p>
    </div>
  {:else if view === "unlock"}
    <UnlockPage notice={bootError} onUnlocked={handleUnlocked} />
  {:else}
    <MainPage vaultPath={vaultPath} />
  {/if}
</main>

<style>
  .app-root {
    position: relative;
    height: 100vh;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--bg);
  }

  .boot {
    position: relative;
    z-index: 1;
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .boot-hint {
    margin: 0;
    font-size: 13px;
    color: var(--text-dim);
  }
</style>
