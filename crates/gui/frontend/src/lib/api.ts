/**
 * Tauri IPC 封装：前端只通过这里调用 Rust command。
 *
 * 约定：
 * - command 名与 Rust 侧 `#[tauri::command]` 函数名一致（snake_case）；
 * - 参数对象用 camelCase（Tauri 自动映射 Rust 侧 snake_case 形参）；
 * - DTO 字段 camelCase（Rust 侧 `#[serde(rename_all = "camelCase")]`）；
 * - 返回值不包含任何密码明文（解锁摘要只含计数与路径）。
 */
import { invoke } from "@tauri-apps/api/core";

/** 解锁后的密码箱摘要（不含密码等敏感内容）。 */
export interface VaultSummary {
  /** 密码箱文件路径。 */
  path: string;
  /** 文件夹数量。 */
  folderCount: number;
  /** 密码条目数量。 */
  itemCount: number;
}

/** 用主密码解密并打开已有密码箱。 */
export function openVault(path: string, password: string): Promise<VaultSummary> {
  return invoke<VaultSummary>("open_vault", { path, password });
}

/** 以主密码创建新密码箱并写入路径（路径已存在时报错）。 */
export function createVault(path: string, password: string): Promise<VaultSummary> {
  return invoke<VaultSummary>("create_vault", { path, password });
}

// ---------- 页面 2：主界面（文件夹与条目列表） ----------

/** 图标（kind 与 IconType 线上值一致：1=SegoeMDL2 符号、2=Base64 图片、3=SVG path）。 */
export interface IconDto {
  kind: number;
  value: string;
}

/** 文件夹（导航行）。 */
export interface FolderDto {
  id: string;
  name: string;
  order: number;
  /** RFC3339 时间戳。 */
  updatedAt: string;
  icon: IconDto;
}

/** 条目摘要（列表行；不含密码明文）。 */
export interface ItemSummary {
  id: string;
  folderId: string;
  title: string;
  /** “账号”键值对的值（无则为空）。 */
  username: string;
  /** 密码是否非空。 */
  hasPassword: boolean;
  remark: string;
  updatedAt: string;
  icon: IconDto;
}

/** 键值对（详情页可编辑字段）。 */
export interface KeyValuePairDto {
  id: string;
  key: string;
  value: string;
}

/** 条目详情（不含密码明文；页面 3 用独立命令显隐/复制密码）。 */
export interface ItemDetail {
  id: string;
  folderId: string;
  title: string;
  remark: string;
  updatedAt: string;
  icon: IconDto;
  keyValuePairs: KeyValuePairDto[];
  hasPassword: boolean;
}

/** 列出文件夹（按 order 排序）。 */
export function listFolders(): Promise<FolderDto[]> {
  return invoke<FolderDto[]>("list_folders");
}

/** 列出文件夹下的条目（按 order 排序）。 */
export function listItems(folderId: string): Promise<ItemSummary[]> {
  return invoke<ItemSummary[]>("list_items", { folderId });
}

/** 获取条目详情。 */
export function getItem(id: string): Promise<ItemDetail> {
  return invoke<ItemDetail>("get_item", { id });
}

// ---------- 页面 3：条目编辑/详情 ----------

/** 键值对输入（保存用；新行 id 由前端生成）。 */
export interface KeyValuePairInput {
  id: string;
  key: string;
  value: string;
}

/**
 * 保存条目编辑（Rust 侧自动落盘写回；写盘失败时内存回滚并报错）。
 * password：undefined/null = 不改密码；string = 设置新值（空串 = 清空）。
 */
export function saveItem(
  id: string,
  title: string,
  remark: string,
  keyValuePairs: KeyValuePairInput[],
  password?: string | null,
): Promise<VaultSummary> {
  return invoke("save_item", { id, title, remark, keyValuePairs, password });
}

/** 按需揭示密码明文（仅用户主动显隐/复制时调用）。 */
export function revealItemPassword(id: string): Promise<string> {
  return invoke<string>("reveal_item_password", { id });
}

/** 密码生成器配置（页面 3 快速生成与页面 4 完整生成器共用）。 */
export interface GeneratorConfig {
  length: number;
  useUppercase: boolean;
  useLowercase: boolean;
  useNumbers: boolean;
  useSymbols: boolean;
}

/** 生成随机密码（OS 级 CSPRNG；长度须 ≥ 勾选字符集数）。 */
export function generatePassword(config: GeneratorConfig): Promise<string> {
  return invoke<string>("generate_password", {
    length: config.length,
    useUppercase: config.useUppercase,
    useLowercase: config.useLowercase,
    useNumbers: config.useNumbers,
    useSymbols: config.useSymbols,
  });
}

// ---------- 页面 4：密码生成器 ----------

/** 强度信息（对应 lavcode-core 的 PasswordStrength 展示子集）。 */
export interface StrengthInfo {
  /** zxcvbn score（0-4）。 */
  score: number;
  /** 标签（极弱/弱/中等/强/极强）。 */
  label: string;
}

/** 生成 + 评估结果（单次 IPC，避免两次调用乱序）。 */
export interface GeneratedPassword {
  password: string;
  strength: StrengthInfo;
}

/** 生成密码并评估强度（页面 4 参数变化实时刷新用）。 */
export function generatePasswordAssessed(
  config: GeneratorConfig,
): Promise<GeneratedPassword> {
  return invoke<GeneratedPassword>("generate_password_assessed", {
    length: config.length,
    useUppercase: config.useUppercase,
    useLowercase: config.useLowercase,
    useNumbers: config.useNumbers,
    useSymbols: config.useSymbols,
  });
}

// ---------- 页面 5：设置 ----------

export type ThemeMode = "system" | "light" | "dark";
export type FontChoice = "system" | "serif" | "mono";
export type SyncProvider = "none" | "webdav" | "github";

/** 应用全量设置（持久化形态；不含凭据）。 */
export interface AppSettingsDto {
  theme: ThemeMode;
  font: FontChoice;
  sync: {
    provider: SyncProvider;
    webdav: { baseUrl: string; username: string };
    github: { owner: string; repo: string; clientId: string };
  };
}

/** 获取当前设置。 */
export function getSettings(): Promise<AppSettingsDto> {
  return invoke<AppSettingsDto>("get_settings");
}

/**
 * 保存设置。
 * webdavPassword/githubToken：undefined/空 = 保留已存凭据（keyring）；
 * 非空 = 更新凭据。
 */
export function saveSettings(
  settings: AppSettingsDto,
  webdavPassword?: string | null,
  githubToken?: string | null,
  syncPassword?: string | null,
): Promise<void> {
  return invoke("save_settings", {
    settings,
    webdavPassword: webdavPassword ?? null,
    githubToken: githubToken ?? null,
    syncPassword: syncPassword ?? null,
  });
}

/** 测试同步连接（Rust 侧真实后端探测；作用于已持久化设置——先保存）。 */
export function testSyncConnection(): Promise<string> {
  return invoke<string>("test_sync_connection");
}

/** 云同步状态（不含任何凭据）。 */
export interface SyncStatusDto {
  provider: SyncProvider;
  /** 展示名：GitHub / WebDAV / 未配置。 */
  label: string;
  /** 目标仓库 owner/repo 或 WebDAV 网址。 */
  target: string;
  /** 配置是否完整（提供方/字段/凭据）。 */
  configured: boolean;
  /** 远端是否已有同步文件。 */
  remoteExists: boolean;
  /** 远端版本摘要（sha/etag 前 12 位）。 */
  remoteVersion: string | null;
  /** 人类可读的状态/错误说明。 */
  detail: string;
}

/** 查询远端同步状态（只读，不修改数据）。 */
export function getSyncStatus(): Promise<SyncStatusDto> {
  return invoke<SyncStatusDto>("sync_status");
}

/** 上传当前密码箱到云端（本地覆盖云端）。 */
export function syncUpload(): Promise<string> {
  return invoke<string>("sync_upload");
}

/** 从云端下载并覆盖本地密码箱（云端覆盖本地）。 */
export function syncDownload(): Promise<VaultSummary> {
  return invoke<VaultSummary>("sync_download");
}

/** GitHub 设备码（OAuth Device Flow）信息。 */
export interface DeviceCodeDto {
  userCode: string;
  verificationUri: string;
  interval: number;
  expiresIn: number;
}

/** 设备码轮询结果。 */
export interface DevicePollDto {
  status: "pending" | "slow_down" | "success" | "expired" | "denied" | string;
  message: string;
  interval: number;
}

/** 发起 GitHub 设备码登录（Client ID 为空时读取已保存配置）。 */
export function githubDeviceStart(clientId: string): Promise<DeviceCodeDto> {
  return invoke<DeviceCodeDto>("github_device_start", { clientId });
}

/** 轮询设备码授权结果；成功后 Token 已写入系统凭据库。 */
export function githubDevicePoll(): Promise<DevicePollDto> {
  return invoke<DevicePollDto>("github_device_poll");
}

/** 取消进行中的设备码登录。 */
export function githubDeviceCancel(): Promise<void> {
  return invoke<void>("github_device_cancel");
}

/** 用系统浏览器打开 GitHub 授权页。 */
export function githubOpenUrl(url: string): Promise<void> {
  return invoke<void>("github_open_url", { url });
}


/** 当前已解锁密码箱信息（null = 未解锁）。 */
export interface VaultInfo {
  path: string;
  folderCount: number;
  itemCount: number;
}

export function getVaultInfo(): Promise<VaultInfo | null> {
  return invoke<VaultInfo | null>("get_vault_info");
}

// ---------- 启动自动解锁与入口 CRUD ----------

/**
 * 启动自动解锁：密码箱固定位于 XDG 数据目录路径，加密密钥存系统凭据库
 * （由电脑登录密码解锁）。首次启动自动创建；失败时返回错误（前端回退
 * 到手动解锁页）。
 */
export function autoUnlock(): Promise<VaultSummary> {
  return invoke<VaultSummary>("auto_unlock");
}

/** 新建文件夹（自动落盘写回），返回最新密码箱摘要。 */
export function createFolder(name: string): Promise<VaultSummary> {
  return invoke<VaultSummary>("create_folder", { name });
}

/** 删除文件夹及其全部条目（自动落盘写回）。 */
export function deleteFolder(id: string): Promise<VaultSummary> {
  return invoke<VaultSummary>("delete_folder", { id });
}

/** 新建密码条目（账号可空；自动落盘写回）。 */
export function createItem(
  folderId: string,
  title: string,
  password: string,
  account: string,
): Promise<VaultSummary> {
  return invoke<VaultSummary>("create_item", {
    folderId,
    title,
    password,
    account,
  });
}

/** 删除密码条目（自动落盘写回）。 */
export function deleteItem(id: string): Promise<VaultSummary> {
  return invoke<VaultSummary>("delete_item", { id });
}
