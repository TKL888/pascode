<script lang="ts">
  /**
   * 独立密码生成器（从顶栏图标打开）：
   * 打开即生成，长度/字符集变化自动刷新；可复制生成结果。
   * 不直接修改任何条目——复制后到条目编辑页粘贴。
   */
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { generatePasswordAssessed, type StrengthInfo } from "../lib/api";
  import UiIcon from "./UiIcon.svelte";

  let { open, onClose }: { open: boolean; onClose: () => void } = $props();

  const MIN_LENGTH = 4;
  const MAX_LENGTH = 32;

  let length = $state(16);
  let useLowercase = $state(true);
  let useUppercase = $state(true);
  let useNumbers = $state(true);
  let useSymbols = $state(true);

  let password = $state("");
  let strength = $state<StrengthInfo | null>(null);
  let error = $state("");
  let copied = $state(false);

  let debounceTimer: ReturnType<typeof setTimeout> | undefined;
  let copiedTimer: ReturnType<typeof setTimeout> | undefined;
  let requestSeq = 0;

  async function regenerate() {
    if (!open) return;
    if (!useLowercase && !useUppercase && !useNumbers && !useSymbols) {
      error = "至少选择一种字符";
      return;
    }
    const token = ++requestSeq;
    try {
      const result = await generatePasswordAssessed({
        length,
        useUppercase,
        useLowercase,
        useNumbers,
        useSymbols,
      });
      if (token !== requestSeq) return;
      password = result.password;
      strength = result.strength;
      error = "";
    } catch (err) {
      if (token !== requestSeq) return;
      error = String(err);
    }
  }

  $effect(() => {
    // 打开 + 任一参数变化 → 80ms 防抖后重新生成。
    if (!open) return;
    const cfg = { length, useUppercase, useLowercase, useNumbers, useSymbols };
    void cfg;
    clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => void regenerate(), 80);
    return () => clearTimeout(debounceTimer);
  });

  async function copy() {
    if (!password) return;
    try {
      await writeText(password);
      copied = true;
      clearTimeout(copiedTimer);
      copiedTimer = setTimeout(() => (copied = false), 1500);
    } catch (err) {
      error = String(err);
    }
  }

  function close() {
    clearTimeout(debounceTimer);
    clearTimeout(copiedTimer);
    onClose();
  }

  function step(delta: number) {
    length = Math.min(MAX_LENGTH, Math.max(MIN_LENGTH, length + delta));
  }

  function strengthClass(score: number): string {
    if (score <= 1) return "weak";
    if (score === 2) return "moderate";
    return "strong";
  }
</script>

{#if open}
  <div class="scrim" onclick={close}></div>
  <div class="dialog" role="dialog" aria-modal="true" aria-label="密码生成器">
    <div class="head">
      <h2>密码生成器</h2>
      <button type="button" class="close" title="关闭" onclick={close}>✕</button>
    </div>

    <div class="display">
      <code class="password">{password || "生成中…"}</code>
      {#if strength}
        <span class="strength {strengthClass(strength.score)}">{strength.label}</span>
      {/if}
      <button type="button" class="copy" title="复制密码" disabled={!password} onclick={copy}>
        <UiIcon name="copy" size={16} />
        <span>{copied ? "已复制" : "复制"}</span>
      </button>
    </div>

    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}

    <div class="length-row">
      <span class="label">长度</span>
      <button
        type="button"
        class="step"
        disabled={length <= MIN_LENGTH}
        onclick={() => step(-1)}>−</button
      >
      <input
        type="range"
        class="slider"
        min={MIN_LENGTH}
        max={MAX_LENGTH}
        step="1"
        bind:value={length}
        aria-label="密码长度"
      />
      <button
        type="button"
        class="step"
        disabled={length >= MAX_LENGTH}
        onclick={() => step(1)}>＋</button
      >
      <span class="length-value">{length}</span>
    </div>

    <div class="checks">
      <label class="check"><input type="checkbox" bind:checked={useLowercase} />小写字母</label>
      <label class="check"><input type="checkbox" bind:checked={useUppercase} />大写字母</label>
      <label class="check"><input type="checkbox" bind:checked={useNumbers} />数字</label>
      <label class="check"><input type="checkbox" bind:checked={useSymbols} />特殊字符</label>
    </div>

    <div class="actions">
      <button type="button" class="ghost" onclick={() => void regenerate()}>换一个</button>
      <button type="button" class="accent" disabled={!password} onclick={copy}>复制密码</button>
    </div>

    <p class="hint">生成的密码不会自动写入条目；复制后可在条目编辑页粘贴。</p>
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
    width: 460px;
    max-width: 92vw;
    display: flex;
    flex-direction: column;
    gap: 12px;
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

  .display {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 56px;
    padding: 10px 12px;
    background: var(--card);
    border: 1px solid var(--line-soft);
    border-radius: var(--radius-card);
  }

  .password {
    flex: 1;
    min-width: 0;
    font-family: var(--font-mono);
    font-size: 16px;
    line-height: 1.4;
    word-break: break-all;
    user-select: text;
  }

  .strength {
    flex-shrink: 0;
    padding: 2px 10px;
    font-size: 11px;
    font-weight: 600;
    border-radius: var(--radius-pill);
    color: #10141a;
  }

  .strength.strong {
    background: #3fb950;
  }

  .strength.moderate {
    background: #d29922;
  }

  .strength.weak {
    background: #f85149;
  }

  .copy {
    flex-shrink: 0;
    height: 30px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 10px;
    font-size: 12px;
    color: var(--text);
    border: 1px solid var(--line);
    border-radius: var(--radius-control);
  }

  .copy:hover:not(:disabled) {
    background: var(--hover);
  }

  .copy:disabled {
    opacity: 0.5;
  }

  .error {
    margin: 0;
    font-size: 12px;
    color: var(--danger);
  }

  .length-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .label {
    flex-shrink: 0;
    font-size: 14px;
  }

  .slider {
    flex: 1;
    min-width: 0;
    accent-color: var(--accent);
  }

  .step {
    width: 28px;
    height: 28px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 14px;
    color: var(--text);
    border: 1px solid var(--line);
    border-radius: 50%;
  }

  .step:hover:not(:disabled) {
    background: var(--hover);
  }

  .step:disabled {
    opacity: 0.4;
  }

  .length-value {
    width: 28px;
    flex-shrink: 0;
    text-align: right;
    font-size: 14px;
    font-family: var(--font-mono);
  }

  .checks {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px 16px;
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

  .actions {
    display: flex;
    gap: 8px;
    margin-top: 2px;
  }

  .actions button {
    flex: 1;
    height: 34px;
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

  .accent:disabled {
    opacity: 0.55;
  }

  .ghost {
    color: var(--text);
    border: 1px solid var(--line);
  }

  .ghost:hover {
    background: var(--hover);
  }

  .hint {
    margin: 0;
    font-size: 11.5px;
    line-height: 1.5;
    color: var(--text-faint);
  }
</style>
