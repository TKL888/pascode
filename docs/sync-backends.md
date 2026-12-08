# lavcode-sync：同步后端设计与冲突策略

> 对应 crate：`crates/sync`（lavcode-sync）。
> 事实来源：`docs/features.md` §C1–C6、`docs/data-model.md` §1/§2（基于原版源码
> `a540fa7` 侦察）；选型依据：`docs/architecture-decision.md` §3（已确认决策：
> reqwest(rustls) 手写薄客户端，不引入 octocrab / dav-xml-client / fast-dav-rs）。

## 1. 定位：与架构文档 7-crate 划分的关系

架构文档 §5.2 把网络客户端分在 `backup`（WebDAV）与 `git`（GitHub/Gitee REST）
两个 crate。本 crate 按当前任务要求以**单个 `lavcode-sync`** 承接这两者的
**文件级网络客户端部分**：

| 架构文档规划 | 本 crate 覆盖 | 未覆盖（后续立项） |
|---|---|---|
| backup：`DavClient`（GET/PUT/MKCOL） | ✅ `webdav::WebDavBackend` | 备份文件字节格式（LAVCODE1/LAVCODE2 加密封装）→ lavcode-core / 后续 backup 层 |
| git：GitHub/Gitee REST 客户端 | ✅ `github::GithubBackend`（文件级） | 实体级 Issue=表/Comment=行模型、OAuth 回环回调 → 后续 git crate |
| vault：`Merge::auto_merge` | ❌（不在网络层职责内） | 实体级合并算法 → 后续 vault crate |

文件级语义 = 后端只负责“把 `Lavcode/sync1.lc` 这样的单个文件搬上搬下”，
不理解密码箱内部结构；加密发生在调用方（lavcode-core），符合
“业务核心零网络依赖、网络层零业务依赖”的分层。

## 2. 原版 Lavcode 的同步语义（侦察结论）

原版策略**并非不明确**，而是“每次同步由用户在对话框里显式三选一”
（`SyncDialog`，features.md §C5），没有任何自动冲突检测：

| 原版按钮 | 原版行为 | 本 crate 的文件级等价物 |
|---|---|---|
| 云端覆盖本地 | `HandleRemoteToLocal`：下载远端 → 直接 `ReplaceDbFile` 覆盖本地 | `SyncBackend::download` |
| 本地覆盖云端 | `HandleLocalToRemote`：本地 → 加密 → 直接 `PUT` 上传 | `upload_conservative(..., snapshot = None)`（显式盲覆盖） |
| 合并 | `Merge.AutoMerge()` 四步实体级合并 | 不在本 crate；见 §4 |

AutoMerge 四步（原版 `Modules/SqliteSync/Merge.cs`）：

1. 合并双方 `DeletedItem` 墓碑，删除对应条目；
2. 双方都存在的条目按 `UpdatedAt`（SQLite 列 `LastEditTime`，本地时间无时区）较新者获胜；
3. 仅一方存在的条目加入结果；
4. 合并后写回本地并重新上传；旧本地内容先复制到 `Local/History/{yyMMddHHmmssff}`。

原版的兜底机制只有第 4 步的 History 备份——两台设备同时编辑时**静默互相覆盖**，
用户无感知。

## 3. 本 crate 的冲突策略：保守默认

`conflict::upload_conservative` 在上传前对比“下载时的版本快照”与“远端当前状态”：

| snapshot | 远端现状 | 行为 |
|---|---|---|
| `None` | 任意 | 直接上传（调用方显式选择盲覆盖 = 原版“本地覆盖云端”） |
| `Some(v)` | 版本 == v | 上传 |
| `Some(v)` | 版本 != v | `Refused`，**不写远端**，交上层提示用户 |
| `Some(v)` | 已被删除 | `Refused`（`actual = None`；删除也是远程修改） |

版本标识（`RemoteVersion`）：WebDAV 用 `ETag`（退化 `Last-Modified`；两者皆无 →
显式 `Unsupported` 错误，不静默降级）；GitHub 用 blob `sha`。

与原版行为的关系：**只严不松**。原版是无校验覆盖；本策略在“远端未变”时行为与
原版完全一致，仅在“远端已变”时多一道护栏。上层 GUI 可在 `Refused` 时呈现原版
三按钮语义（重新下载合并 / 强制覆盖 / 放弃本地修改）。

### TOCTOU 说明

`stat → upload` 是客户端侧 check-then-act，存在竞态窗口：

- **GitHub**：PUT 携带当前 blob sha，服务端做乐观并发校验（并发修改 → 409 →
  `SyncError::RemoteChanged`），实际是双层防护；
- **WebDAV**：普通 PUT 无服务端条件写。RFC 4918 §10.4.1 的 `If: (<etag>)` 头
  理论上可行，但各服务器（坚果云等）支持程度不一、且 ETag 格式私有，未启用。
  窗口存在但极小，且原版行为本来是无校验覆盖。

## 4. 实体级 AutoMerge 的后续接入（vault crate 立项时）

文件级护栏挡住“静默覆盖”，但真正的“合并”需要实体级语义（原版四步规则）。
接入方式已预留：

1. `lavcode-core::model::Vault` 已含 `DeletedItem` 墓碑、`UpdatedAt`（`touch()`）
   字段——正是 AutoMerge 四步规则的全部输入；
2. vault crate 实现 `Merge::auto_merge(local: &Vault, remote: &Vault) -> Vault`
   纯函数（表驱动测试覆盖四步规则 + 边界）；
3. 上层流程变为：`upload_conservative` 返回 `Refused` → `download` 远端 →
   `auto_merge` → 用合并结果重试上传（或直接采纳合并结果）。

## 5. GitHub 后端与原版的差异（有意）

| 维度 | 原版 `GitHubConService` | 本 crate `GithubBackend` |
|---|---|---|
| 存储模型 | 私有仓库 `LavcodeStorage` 的 Issues+Comments（Issue=表、Comment=行，四张表） | 仓库内单文件（如 `Lavcode/sync1.lc`） |
| 建仓 | 自动创建私有仓库 | 不建仓（调用方提供 owner/repo；自动建仓可后续加） |
| 认证 | OAuth（UWP 回环）| PAT token（`Authorization: Bearer`）；OAuth 回环属 git crate 立项范围 |
| 评论 65535 字节上限 | 受此限制（features.md §C1 风险提示） | 无此限制（文件走 Contents API/Blob API） |

选择文件级的理由：与 WebDAV 后端语义统一（同一个 trait、同一套冲突策略），
且 LAVCODE2 备份文件本就是整体加密的字节流，天然适合单文件存储；
Issue/Comment 模型留给需要“Windows 版互通”的场景再立项（C4 兼容性评估）。

## 6. Gitee：未实现——差异点与接入方式

原版 Gitee 客户端（`GiteeConService.cs`）就是对 `https://gitee.com/api/v5/`
的手写 REST，与 GitHub 版逻辑一一对应。若后续实现 `GiteeBackend`，已知差异点：

| 维度 | GitHub（本 crate 已实现） | Gitee（待接入，接入时以官方 OpenAPI 文档核实） |
|---|---|---|
| API 基地址 | `https://api.github.com` | `https://gitee.com/api/v5` |
| 认证方式 | `Authorization: Bearer <token>` 头 | 原版走 **query 参数** `access_token`（Gitee 也支持头方式，接入时核实优先级） |
| Contents 端点 | `GET/PUT /repos/{owner}/{repo}/contents/{path}` | 同形状 v5 端点；**更新是否强制携 `sha`、过期 sha 的错误码（409/422）需实测核实**——本 crate 的乐观并发映射据此调整 |
| 大文件限制 | 超出 Contents API 限制 → `Unsupported`（需 Git Blob API） | 限制阈值不同，接入时同样以“显式 Unsupported 而非静默空内容”处理 |
| 限速 | 403/429 + `X-RateLimit-Remaining: 0` → `RateLimited` | 限速头与阈值不同（原版仅设 5s 超时无限速处理）；接入时按响应头/文档实现同类映射 |
| 响应形状 | `{content, encoding, sha, size}` | 字段基本同名；目录列表返回数组等细节差异需实测 |

**接入方式**（预计 <200 行）：新建 `crates/sync/src/gitee.rs`，实现
`GithubBackend` 的同构逻辑（可直接复用 `conflict` 层与 `SyncError` 变体；
`GithubConfig.api_base` 的模式可推广为 `GiteeConfig`），配置 `api_base`
指向 v5 端点、认证改 query 参数。测试同样走 mockito 打桩。
**注意**：上表 Gitee 列中标“需核实/实测”的条目是本次侦察未覆盖的事实空白，
不得在实现时凭空假定（规范 D1）。

## 7. 有意偏离清单（规范 C4/C5）

1. **不做 128KB 分块上传**：原版分块是 UWP `HttpWebRequest` 的限制性 workaround；
   reqwest/hyper 整包请求带 `Content-Length`，语义一致。大文件（>100MB 级）
   场景如出现再评估流式上传。
2. **`delete` 幂等**（404 → Ok）：原版无删除操作；幂等便于同步清理且无兼容负担。
3. **trait 增加第 5 个方法 `stat`**：任务给定的 4 个最小方法之外，冲突检测需要
   版本快照；两个后端都能近零成本提供（HEAD 头 / Contents sha）。
4. **`exists` 在服务器不支持 HEAD（405/501）时报 `Unsupported`** 而非退化为
   下载整个文件探测：显式失败优于隐蔽的带宽浪费。
5. **凭据用 `secrecy::SecretString`**：对齐 lavcode-core 约定与架构决策 §4
   （敏感凭据不落明文）。

## 8. 验证状态（规范 E4）

- 测试形态：mockito 打桩（WebDAV 五动词 + GitHub Contents API + 内存 fake
  后端的冲突四象限）。**未**对真实网盘/GitHub 做在线 e2e（需要真实凭据，
  属手工验收清单，见架构文档 §6）。
- 实际执行的命令与结果以当次交付审计为准；本文档编写时以
  `cargo test -p lavcode-sync` 的实际输出为唯一验收依据。
