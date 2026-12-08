<script lang="ts">
  /** 原版 PasswordGenerator（TeachingTip 内容）：
   *  长度滑块 4–32、四类字符勾选、生成按钮、“该操作将覆盖现有密码”。*/
  import { generatePassword } from "../lib/api";

  let {
    onGenerate,
    onClose,
  }: {
    onGenerate: (password: string) => void;
    onClose: () => void;
  } = $props();

  let length = $state(16);
  let useLowercase = $state(true);
  let useUppercase = $state(true);
  let useNumbers = $state(true);
  let useSymbols = $state(true);
  let busy = $state(false);
  let error = $state("");

  async function generate() {
    if (busy) return;
    if (!useLowercase && !useUppercase && !useNumbers && !useSymbols) {
      error = "至少选择一种字符";
      return;
    }
    busy = true;
    error = "";
    try {
      const pwd = await generatePassword({
        length,
        useUppercase,
        useLowercase,
        useNumbers,
        useSymbols,
      });
      onGenerate(pwd);
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="tip" role="dialog" aria-label="生成密码">
  <div class="tip-head">
    <span class="tip-title">生成密码</span>
    <button type="button" class="close-btn" title="关闭" onclick={onClose}>✕</button>
  </div>

  <div class="row">
    <span class="row-label">长度</span>
    <input
      type="range"
      class="slider"
      min="4"
      max="32"
      step="1"
      bind:value={length}
      aria-label="密码长度"
    />
  </div>

  <div class="checks">
    <label class="check"><input type="checkbox" bind:checked={useLowercase} />小写字母</label>
    <label class="check"><input type="checkbox" bind:checked={useUppercase} />大写字母</label>
    <label class="check"><input type="checkbox" bind:checked={useNumbers} />数字</label>
    <label class="check"><input type="checkbox" bind:checked={useSymbols} />特殊字符</label>
  </div>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <button type="button" class="accent-btn" disabled={busy} onclick={generate}>
    {busy ? "生成中…" : "生成"}
  </button>
  <p class="hint">该操作将覆盖现有密码</p>
</div>

<style>
  .tip {
    position: absolute;
    z-index: 30;
    top: calc(100% + 6px);
    right: 0;
    width: 300px;
    padding: 14px 16px 12px;
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--line);
    border-radius: 8px;
    box-shadow: var(--shadow-flyout);
  }

  .tip-head {
    display: flex;
    align-items: center;
    margin-bottom: 6px;
  }

  .tip-title {
    font-size: 14px;
    font-weight: 600;
  }

  .close-btn {
    margin-left: auto;
    width: 24px;
    height: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    color: var(--text-dim);
    border-radius: var(--radius-control);
  }

  .close-btn:hover {
    background: var(--hover);
  }

  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 6px;
  }

  .row-label {
    font-size: 14px;
    flex-shrink: 0;
  }

  .slider {
    flex: 1;
    min-width: 0;
    accent-color: var(--accent);
  }

  .checks {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px 10px;
    margin-top: 10px;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    cursor: pointer;
  }

  .check input {
    accent-color: var(--accent);
  }

  .accent-btn {
    width: 100%;
    min-height: 32px;
    margin-top: 10px;
    font-size: 14px;
    color: var(--on-accent);
    background: var(--accent);
    border-radius: var(--radius-control);
    border: 1px solid transparent;
  }

  .accent-btn:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .accent-btn:disabled {
    opacity: 0.6;
  }

  .hint {
    margin: 4px 0 0;
    font-size: 13px;
    opacity: 0.7;
  }

  .error {
    margin: 6px 0 0;
    font-size: 12px;
    color: var(--danger);
  }
</style>
