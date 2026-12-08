<script lang="ts">
  /**
   * 原版 PasswordDetail（右栏详情）：顶部 CommandBar（删除/编辑 或 取消/保存）、
   * 80×80 圆形图标、三张次级亚克力卡片（标题+密码 / 键值对 / 备注）。
   * 只读态与编辑态切换；密码明文仅在显隐/复制/编辑时经 reveal 拉取。
   */
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import {
    deleteItem,
    getItem,
    revealItemPassword,
    saveItem,
    type ItemDetail,
  } from "../lib/api";
  import IconCtl from "./IconCtl.svelte";
  import UiIcon from "./UiIcon.svelte";
  import GeneratorTip from "./GeneratorTip.svelte";

  let {
    itemId,
    onDeleted,
    onChanged,
    onAdd,
  }: {
    itemId: string | null;
    onDeleted: () => void;
    onChanged: () => void;
    onAdd: () => void;
  } = $props();

  let detail = $state<ItemDetail | null>(null);
  let loading = $state(false);
  let loadError = $state("");

  let editing = $state(false);
  let saving = $state(false);
  let deleting = $state(false);
  let armedDelete = $state(false);
  let message = $state("");
  let messageIsError = $state(false);

  let title = $state("");
  let remark = $state("");
  let pairs = $state<{ id: string; key: string; value: string }[]>([]);

  let passwordDraft = $state("");
  let passwordFetched = $state(false);
  let passwordDirty = $state(false);
  let passwordVisible = $state(false);
  let showGenerator = $state(false);

  let toastTimer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    const id = itemId;
    if (!id) {
      detail = null;
      editing = false;
      return;
    }
    void load(id);
  });

  function newId(): string {
    return typeof crypto !== "undefined" && "randomUUID" in crypto
      ? crypto.randomUUID()
      : `${Date.now()}-${Math.random().toString(36).slice(2)}`;
  }

  function flash(text: string, isError = false) {
    message = text;
    messageIsError = isError;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (message = ""), 2200);
  }

  async function load(id: string) {
    loading = true;
    loadError = "";
    try {
      const d = await getItem(id);
      detail = d;
      title = d.title;
      remark = d.remark;
      pairs = d.keyValuePairs.map((k) => ({ id: k.id, key: k.key, value: k.value }));
      editing = false;
      armedDelete = false;
      deleting = false;
      passwordDraft = "";
      passwordFetched = false;
      passwordDirty = false;
      passwordVisible = false;
      showGenerator = false;
    } catch (err) {
      loadError = String(err);
      detail = null;
    } finally {
      loading = false;
    }
  }

  async function startEdit() {
    if (!itemId || !detail) return;
    if (!passwordFetched) {
      try {
        passwordDraft = await revealItemPassword(itemId);
        passwordFetched = true;
      } catch {
        passwordFetched = false;
      }
    }
    editing = true;
    passwordVisible = false;
  }

  async function cancelEdit() {
    if (!itemId) return;
    await load(itemId);
  }

  async function save() {
    if (!itemId || !detail || saving) return;
    saving = true;
    try {
      const cleanPairs = pairs
        .filter((p) => p.key.trim() !== "")
        .map((p) => ({ id: p.id, key: p.key.trim(), value: p.value }));
      const password =
        passwordFetched && passwordDirty ? passwordDraft : null;
      await saveItem(itemId, title.trim(), remark, cleanPairs, password);
      await load(itemId);
      flash("已保存");
      onChanged();
    } catch (err) {
      flash(String(err), true);
    } finally {
      saving = false;
    }
  }

  async function handleDelete() {
    if (!itemId || deleting) return;
    if (!armedDelete) {
      armedDelete = true;
      return;
    }
    deleting = true;
    try {
      await deleteItem(itemId);
      onDeleted();
    } catch (err) {
      flash(String(err), true);
      deleting = false;
      armedDelete = false;
    }
  }

  async function togglePasswordVisible() {
    if (editing) {
      passwordVisible = !passwordVisible;
      return;
    }
    if (passwordVisible) {
      passwordVisible = false;
      return;
    }
    if (!passwordFetched && itemId) {
      try {
        passwordDraft = await revealItemPassword(itemId);
        passwordFetched = true;
      } catch (err) {
        flash(String(err), true);
        return;
      }
    }
    passwordVisible = true;
  }

  async function copyPassword() {
    if (!itemId) return;
    try {
      let value = passwordDraft;
      if (!passwordFetched) {
        value = await revealItemPassword(itemId);
        passwordDraft = value;
        passwordFetched = true;
      }
      if (value === "") {
        flash("该条目未设置密码", true);
        return;
      }
      await writeText(value);
      flash("已复制密码");
    } catch (err) {
      flash(String(err), true);
    }
  }

  async function copyText(value: string) {
    if (value === "") {
      flash("没有可复制的内容", true);
      return;
    }
    try {
      await writeText(value);
      flash("已复制");
    } catch (err) {
      flash(String(err), true);
    }
  }

  function addPair() {
    pairs.push({ id: newId(), key: "", value: "" });
  }

  function removePair(index: number) {
    pairs.splice(index, 1);
  }

  function handleGenerated(pwd: string) {
    passwordDraft = pwd;
    passwordFetched = true;
    passwordDirty = true;
    passwordVisible = true;
    showGenerator = false;
    flash("已生成新密码，保存后生效");
  }
</script>

<div class="detail">
  {#if !itemId}
    <div class="empty">
      <button type="button" class="accent-add" onclick={onAdd}>
        <UiIcon name="add" size={18} />
        <span>添加</span>
      </button>
    </div>
  {:else if loading && !detail}
    <p class="state">加载中…</p>
  {:else if loadError}
    <p class="state error" role="alert">{loadError}</p>
  {:else if detail}
    <div class="cmdbar acrylic">
      {#if !editing}
        <button
          type="button"
          class="cmd"
          class:armed={armedDelete}
          disabled={deleting}
          onclick={handleDelete}
        >
          <UiIcon name="delete" size={16} />
          <span>{deleting ? "删除中…" : armedDelete ? "确认删除" : "删除"}</span>
        </button>
        <button type="button" class="cmd" onclick={startEdit}>
          <UiIcon name="edit" size={16} />
          <span>编辑</span>
        </button>
      {:else}
        <button type="button" class="cmd" disabled={saving} onclick={cancelEdit}>
          <UiIcon name="cancel" size={16} />
          <span>取消</span>
        </button>
        <button type="button" class="cmd" disabled={saving} onclick={save}>
          <UiIcon name="save" size={16} />
          <span>{saving ? "保存中…" : "保存"}</span>
        </button>
      {/if}
    </div>

    <div class="icon-float">
      <div class="icon-circle">
        <IconCtl icon={detail.icon} size={56} />
      </div>
    </div>

    <div class="scroll">
      <div class="stack">
        <!-- 标题 + 密码 -->
        <div class="card" class:raised={showGenerator}>
          <div class="row">
            <span class="prefix">标题</span>
            <input
              class="inp"
              bind:value={title}
              readonly={!editing}
              placeholder="请输入标题"
              maxlength={100}
            />
          </div>
          <div class="sep"></div>
          <div class="row pwd-row">
            <span class="prefix">密码</span>
            <div class="pwd-value">
              {#if editing}
                <input
                  class="inp mono"
                  type={passwordVisible ? "text" : "password"}
                  bind:value={passwordDraft}
                  oninput={() => (passwordDirty = true)}
                  placeholder="请输入密码"
                />
              {:else if passwordVisible && passwordFetched}
                <span class="text mono">{passwordDraft}</span>
              {:else if detail.hasPassword}
                <span class="text mono mask">••••••••</span>
              {:else}
                <span class="text placeholder">无密码</span>
              {/if}
            </div>
            <button
              type="button"
              class="tail"
              title={passwordVisible ? "隐藏密码" : "显示密码"}
              onclick={togglePasswordVisible}
            >
              <UiIcon name={passwordVisible ? "eyeOff" : "eye"} size={18} />
            </button>
            {#if editing}
              <div class="gen-anchor">
                <button
                  type="button"
                  class="tail"
                  title="生成密码"
                  onclick={() => (showGenerator = !showGenerator)}
                >
                  <UiIcon name="sparkles" size={18} />
                </button>
                {#if showGenerator}
                  <GeneratorTip
                    onGenerate={handleGenerated}
                    onClose={() => (showGenerator = false)}
                  />
                {/if}
              </div>
            {:else}
              <button
                type="button"
                class="tail"
                title="复制密码"
                onclick={copyPassword}
              >
                <UiIcon name="copy" size={18} />
              </button>
            {/if}
          </div>
        </div>

        <!-- 键值对 -->
        <div class="card">
          {#each pairs as pair, index (pair.id)}
            <div class="row kv-row">
              <input
                class="key"
                bind:value={pair.key}
                readonly={!editing}
                placeholder="未选择"
                maxlength={100}
              />
              <input
                class="inp kv-value"
                bind:value={pair.value}
                readonly={!editing}
                placeholder="无内容"
                maxlength={40000}
              />
              {#if editing}
                <button
                  type="button"
                  class="tail danger"
                  title="删除该记录"
                  onclick={() => removePair(index)}
                >
                  <UiIcon name="delete" size={16} />
                </button>
              {:else}
                <button
                  type="button"
                  class="tail"
                  title="复制"
                  onclick={() => copyText(pair.value)}
                >
                  <UiIcon name="copy" size={18} />
                </button>
              {/if}
            </div>
            <div class="sep"></div>
          {/each}
          <div class="kv-foot">
            {#if editing}
              <button type="button" class="add-row" onclick={addPair}>
                <UiIcon name="add" size={16} />
                <span>添加</span>
              </button>
            {:else}
              <span class="open-hint">打开编辑以添加</span>
            {/if}
          </div>
        </div>

        <!-- 备注 -->
        <div class="card remark-card">
          <textarea
            class="remark"
            bind:value={remark}
            readonly={!editing}
            placeholder="备注"
            maxlength={100000}
          ></textarea>
          {#if !editing}
            <button
              type="button"
              class="tail copy-float"
              title="复制备注"
              onclick={() => copyText(remark)}
            >
              <UiIcon name="copy" size={18} />
            </button>
          {/if}
        </div>
      </div>
    </div>

    {#if message}
      <p class="toast" class:error={messageIsError} role="status">{message}</p>
    {/if}
  {/if}
</div>

<style>
  .detail {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .cmdbar {
    position: relative;
    z-index: 2;
    flex-shrink: 0;
    height: 48px;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 2px;
    padding: 0 8px;
  }

  .cmd {
    height: 32px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    border-radius: var(--radius-control);
    color: var(--text);
  }

  .cmd:hover:not(:disabled) {
    background: var(--hover);
  }

  .cmd:disabled {
    opacity: 0.55;
  }

  .cmd.armed {
    color: var(--danger);
    background: color-mix(in srgb, var(--danger) 12%, transparent);
  }

  .icon-float {
    position: absolute;
    top: 8px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 3;
  }

  .icon-circle {
    width: 80px;
    height: 80px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text);
    background: var(--card);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
  }

  .scroll {
    flex: 1;
    overflow-y: auto;
    padding: 68px 20px 20px;
  }

  .stack {
    display: flex;
    flex-direction: column;
  }

  .card {
    position: relative;
    margin: 10px 0;
    background: var(--card);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    border-radius: var(--radius-card);
  }

  .card.raised {
    z-index: 5;
  }

  .row {
    display: flex;
    align-items: center;
    min-height: 48px;
  }

  .prefix {
    flex-shrink: 0;
    width: 80px;
    padding-left: 20px;
    font-size: 14px;
  }

  .inp {
    flex: 1;
    min-width: 0;
    height: 36px;
    padding: 0 10px;
    font: inherit;
    font-size: 14px;
    color: var(--text);
    background: transparent;
    border: none;
    border-bottom: 1px solid transparent;
    outline: none;
  }

  .inp:not([readonly]):focus {
    border-bottom-color: var(--accent);
  }

  .inp[readonly] {
    cursor: default;
  }

  .mono {
    font-family: var(--font-mono);
    letter-spacing: 0.5px;
  }

  .pwd-value {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
  }

  .text {
    font-size: 14px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .mask {
    opacity: 0.75;
  }

  .placeholder {
    opacity: 0.45;
  }

  .tail {
    width: 40px;
    height: 40px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text);
    opacity: 0.85;
    border-radius: var(--radius-control);
  }

  .tail:hover {
    background: var(--hover);
    opacity: 1;
  }

  .tail.danger {
    color: var(--danger);
  }

  .gen-anchor {
    position: relative;
    flex-shrink: 0;
  }

  .sep {
    height: 1px;
    margin: 0 20px;
    opacity: 0.35;
    background: linear-gradient(
      90deg,
      transparent,
      currentColor 5%,
      currentColor 95%,
      transparent
    );
  }

  .kv-row {
    min-height: 44px;
  }

  .key {
    width: 100px;
    flex-shrink: 0;
    height: 36px;
    padding: 0 10px 0 20px;
    font: inherit;
    font-size: 14px;
    text-align: right;
    color: var(--text);
    background: transparent;
    border: none;
    outline: none;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .key:not([readonly]):focus {
    border-bottom: 1px solid var(--accent);
  }

  .kv-value {
    flex: 1;
    margin: 0;
  }

  .kv-foot {
    height: 38px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .open-hint {
    font-size: 14px;
    opacity: 0.6;
  }

  .add-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 14px;
    font-size: 14px;
    color: var(--text);
    border-radius: var(--radius-control);
  }

  .add-row:hover {
    background: var(--hover);
  }

  .remark-card {
    position: relative;
  }

  .remark {
    width: 100%;
    min-height: 100px;
    padding: 12px 14px 38px;
    font: inherit;
    font-size: 14px;
    line-height: 1.5;
    color: var(--text);
    background: transparent;
    border: none;
    outline: none;
    resize: none;
  }

  .copy-float {
    position: absolute;
    right: 6px;
    bottom: 6px;
  }

  .empty {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .accent-add {
    width: 200px;
    height: 36px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    font-size: 14px;
    color: var(--on-accent);
    background: var(--accent);
    border-radius: var(--radius-control);
  }

  .accent-add:hover {
    background: var(--accent-hover);
  }

  .state {
    margin: 0;
    padding: 40px 20px;
    text-align: center;
    font-size: 13px;
    color: var(--text-dim);
  }

  .state.error {
    color: var(--danger);
  }

  .toast {
    position: absolute;
    bottom: 16px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 20;
    margin: 0;
    padding: 6px 14px;
    font-size: 12px;
    color: var(--text);
    background: var(--card-solid);
    border: 1px solid var(--line-soft);
    border-radius: var(--radius-pill);
    box-shadow: var(--shadow-card);
    white-space: nowrap;
  }

  .toast.error {
    color: var(--danger);
  }
</style>
