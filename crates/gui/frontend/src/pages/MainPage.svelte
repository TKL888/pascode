<script lang="ts">
  /**
   * 主壳（对标原版 ShellPage）：
   * 顶栏（Logo/版本/命令）→ 文件夹 TabView（或搜索条）→
   * 左侧 PasswordList（条目 60px、46px 图标、底部命令栏）|
   * 8px GridSplitter | 右侧 PasswordDetail。
   * 设置以右侧 SplitView 面板、新建以 ContentDialog 形式呈现。
   */
  import AppTitleBar from "../components/AppTitleBar.svelte";
  import PasswordDetail from "../components/PasswordDetail.svelte";
  import SettingsPanel from "../components/SettingsPanel.svelte";
  import SyncDialog from "../components/SyncDialog.svelte";
  import GeneratorDialog from "../components/GeneratorDialog.svelte";
  import IconCtl from "../components/IconCtl.svelte";
  import UiIcon from "../components/UiIcon.svelte";
  import {
    createFolder,
    createItem,
    deleteFolder,
    deleteItem,
    listFolders,
    listItems,
    type FolderDto,
    type ItemSummary,
  } from "../lib/api";

  let { vaultPath = "" }: { vaultPath?: string } = $props();

  let folders = $state<FolderDto[]>([]);
  let selectedFolderId = $state<string | null>(null);
  let items = $state<ItemSummary[]>([]);
  let selectedItemId = $state<string | null>(null);
  let itemsLoading = $state(false);
  let errorMessage = $state("");

  let searchOpen = $state(false);
  let searchQuery = $state("");

  let settingsOpen = $state(false);
  let syncOpen = $state(false);
  let generatorOpen = $state(false);

  // 多选模式
  let multiSelect = $state(false);
  let checkedIds = $state<string[]>([]);

  // 右键菜单
  let ctxMenu = $state<{
    x: number;
    y: number;
    kind: "folder" | "item";
    id: string;
  } | null>(null);

  // 分隔条拖拽
  let listWidth = $state<number | null>(null);
  let workspaceEl: HTMLDivElement | undefined = $state();

  function startResize(e: MouseEvent) {
    e.preventDefault();
    const el = workspaceEl;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const pane = el.querySelector(".list-pane") as HTMLElement | null;
    const startWidth = pane ? pane.getBoundingClientRect().width : 300;
    const startX = e.clientX;
    const max = Math.max(300, rect.width - 340);

    const onMove = (ev: MouseEvent) => {
      const next = startWidth + (ev.clientX - startX);
      listWidth = Math.max(300, Math.min(max, next));
    };
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      document.body.style.cursor = "";
    };
    document.body.style.cursor = "col-resize";
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  }

  // 新建对话框
  let dialog = $state<null | "folder" | "item">(null);
  let dialogBusy = $state(false);
  let dialogError = $state("");
  let newFolderName = $state("");
  let newItemTitle = $state("");
  let newItemAccount = $state("");
  let newItemPassword = $state("");

  let booted = false;

  let filteredItems = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!searchOpen || q === "") return items;
    return items.filter((i) =>
      `${i.title} ${i.remark} ${i.username}`.toLowerCase().includes(q),
    );
  });

  $effect(() => {
    if (booted) return;
    booted = true;
    void loadFolders();
  });

  async function loadFolders() {
    errorMessage = "";
    try {
      folders = await listFolders();
      if (folders.length === 0) {
        selectedFolderId = null;
        items = [];
        selectedItemId = null;
        return;
      }
      const stillThere =
        selectedFolderId !== null && folders.some((f) => f.id === selectedFolderId);
      if (!stillThere) {
        await selectFolder(folders[0].id);
      } else {
        await loadItems(selectedFolderId!, false);
      }
    } catch (err) {
      errorMessage = String(err);
    }
  }

  async function refresh() {
    await loadFolders();
  }

  async function selectFolder(folderId: string) {
    selectedFolderId = folderId;
    selectedItemId = null;
    checkedIds = [];
    await loadItems(folderId, true);
  }

  async function loadItems(folderId: string, autoSelect: boolean) {
    itemsLoading = true;
    errorMessage = "";
    try {
      const list = await listItems(folderId);
      if (selectedFolderId !== folderId) return;
      items = list;
      if (autoSelect) {
        selectedItemId = list.length > 0 ? list[0].id : null;
      } else if (
        selectedItemId !== null &&
        !list.some((i) => i.id === selectedItemId)
      ) {
        selectedItemId = list.length > 0 ? list[0].id : null;
      }
    } catch (err) {
      errorMessage = String(err);
      items = [];
      selectedItemId = null;
    } finally {
      itemsLoading = false;
    }
  }

  function handleItemClick(item: ItemSummary) {
    if (multiSelect) {
      toggleChecked(item.id);
      return;
    }
    selectedItemId = item.id;
  }

  function toggleMultiSelect() {
    multiSelect = !multiSelect;
    checkedIds = [];
  }

  function toggleChecked(id: string) {
    checkedIds = checkedIds.includes(id)
      ? checkedIds.filter((x) => x !== id)
      : [...checkedIds, id];
  }

  function selectAll() {
    checkedIds =
      checkedIds.length === items.length ? [] : items.map((i) => i.id);
  }

  async function deleteChecked() {
    if (checkedIds.length === 0 || selectedFolderId === null) return;
    try {
      for (const id of [...checkedIds]) {
        await deleteItem(id);
      }
      checkedIds = [];
      await loadItems(selectedFolderId, true);
    } catch (err) {
      errorMessage = String(err);
    }
  }

  function subtitle(item: ItemSummary): string {
    return item.remark;
  }

  // ---------- 右键菜单 ----------

  function openContextMenu(
    event: MouseEvent,
    kind: "folder" | "item",
    id: string,
  ) {
    event.preventDefault();
    ctxMenu = { x: event.clientX, y: event.clientY, kind, id };
  }

  async function contextAction(action: "add" | "delete") {
    const menu = ctxMenu;
    ctxMenu = null;
    if (!menu) return;
    if (menu.kind === "folder") {
      if (action === "add") {
        await selectFolder(menu.id);
        openNewItem();
      } else {
        const target = folders.find((f) => f.id === menu.id);
        if (!window.confirm(`删除文件夹“${target?.name ?? ""}”及其中全部条目？`)) {
          return;
        }
        try {
          await deleteFolder(menu.id);
          if (selectedFolderId === menu.id) selectedFolderId = null;
          await loadFolders();
        } catch (err) {
          errorMessage = String(err);
        }
      }
    } else {
      if (action === "add") {
        openNewItem();
      } else {
        try {
          await deleteItem(menu.id);
          if (selectedFolderId) await loadItems(selectedFolderId, true);
        } catch (err) {
          errorMessage = String(err);
        }
      }
    }
  }

  // ---------- 新建 ----------

  function openNewFolder() {
    newFolderName = "";
    dialogError = "";
    dialog = "folder";
  }

  function openNewItem() {
    if (selectedFolderId === null) return;
    newItemTitle = "";
    newItemAccount = "";
    newItemPassword = "";
    dialogError = "";
    dialog = "item";
  }

  function closeDialog() {
    if (dialogBusy) return;
    dialog = null;
  }

  async function submitFolder() {
    const name = newFolderName.trim();
    if (dialogBusy || name === "") return;
    dialogBusy = true;
    dialogError = "";
    try {
      await createFolder(name);
      await loadFolders();
      const last = folders[folders.length - 1];
      if (last) await selectFolder(last.id);
      dialog = null;
    } catch (err) {
      dialogError = String(err);
    } finally {
      dialogBusy = false;
    }
  }

  async function submitItem() {
    const folderId = selectedFolderId;
    const title = newItemTitle.trim();
    if (dialogBusy || folderId === null || title === "") return;
    dialogBusy = true;
    dialogError = "";
    try {
      await createItem(
        folderId,
        title,
        newItemPassword,
        newItemAccount.trim(),
      );
      await loadItems(folderId, false);
      const last = items[items.length - 1];
      selectedItemId = last ? last.id : null;
      dialog = null;
    } catch (err) {
      dialogError = String(err);
    } finally {
      dialogBusy = false;
    }
  }

  function handleDeleted() {
    if (selectedFolderId) void loadItems(selectedFolderId, true);
  }

  function handleChanged() {
    if (selectedFolderId) void loadItems(selectedFolderId, false);
  }
</script>

<main class="main-page">
  <AppTitleBar
    openedFile={vaultPath}
    {searchOpen}
    onToggleSearch={() => {
      searchOpen = !searchOpen;
      if (!searchOpen) searchQuery = "";
    }}
    onOpenSettings={() => (settingsOpen = true)}
    onOpenSync={() => (syncOpen = true)}
    onOpenGenerator={() => (generatorOpen = true)}
  />

  {#if searchOpen}
    <div class="search-bar acrylic">
      <UiIcon name="search" size={18} />
      <input
        class="search-input"
        bind:value={searchQuery}
        placeholder="搜索密码"
        autofocus
      />
      <button
        type="button"
        class="search-close"
        title="关闭搜索"
        onclick={() => {
          searchOpen = false;
          searchQuery = "";
        }}
      >
        ✕
      </button>
    </div>
  {:else}
    <div class="folder-bar acrylic">
      <div class="tabs">
        {#each folders as folder (folder.id)}
          <button
            type="button"
            class="tab"
            class:active={folder.id === selectedFolderId}
            title={folder.name}
            onclick={() => selectFolder(folder.id)}
            oncontextmenu={(e) => openContextMenu(e, "folder", folder.id)}
          >
            <span class="tab-icon"><IconCtl icon={folder.icon} size={24} /></span>
            <span class="tab-name">{folder.name.trim() === "" ? "未命名" : folder.name}</span>
          </button>
        {/each}
        <button
          type="button"
          class="tab-add"
          title="添加文件夹"
          onclick={openNewFolder}
        >
          <UiIcon name="add" size={16} />
        </button>
      </div>
      <button type="button" class="refresh-btn" title="刷新" onclick={refresh}>
        <UiIcon name="refresh" size={16} />
      </button>
    </div>
  {/if}

  <div class="workspace" bind:this={workspaceEl}>
    <section
      class="list-pane"
      style:flex={listWidth === null ? "1 1 0" : `0 0 ${listWidth}px`}
    >
      {#if errorMessage}
        <p class="list-error" role="alert">{errorMessage}</p>
      {/if}
      <div class="list-scroll">
        {#if itemsLoading && items.length === 0}
          <p class="list-hint">加载中…</p>
        {:else}
          {#each filteredItems as item (item.id)}
            <div
              class="item"
              class:active={!multiSelect && item.id === selectedItemId}
              class:checked={multiSelect && checkedIds.includes(item.id)}
              role="button"
              tabindex="0"
              onclick={() => handleItemClick(item)}
              onkeydown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  handleItemClick(item);
                }
              }}
              oncontextmenu={(e) => openContextMenu(e, "item", item.id)}
            >
              <span class="item-icon">
                <IconCtl icon={item.icon} size={32} />
              </span>
              <span class="item-text">
                <span class="item-title">{item.title.trim() === "" ? "无标题" : item.title}</span>
                {#if subtitle(item)}
                  <span class="item-sub">{subtitle(item)}</span>
                {/if}
              </span>
              {#if multiSelect}
                <span class="check" class:on={checkedIds.includes(item.id)}>
                  {checkedIds.includes(item.id) ? "✓" : ""}
                </span>
              {/if}
            </div>
          {:else}
            <p class="list-hint">此文件夹暂无条目</p>
          {/each}
        {/if}
      </div>

      <div class="list-commandbar">
        {#if multiSelect}
          <button
            type="button"
            class="cb-icon active"
            title="退出多选"
            onclick={toggleMultiSelect}
          >
            <UiIcon name="multi" size={16} />
          </button>
          <div class="cb-line"></div>
          <div class="cb-actions">
            <button type="button" class="cb-action" onclick={selectAll}>
              <UiIcon name="multi" size={16} />
              <span>{checkedIds.length === items.length ? "取消全选" : "全选"}</span>
            </button>
            <div class="cb-line"></div>
            <button type="button" class="cb-action" disabled={checkedIds.length === 0}>
              <UiIcon name="folder" size={16} />
              <span>移动</span>
            </button>
            <div class="cb-line"></div>
            <button
              type="button"
              class="cb-action"
              disabled={checkedIds.length === 0}
              onclick={deleteChecked}
            >
              <UiIcon name="delete" size={16} />
              <span>删除</span>
            </button>
          </div>
        {:else}
          <button
            type="button"
            class="cb-icon"
            title="多选"
            onclick={toggleMultiSelect}
          >
            <UiIcon name="multi" size={16} />
          </button>
          <div class="cb-line"></div>
          <button
            type="button"
            class="cb-add"
            title="添加"
            disabled={selectedFolderId === null}
            onclick={openNewItem}
          >
            <UiIcon name="add" size={16} />
          </button>
        {/if}
      </div>
    </section>

    <div class="splitter" role="separator" aria-orientation="vertical" onmousedown={startResize}>
      <span>⋮</span>
    </div>

    <section class="detail-pane">
      <PasswordDetail
        itemId={selectedItemId}
        onDeleted={handleDeleted}
        onChanged={handleChanged}
        onAdd={openNewItem}
      />
    </section>
  </div>

  <!-- 右键菜单 -->
  {#if ctxMenu}
    <div class="ctx-scrim" onclick={() => (ctxMenu = null)}></div>
    <div class="ctx-menu" style:left="{ctxMenu.x}px" style:top="{ctxMenu.y}px">
      <button type="button" class="ctx-item" onclick={() => contextAction("add")}>
        <UiIcon name="add" size={16} />
        <span>添加</span>
      </button>
      <div class="ctx-sep"></div>
      <button type="button" class="ctx-item danger" onclick={() => contextAction("delete")}>
        <UiIcon name="delete" size={16} />
        <span>删除</span>
      </button>
    </div>
  {/if}

  <!-- 新建对话框 -->
  {#if dialog}
    <div class="dlg-scrim" onclick={closeDialog}></div>
    <div class="dialog" role="dialog" aria-modal="true">
      <div class="dlg-head">
        <h2>{dialog === "folder" ? "添加文件夹" : "添加密码"}</h2>
        <button type="button" class="dlg-close" title="关闭" onclick={closeDialog}>✕</button>
      </div>

      {#if dialog === "folder"}
        <input
          class="dlg-input"
          bind:value={newFolderName}
          placeholder="文件夹名称"
          maxlength={100}
          autofocus
          onkeydown={(e) => {
            if (e.key === "Enter") void submitFolder();
          }}
        />
      {:else}
        <input
          class="dlg-input"
          bind:value={newItemTitle}
          placeholder="标题"
          maxlength={100}
          autofocus
          onkeydown={(e) => {
            if (e.key === "Enter") void submitItem();
          }}
        />
        <input class="dlg-input" bind:value={newItemAccount} placeholder="账号（可选）" />
        <input
          class="dlg-input"
          type="password"
          bind:value={newItemPassword}
          placeholder="密码（可选）"
        />
      {/if}

      {#if dialogError}
        <p class="dlg-error" role="alert">{dialogError}</p>
      {/if}

      <div class="dlg-actions">
        <button type="button" class="dlg-btn" disabled={dialogBusy} onclick={closeDialog}>
          取消
        </button>
        <button
          type="button"
          class="dlg-btn accent"
          disabled={dialogBusy}
          onclick={() => (dialog === "folder" ? submitFolder() : submitItem())}
        >
          {dialogBusy ? "保存中…" : "创建"}
        </button>
      </div>
    </div>
  {/if}

  <SyncDialog
    open={syncOpen}
    onClose={() => (syncOpen = false)}
    onOpenSettings={() => {
      syncOpen = false;
      settingsOpen = true;
    }}
    onDownloaded={() => {
      selectedFolderId = null;
      selectedItemId = null;
      checkedIds = [];
      void loadFolders();
    }}
  />

  <GeneratorDialog open={generatorOpen} onClose={() => (generatorOpen = false)} />

  <SettingsPanel open={settingsOpen} onClose={() => (settingsOpen = false)} />
</main>

<style>
  .main-page {
    position: relative;
    z-index: 1;
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  /* ---------- 文件夹标签条 / 搜索条 ---------- */

  .folder-bar {
    flex-shrink: 0;
    height: 48px;
    display: flex;
    align-items: stretch;
    padding-right: 8px;
    border-bottom: 1px solid var(--line-soft);
  }

  .tabs {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: flex-end;
    padding-left: 8px;
    overflow-x: auto;
    overflow-y: hidden;
  }

  .tabs::-webkit-scrollbar {
    height: 0;
  }

  .tab {
    flex: 0 1 240px;
    min-width: 96px;
    height: 40px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    border-right: 1px solid var(--line-soft);
    border-radius: 8px 8px 0 0;
    color: var(--text);
    opacity: 0.85;
  }

  .tab:hover {
    background: var(--hover);
    opacity: 1;
  }

  .tab.active {
    background: var(--tab-active);
    opacity: 1;
  }

  .tab-icon {
    width: 32px;
    height: 32px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .tab-name {
    font-size: 14px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tab-add {
    width: 48px;
    height: 48px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text);
    opacity: 0.85;
  }

  .tab-add:hover {
    background: var(--hover);
    opacity: 1;
  }

  .refresh-btn {
    width: 40px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text);
    opacity: 0.75;
    border-left: 1px solid var(--line-soft);
  }

  .refresh-btn:hover {
    background: var(--hover);
    opacity: 1;
  }

  .search-bar {
    flex-shrink: 0;
    height: 48px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 16px;
    border-bottom: 1px solid var(--line-soft);
  }

  .search-input {
    flex: 1;
    min-width: 0;
    height: 32px;
    padding: 0 8px;
    font: inherit;
    font-size: 14px;
    color: var(--text);
    background: transparent;
    border: none;
    border-bottom: 2px solid var(--accent);
    outline: none;
  }

  .search-close {
    width: 32px;
    height: 32px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-dim);
    border-radius: var(--radius-control);
  }

  .search-close:hover {
    background: var(--hover);
  }

  /* ---------- 工作区 ---------- */

  .workspace {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  .list-pane {
    flex: 1 1 0;
    min-width: 300px;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .list-error {
    margin: 6px 12px 0;
    font-size: 12px;
    color: var(--danger);
  }

  .list-scroll {
    flex: 1;
    overflow-y: auto;
    padding: 4px 0;
  }

  .item {
    position: relative;
    height: 60px;
    margin: 2px 0;
    padding: 0 10px;
    display: flex;
    align-items: center;
    gap: 14px;
    cursor: pointer;
    color: var(--text);
  }

  .item:hover {
    background: var(--accent-soft);
  }

  .item.active {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
  }

  .item.checked {
    background: var(--accent-soft);
  }

  .item-icon {
    width: 46px;
    height: 46px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--acrylic);
  }

  .item-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 2px;
    height: 100%;
  }

  .item-title {
    font-size: 16px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .item-sub {
    font-size: 12.6px;
    line-height: 1.3;
    opacity: 0.6;
    min-height: 24px;
    max-height: 33px;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    text-overflow: ellipsis;
  }

  .check {
    width: 20px;
    height: 20px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    border: 1px solid var(--line);
    border-radius: 50%;
  }

  .check.on {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }

  .list-hint {
    margin: 0;
    padding: 28px 0;
    text-align: center;
    font-size: 12px;
    color: var(--text-faint);
  }

  /* ---------- 列表命令栏 ---------- */

  .list-commandbar {
    flex-shrink: 0;
    height: 40px;
    display: flex;
    align-items: stretch;
    border-top: 1px solid var(--line-soft);
    background: var(--card);
    backdrop-filter: blur(20px);
  }

  .cb-icon {
    width: 40px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text);
  }

  .cb-icon:hover,
  .cb-icon.active {
    background: var(--hover);
  }

  .cb-line {
    width: 1px;
    flex-shrink: 0;
    background: var(--line-soft);
  }

  .cb-add {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text);
  }

  .cb-add:hover:not(:disabled) {
    background: var(--hover);
  }

  .cb-add:disabled {
    opacity: 0.4;
  }

  .cb-actions {
    flex: 1;
    display: flex;
    align-items: stretch;
  }

  .cb-actions .cb-line {
    width: 1px;
  }

  .cb-action {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    font-size: 14px;
    color: var(--text);
  }

  .cb-action:hover:not(:disabled) {
    background: var(--hover);
  }

  .cb-action:disabled {
    opacity: 0.5;
  }

  /* ---------- 分隔条 ---------- */

  .splitter {
    width: 8px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: color-mix(in srgb, var(--accent) 50%, transparent);
    color: var(--text);
    cursor: col-resize;
  }

  .splitter span {
    font-size: 12px;
    opacity: 0.6;
    writing-mode: vertical-rl;
  }

  .detail-pane {
    flex: 2 1 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  /* ---------- 右键菜单 ---------- */

  .ctx-scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
  }

  .ctx-menu {
    position: fixed;
    z-index: 51;
    min-width: 140px;
    padding: 4px;
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: 8px;
    box-shadow: var(--shadow-flyout);
  }

  .ctx-item {
    width: 100%;
    height: 32px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 10px;
    font-size: 14px;
    color: var(--text);
    border-radius: var(--radius-control);
  }

  .ctx-item:hover {
    background: var(--hover);
  }

  .ctx-item.danger {
    color: var(--danger);
  }

  .ctx-sep {
    height: 1px;
    margin: 4px 6px;
    background: var(--line-soft);
  }

  /* ---------- 新建对话框 ---------- */

  .dlg-scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: rgba(0, 0, 0, 0.25);
  }

  .dialog {
    position: fixed;
    z-index: 61;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: 360px;
    padding: 20px 24px 24px;
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--line);
    border-radius: 8px;
    box-shadow: var(--shadow-flyout);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .dlg-head {
    display: flex;
    align-items: center;
    margin-bottom: 4px;
  }

  .dlg-head h2 {
    margin: 0;
    font-size: 20px;
    font-weight: 600;
  }

  .dlg-close {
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

  .dlg-close:hover {
    background: var(--hover);
  }

  .dlg-input {
    height: 36px;
    padding: 0 10px;
    font: inherit;
    font-size: 14px;
    color: var(--text);
    background: color-mix(in srgb, var(--text) 5%, transparent);
    border: 1px solid var(--line);
    border-radius: var(--radius-control);
    outline: none;
  }

  .dlg-input:focus {
    border-color: var(--accent);
  }

  .dlg-error {
    margin: 0;
    font-size: 12px;
    color: var(--danger);
  }

  .dlg-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 8px;
  }

  .dlg-btn {
    min-width: 84px;
    height: 32px;
    padding: 0 14px;
    font-size: 14px;
    color: var(--text);
    background: color-mix(in srgb, var(--text) 6%, transparent);
    border: 1px solid var(--line);
    border-radius: var(--radius-control);
  }

  .dlg-btn:hover:not(:disabled) {
    background: var(--hover);
  }

  .dlg-btn.accent {
    color: var(--on-accent);
    background: var(--accent);
    border-color: transparent;
  }

  .dlg-btn.accent:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .dlg-btn:disabled {
    opacity: 0.55;
  }
</style>
