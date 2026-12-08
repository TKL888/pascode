# Lavcode Linux Rust 重写 —— 技术选型分析

> 日期：2026-12-03。依据：`docs/features.md`、`docs/data-model.md`、`docs/ui-inventory.md`（均基于 `hal-wang/Lavcode` 提交 `a540fa7` 的源码侦察）。
> 本文只做对比与建议，不写代码。所有 crate 版本均于 2026-12-03 经 crates.io API 核实（下文标注“已核实”）。
> 遵循《AI Rust 工程开发规范 V1.1》：A0 架构优先、C4 数据格式兼容需显式评估、D2/D3 迁移规格与架构设计先行、E4 不虚构验证结果（本文无代码，不涉及编译验证）。

## 决策约束回顾（从三份侦察文档提炼）

| 约束 | 来源 |
|---|---|
| 高保真 UWP 视觉：亚克力/模糊背景、圆角卡片、强调色跟随系统明暗、CommandBar/TabView/TeachingTip 等 Fluent 组件、缩放/入场动画 | ui-inventory.md §1 |
| 数据规模小：个人密码箱，条目通常 < 数千；列表虚拟化不是硬需求 | features.md A3/A5 |
| 必须兼容的数据格式：明文 SQLite 五表 `.lc` 库；`LAVCODE1` + SHA256(MD5(pwd)) 头 + AES-256-CBC（MD5 派生 key、固定 IV）备份字节流；Git 模式 Issue=表/Comment=JSON 行 | data-model.md §2/§3/§4 |
| 四种 Provider（Sqlite/GitHub/Gitee/Api）共用同一合并算法（四步 AutoMerge） | data-model.md §3.1 |
| Windows Hello 在原版中只用于“云端登录验证”，**本地模式本身无解锁** | features.md B1 |
| OAuth 回调走 `lavcode://` 协议激活（UWP 专属），Linux 无此机制 | features.md B2/B3 |

---

# 决策点 1：GUI 框架

## 1.1 候选（已核实版本）

| 框架 | 版本（2026-12-03） | 范式 | 渲染 | Linux 后端 | 成熟度信号 |
|---|---|---|---|---|---|
| **Tauri**（Web 前端） | 2.x 稳定线（3.0.0-alpha.6 已发布，不用于生产） | 前端 HTML/CSS/JS + Rust IPC | 系统 WebView（WebKitGTK） | WebKitGTK（需 GTK/WebKit 系统依赖） | 生态大、发布频繁、ACL/capability 安全模型成熟 |
| **iced** | 0.14.0（2025-12） | 纯 Rust 声明式（Elm 风格） | wgpu（Vulkan/Metal/GL） | wgpu 自绘，无 WebView | 0.x 版本线，API 仍在演进 |
| **egui** | 0.38.0（2026-12） | 立即模式 | wgpu/glow | 自绘，单二进制 | 下载量极大（近 1166 万/月），迭代极快但 0.x |
| **Slint** | 1.19.1（2026-11） | `.slint` DSL + Rust | wgpu/femtovg | 自绘，可 no-std/嵌入式 | 1.x 稳定线，近 136 万下载/月，商业维护 |

## 1.2 关键需求逐项对照

Lavcode 界面的视觉难点（对应 ui-inventory.md）：
1. **亚克力/模糊背景**（`AcrylicBrush`、`BackdropMaterial`，标题栏/列表/命令栏均用）；
2. **圆角卡片 + 阴影**（ProviderSelectButton：CornerRadius 20 + AttachedCardShadow）；
3. **强调色跟随系统**（13 个 `SystemAccentColor` 画刷 + 明暗主题跟随）；
4. **复杂交互组件**：TabView 拖拽换序（FolderList）、CommandBar 多态切换（PasswordListCommandBar 缩放动画）、TeachingTip 引导（5 处）、右键 MenuFlyout、DataGrid（HistoryDialog）、GridSplitter、密码显隐切换、Slider 生成器；
5. **细粒度样式控制**：每个控件独立的边框/背景/前景/状态（CommonStates 全套视觉状态）。

| 能力 | Tauri 2（Web） | iced 0.14 | egui 0.38 | Slint 1.19 |
|---|---|---|---|---|
| 亚克力/背景模糊 | ✅ `backdrop-filter: blur()`（WebKitGTK 支持；性能可接受） | ❌ 无原生 blur，需 shader 自研，成本高 | ❌ 无 | ❌ 无（shader 自定义成本高） |
| 圆角卡片 + 阴影 | ✅ CSS 原生 | ✅ 可定制但逐控件调参 | ⚠️ 弱（全局 Visuals，阴影需自绘） | ✅ 支持 round 边框/阴影 |
| 强调色 + 明暗跟随 | ✅ CSS 变量 + `prefers-color-scheme` + 读取系统主题（见下） | ✅ Theme 结构体，accent 可设 | ⚠️ 手动映射颜色 | ✅ light/dark + accent |
| 系统强调色读取 | ⚠️ 前端无标准 API；可在 Rust 侧读 `gsettings`（GNOME `org.gnome.desktop.interface`）/KDE 配置后注入 CSS 变量（可选功能） | 同左（Rust 侧读） | 同左 | 同左 |
| 拖拽换序 / 多选 / 右键菜单 | ✅ Web 生态现成（HTML5 DnD、contextmenu 自绘菜单） | ⚠️ 多选有，拖拽换序需自研 | ⚠️ 均可自研但繁琐 | ⚠️ 可自研，组件库小 |
| 动画（缩放/入场/命令栏切换） | ✅ CSS transition/keyframes 成熟 | ⚠️ 有 animation API，复杂编排麻烦 | ⚠️ 帧级自驱动 | ✅ DSL 内建动画 |
| 数据表（DataGrid 等价） | ✅ 表格组件现成 | ✅ `iced::table`（基础） | ⚠️ 自研 | ✅ TableView |
| 引导气泡（TeachingTip 等价） | ✅ 自绘 div 定位，简单 | ⚠️ 自研 overlay | ⚠️ 自研 | ⚠️ 自研 |
| 视觉还原上限 | **最高**（HTML/CSS 与 XAML 同为声明式布局，Fluent Design 同源，且有 Fluent UI Web 组件库可参考/借用） | 中高 | 中低 | 中高 |
| 打包体积/依赖 | AppImage/Flatpak/deb；Flatpak 需 WebKitGTK extension；二进制小 + 依赖系统 WebKit | 单二进制，仅需 Vulkan/GL 驱动 | 单二进制，最轻 | 单二进制，最轻之一 |
| 内存占用 | 较高（WebView + JS，约 150–300 MB） | 轻（数十 MB） | 最轻 | 轻 |
| 维护成本 | **双语言**（TS/前端 + Rust）+ npm 供应链 | 纯 Rust | 纯 Rust | Rust + DSL |
| 数据规模适配 | 数千条目 DOM 无压力；可不做虚拟列表 | 同左 | 同左 | 同左 |

## 1.3 权衡

**Tauri 2**
- 优势：视觉还原上限最高且实现成本最低（CSS 与 XAML 心智模型几乎一致：Grid/Flex ↔ Grid/StackPanel，圆角/阴影/模糊/动画全部现成）；Fluent Design 与 Web 设计语言同源，可直接参照 Windows 11 设计稿复刻；46 个 XAML 中 80% 是“卡片 + 文本 + 按钮”型布局，Web 开发效率显著高于自绘框架；Rust 侧仍是强类型的完整后端（vault/sync 全部在 Rust）。
- 劣势：前端是第二套代码库与依赖链（Vite/TS/npm）；WebKitGTK 是 Linux 上的重依赖（Flatpak 打包要带 `org.webkitgtk.WebKit` 扩展，部分极简发行版需额外装包）；内存占用是三个自绘方案的 3–5 倍；IPC 边界（前端 ↔ Rust）需要设计 DTO。
- 风险缓解：Tauri 的 capability/ACL 模型对 IPC 有严格白名单；前端可以不用任何 UI 框架（原生 TS + CSS），把 npm 依赖压到 1–2 个（或零依赖手写组件），供应链风险可控。

**iced 0.14**
- 优势：纯 Rust、单二进制、Elm 风格状态管理与本项目的“消息总线”（`StrongReferenceMessenger`）心智模型接近；theme 体系完整，圆角/间距/字体可控；wgpu 渲染无 WebView 依赖。
- 劣势：0.x API 未稳（0.13→0.14 破坏性变更史），项目中途升级有迁移成本；**没有背景模糊**——亚克力是 Lavcode 视觉的灵魂，需要 shader 或降级为纯色/渐变背景（视觉保真度明显下降）；复杂编排（命令栏缩放动画、引导气泡、拖拽换序）都要手写 widget；社区组件少，等于自己搭一套 Fluent 组件库。

**egui 0.38**
- 优势：原型最快、依赖最轻、迭代极快。
- 劣势：立即模式 + 全局 `Visuals` 的样式模型与“每个卡片独立圆角阴影状态”的需求天然不匹配；无模糊、无 CSS 级控制力；复现 ui-inventory.md 中 TabView/CommandBar/DataGrid/TeachingTip 的保真度最低。**与“高保真还原”的目标冲突最大。**

**Slint 1.19**
- 优势：1.x 稳定、单文件 DSL 描述 UI（类似 QML/XAML 的声明式基因，迁移者上手快）、内建动画与主题、GPU 渲染、可打极小二进制。
- 劣势：**同样没有 backdrop blur**；`.slint` DSL 的样式表达能力强于 egui 弱于 CSS，复杂组件（拖拽 TabView、命令栏状态机）需要较多 Rust 侧胶水；组件生态（官方 gallery 之外的）明显小于 Web；1.x 仍在快速演进（1.19 已含 54 个版本）。

## 1.4 推荐

**首选：Tauri 2（2.x 稳定线；不用 3.0 alpha）+ 原生 TypeScript/Vite 前端（零或极少 UI 框架依赖，纯 CSS 实现 Fluent 样式）。**

理由（按 A0 原则给出工程理由，而非“哪个火选哪个”）：
1. 本项目的**首要目标是视觉保真**（用户明确约束），四个候选中只有 Web 技术栈能以接近零自研成本同时覆盖“模糊 + 圆角阴影 + 系统色 + 动画”四项；其他三者至少缺模糊这一项，而亚克力背景出现在标题栏、列表、命令栏等全部主界面。
2. 次要约束（纯 Rust、低内存、单二进制）在 Tauri 下是**可接受的代价**而非阻断项：密码管理器数据量小、非性能敏感应用，WebView 内存开销无实际影响；Flatpak/AppImage 打包路径成熟。
3. Rust 侧保留全部核心逻辑（vault/backup/sync 与前端解耦，见决策点 5），前端只是壳——即使未来想换前端技术（如改 Web 为原生），核心资产不丢。
4. 风险集中在 WebKitGTK 依赖与双语言维护：前者用 Flatpak manifest 固化版本；后者靠“前端零框架 + 严格 IPC DTO”控制规模。

**备选（若硬性要求纯 Rust 单语言栈）：iced 0.14**，接受“亚克力降级为渐变/纯色背景”的视觉损失，并把 Fluent 组件自研成本计入计划；Slint 1.19 是iced 的同档备选（更看重 DSL 表达力时选它）；**egui 不推荐**用于本目标。

**主题跟随的实现建议（四个方案通用）**：明暗 = 读 GNOME `gsettings org.gnome.desktop.interface color-scheme`（或 KDE `org.kde.plasma.darkmode`）+ 跟随事件；强调色 = GNOME 42+ 的 `color-scheme` accent（`gsettings get org.gnome.desktop.interface color-scheme` 不直接给 accent 时用主题名映射）或 KDE `kdeglobals [General] ColorScheme`；读不到就提供“系统/浅色/深色 + 手动强调色”设置项。这是可选项，不阻断主线。

---

# 决策点 2：密码箱加密与序列化

## 2.1 先澄清“文件格式”是什么（来自 data-model.md）

Lavcode 的“密码箱”实际上是**两个文件层面**，不是一个自定义序列化文件：

1. **本地库** = 标准**明文 SQLite 数据库**（`.lc` 扩展名），五张表（`Folder`/`Password`/`Icon`/`KeyValuePair`/`DelectedItem`），无任何库级加密（无 `PRAGMA key`、非 SQLCipher）。因此**不存在“序列化格式”兼容问题**——SQLite 文件就是 SQLite 文件，任何 SQLite 库都能直接打开。
2. **备份文件** = 自定义字节流：72 字节头（`LAVCODE1` 魔数 8 字节 + `SHA256(MD5(密码))` 大写 hex 64 字节）+ **AES-256-CBC** 密文（PKCS7 填充；密钥 = `MD5(密码)` hex 大写 32 字节；IV 固定 `"Lavcode,the gift"` 16 字节）。
3. （仅 Git 模式）Issue 评论 = Newtonsoft 默认（PascalCase）JSON 行；（仅拖拽）`"Lavcode_P" + JSON` 文本协议。

用户提示中提到的“serde_json / bincode”方向需要修正：**Lavcode 没有任何自定义二进制序列化**，bincode 用不上；serde_json 只用于 Git 同步行与设置存储，不参与本地库或备份文件。

## 2.2 选项

| 选项 | 内容 | 与 Windows 版互通 | 安全性 |
|---|---|---|---|
| **A. 完全兼容（字节级）** | SQLite 原样读写五表；备份文件按 §3 布局实现同样的 MD5→AES-256-CBC（固定 IV）；Git 行按 PascalCase JSON 读写 | ✅ 用户现有 `.lc` 本地库、加密备份、Git 仓库全部直接可用；两版可交替使用 | 继承原格式的弱点（MD5 单轮派生、固定 IV、CBC 无认证标签） |
| **B. 新格式** | 魔数 `LAVCODE2`：Argon2id（盐+迭代）派生 → AES-256-GCM（随机 IV）或 XChaCha20-Poly1305；本地库可选升级 SQLCipher | ❌ 新备份 Windows 版打不开，Windows 侧云同步生态断裂 | 现代标准（认证加密 + 标准 KDF） |
| **C. 双格式（读旧写新）** | 读 A 兼容全部旧文件，新备份写 B | ⚠️ 半互通：Windows 版能读旧备份但读不了新备份——对“同一份备份两端同步”的用户实际是**降级**，复杂度却最高 | 同 B |

## 2.3 权衡

- **A 的成本很低**：AES-CBC + PKCS7 + MD5 + SHA256 在 Rust 里都是成熟小 crate（`aes`/`cbc`/`md-5`/`sha2`），字节级兼容的实现约 100–150 行，且可以用 C# 版生成的真实样本文件做 golden 测试（规范 D6 行为一致性验证）验证。SQLite 侧 `rusqlite` 直接建/读同构 DDL（注意两个特例列名 `LastEditTime`、`SourceId` 与 `KeyValuePair` 的旧主键迁移逻辑）。
- **B/C 的收益是安全升级，代价是生态割裂**。Lavcode 用户把同一份加密备份放在 WebDAV/GitHub 上，Windows 版与 Linux 版混用是真实场景；单方面升级格式会破坏这个场景。且规范 C4 明确：改变原有数据格式必须显式评估并声明。
- **原格式的弱安全点应作为“已知问题”显式记录**（features.md G 节已列：本地库明文、MD5 KDF、固定 IV、非 CSPRNG 生成器），而不是用悄悄换格式来“修”。
- 生成器顺手修正：原版 `System.Random`（非 CSPRNG）→ Rust 用 `rand` 的 `OsRng`，输出分布兼容（均匀混合字符池），这是**行为增强而非格式变更**，无兼容代价。

## 2.4 推荐

**第一阶段：选项 A，字节级完全兼容。** 备份文件读写、SQLite 五表、Git JSON 行、`Lavcode_P` 拖拽协议全部按原格式实现，让用户现有数据零迁移可用。

**格式升级（B）留作显式里程碑**：仅当项目明确宣布“Linux 版不再承诺与 Windows 版备份互通”时启用 `LAVCODE2`（argon2 + aes-gcm），且**保留旧格式读取**。在那之前，把弱点写进文档与 UI 提示（“备份加密采用旧版算法”）即可。

## 2.5 Rust crate 清单（选项 A）

| 用途 | crate | 版本（已核实） | 说明 |
|---|---|---|---|
| SQLite 读写 | `rusqlite` | 0.43.0 | `features = ["bundled"]`（自带 SQLite，免系统依赖）；同步 API，无需异步化 |
| AES（CBC） | `aes` + `cbc` | 0.9 / 0.2 | `cbc` 的默认特性 `block-padding` 即 PKCS7；32 字节 key → AES-256，与 .NET `Aes.Create()` 行为一致 |
| MD5 | `md-5` | 0.11 | 派生密钥 + 生成校验头 |
| SHA-256 | `sha2` | 0.11 | 校验头 `SHA256(MD5(pwd))` |
| hex 编解码 | `hex` | 0.4 | 大写 hex（`.encode_upper()`） |
| 时间/ID | `chrono` + `uuid` | 0.4 / 1.x（1.29） | `UpdatedAt` 解析用宽容策略（sqlite-net 默认 TEXT 格式 `yyyy-MM-dd HH:mm:ss.FFFFFFF` 风格 + ISO 8601 兜底）；Id 生成 v4 |
| 密码生成 | `rand` | 0.10 | `OsRng`（修正原版非 CSPRNG 问题） |
| JSON（Git 行/设置/拖拽） | `serde` + `serde_json` | 1.x | Git 行字段名 PascalCase：用 `#[serde(rename = ...)]` 精确对齐（含 `LastEditTime`/`SourceId`）；`DateTime` 按 RFC 3339 序列化（Newtonsoft round-trip 格式兼容） |
| 错误 | `thiserror` | 2.x | 库内错误类型（规范 A2） |
| 测试 | golden 文件（C# 版生成的 `.lc` 与加密备份样本） | — | 字节级一致性验证（规范 D6） |

---

# 决策点 3：同步后端

## 3.1 各通道的实际技术含量（来自 features.md C1–C4）

存储位置约定（互操作必需，data-model.md §4）：GitHub/Gitee 均使用**私有仓库 `LavcodeStorage`**（缺失时自动创建，描述“Lavcode 存储密码的仓库，请勿手动修改”，开启 Issues），4 张表对应 4 个 Issue（标题即表名 `Folder`/`Password`/`Icon`/`KeyValuePair`），每行 = 1 条评论（JSON）。Rust 版必须沿用同一仓库名与 Issue 标题，才能与 Windows 版共享同一存储。

| 通道 | 实际用到的协议面 | 说明 |
|---|---|---|
| GitHub | REST：`/user`、`/repos`、`/repos/:o/:r/issues`（+分页 20/页）、`/issues/:n/comments`（CRUD + 分页） | 原版用 Octokit 13.0.0，但只碰这几个标准端点 |
| Gitee | REST v5：同上同构（`gitee.com/api/v5`，token 走 query 参数） | 原版就是裸 REST 手写 |
| WebDAV | **仅 3 个动词**：`MKCOL`（建目录验凭据）/ `GET`（下载）/ `PUT`（上传，128KB 分块）+ Basic 认证 | 无 PROPFIND、无 XML 响应解析需求 |
| Api（自建） | 普通 REST + Bearer JWT | 客户端侧只是 HTTP 客户端；服务端（ASP.NET/CloudBase）不在本次重写范围 |

## 3.2 选项对照

**GitHub/Gitee 客户端**

| 选项 | 评价 |
|---|---|
| `reqwest`（rustls）手写薄客户端（推荐） | 端点少、形状固定，约 200–300 行覆盖全部 CRUD + 分页；依赖轻（reqwest + serde_json）；行为与原版 1:1（原版 Gitee 本就是手写 REST）；错误语义自己掌握（404→自动建仓、403→提示配额等） |
| `octocrab` 0.55.0（已核实，2026-12 活跃维护，近 353 万下载/月） | 类型化 GitHub 客户端，质量好；但：① 只覆盖 GitHub，Gitee 仍要手写 → 两套客户端并存；② 拉入大量 serde schema 依赖，包体与编译时间显著增加；③ 版本迭代快（128 个版本），API 漂移风险 |

**WebDAV 客户端**

| 选项 | 版本（已核实） | 评价 |
|---|---|---|
| `reqwest` 手写（推荐） | — | 3 个动词里 GET/PUT 是 reqwest 原生；MKCOL 用 `Method::from_bytes(b"MKCOL")` 自定义方法即可；Basic 认证用 `.basic_auth()`；128KB 分块上传 = 流式 body。**约 150 行，零新增依赖**，且与原版行为（HttpWebRequest 裸调）完全对齐，不受任何第三方 crate 生命周期影响 |
| `dav-xml-client` 0.2.0 | 2026-09 发布，2 个版本，约 2 千下载 | “Minimal sync/async WebDAV (RFC 4918) client”（veeso/dav-xml）。API 对路但**太年轻**：下载量、版本史、issue 处理都未经验证；选它等于赌一个 3 个月历史的库 |
| `fast-dav-rs` 0.19.0 | 27 个版本、活跃（Goopil） | 定位是 **CalDAV/CardDAV**（WebDAV 超集）客户端，hyper + rustls + HTTP/2 + 流式 XML。为 3 个 WebDAV 动词引入 CalDAV 全栈属于杀鸡用牛刀，且其 API 面围绕日历/联系人模型组织 |
| `webdav`（kaldav-rs）0.1.0 | 2025-10 | “Types for WebDAV”——属于 kaldav **服务器**项目的类型库，不是通用客户端，排除 |

## 3.3 OAuth 回调（Linux 适配，原版机制不可用）

原版链路：系统浏览器打开授权页 → 远端通知页 `tool.hal.wang` → 激活 `lavcode://` 协议 → UWP `OnActivated` 收 token。**Linux 桌面没有协议激活这一层**，且通知页绑定了 `protocol=lavcode&app=Lavcode&platform=UWP` 参数，无法直接复用。

| 方案 | 评价 |
|---|---|
| **回环 HTTP 回调**（推荐主线） | `redirect_uri = http://127.0.0.1:{port}/callback`。GitHub 官方支持原生应用用回环 IP 重定向（端口动态）；Gitee 需在其 OAuth 应用配置里登记。**前提：为自己注册新的 OAuth App（client_id）**——不能沿用 hal-wang 的（redirect_uri 不匹配）。实现：Rust 侧 `std::net::TcpListener` 绑 `127.0.0.1:0`（随机端口）→ 单请求取 `code` → 换 token → 关闭，约 60 行，无需引入 axum/hyper |
| 手动粘贴 token（推荐为第一阶段兜底） | 设置页“粘贴 Personal Access Token”（GitHub fine-grained PAT，`repo` 读写 scope；Gitee 个人 token）。零 OAuth 基础设施，用户即插即用，**且对国内网络环境更稳** |
| 深链 `pascode://`（xdg-open 协议） | Linux 上 `.desktop` 文件可以声明 URI scheme，可行但依赖发行版桌面集成，体验不如回环回调可靠，作为可选 |

## 3.4 分期建议

三通道共用同一套 Provider trait 与合并算法（data-model.md §3.1），**拆分成本低**，建议：

- **第一阶段：本地库 + 文件导入/导出 + WebDAV**。覆盖全部离线场景（本地使用、加密备份、坚果云等网盘），不依赖任何外部注册流程，可独立交付验证。
- **第二阶段：GitHub + Gitee**。前置条件：注册 OAuth App（或先只支持手动 token）；工作量主要是薄 REST 客户端 + Issue=表/Comment=行模型（约 500 行内）+ 配额/限速处理（GitHub 60 次/小时匿名→5000 次认证；Gitee 类似）。
- **第三阶段（可选）：Api 模式**。面向自建后端用户，客户端侧只是再一个 reqwest 客户端；优先级最低，且可以等第一阶段稳定后按需求排期。

## 3.5 推荐

**全部用 `reqwest`（`rustls-tls` feature，统一 TLS 栈；不用 native-tls 以免依赖 OpenSSL）+ 手写三个薄客户端（github.rs / gitee.rs / webdav.rs），不引入 octocrab / dav-xml-client / fast-dav-rs。** 理由：① 协议面极小（已核实原版的真实用法），手写成本低且行为可控；② 避免为三个小客户端引入 3 套第三方依赖的生命周期风险（dav-xml-client 尤其年轻）；③ 规范 C3——第三方 API 强绑定时才值得引入封装层，这里 API 面小到不值得。若后续 WebDAV 需求扩展（如需要 PROPFIND 列目录展示远端历史），再评估引入 `dav-xml-client`，届时它已有约一年的成熟期。

---

# 决策点 4：Windows Hello 解锁的替代

## 4.1 先纠正一个前提（来自 features.md B1）

Lavcode 的 Windows Hello **不是“密码箱解锁”**：本地 Sqlite 模式**本身没有任何解锁**（启动即用，无主密码）；`KeyCredentialManager` 只用于云端 Provider 的“登录验证”——已持有 token 时，用生物识别/PIN 代替手动触发登录流程（设置项“登录验证”可关，`WITHOUT_HELLO` 编译开关可整段剔除）。

因此“Linux 上如何解锁密码箱”这个问题在原版语义里不存在；真正要迁移的是两件事：**① 凭据（token/密码）的存储安全；②（可选）云端登录的生物识别捷径。**

## 4.2 选项

| 选项 | 内容 | 评价 |
|---|---|---|
| **A. 忠实降级**：本地无解锁 + 备份密码保留 | 本地库直接打开（同原版）；备份/同步密码（原 `SyncFilePassword`）保留——它是文件格式的一部分（验证头），无法取消 | 行为与 Windows 版完全一致，零成本。**这是基线，不是妥协** |
| **B. Secret Service 凭据库**（推荐在 A 之上叠加） | OAuth token、Gitee refresh_token、同步密码、Api 密码统一存 OS 凭据库：GNOME Keyring / Kwallet | 比原版（明文 JSON 设置文件 `SettingHelper`）更安全；Linux 桌面标准做法，用户零感知。crate：`keyring` 4.2.0（已核实，cross-platform 封装，Linux 后端为 zbus/dbus Secret Service；近 2187 万下载/月）或 `secret-service` 6.0.0（已核实，纯 zbus 的 D-Bus 实现）。**建议 `keyring`**：API 更简洁、若未来回 Windows 可无缝复用（它同时覆盖 Windows Credential Manager） |
| C. PAM / fprintd 生物识别 | 接系统 PAM 或 fprintd 做“登录验证”等价物 | 桌面应用依赖 PAM 需要发行版级配置（pam 模块、setuid），跨发行版差异大、失败模式复杂；fprintd 只做指纹不含 PIN/face，覆盖面窄。**不推荐**：成本/收益比差，且原版里这个功能本来就是可关的次要功能 |
| D. （新增能力）密码箱主密码 / SQLCipher | 给本地库加一层加密（原版没有） | 属于**行为增强**而非移植：会破坏与 Windows 版的本地库互通（加密库 vs 明文库），且引入新 UX 流程（首启设密码、忘记密码即丢失）。可作为**显式 opt-in 里程碑**讨论，不进入第一阶段 |

## 4.3 推荐

**A（基线）+ B（keyring 4.2.0 存全部凭据）**。具体形态：

1. 本地模式：无解锁，与 Windows 版一致；
2. 所有敏感凭据（GitHub/Gitee token、refresh_token、同步密码、Api 密码、WebDAV 账号密码）写入 `keyring`（service 名 `lavcode`，user 名按 provider 区分），设置文件里不再落盘明文凭据——这是对原版的一个**明确的安全改进**（需在文档中声明该行为差异：原版存明文 JSON）；
3. 云端“登录验证”的生物识别捷径：**第一阶段不做**（C 方案成本不成立）；如后续需要，优先考虑 keyring 本身的解锁交互（GNOME Keyring 自带密码/指纹解锁窗口，应用层无需感知）——多数 Linux 用户的“生物识别解锁”体验其实由 keyring 登录弹窗自然提供。
4. D（SQLCipher 主密码）单独立项，明确标注“与 Windows 版不互通”。

---

# 决策点 5：项目结构（Cargo workspace）

## 5.1 设计原则（对应规范 D3：模块边界、所有权边界、数据流）

1. **业务核心零 GUI 依赖**：vault/backup/git 全部纯 Rust 库，可被 CLI、测试、未来的其他前端复用；GUI 只是壳。
2. **依赖方向单一**：`app → core → {vault, backup, git} → model`，禁止反向与横向循环（backup 与 git 互不依赖，共用 core 的 trait）。
3. **Provider 抽象对齐原版**：原 `IConService` + `IFolderService`/`IPasswordService` → Rust trait；具体 Provider 在各 crate 实现，由 app 层按用户选择组装（原版 `ServiceProvider.Register<T>()` 的等价物）。
4. **同步/异步边界**：`rusqlite` 是同步阻塞 API——vault 保持同步（简单、可测）；网络层（backup/git）是 async（reqwest/tokio）；app 层用 `tokio::task::spawn_blocking` 桥接，不在 vault 里塞 async（避免无谓的 `Arc<Mutex>` 与 Send 传染，规范 A5）。
5. **错误模型**：model/core 定义 `thiserror` 错误枚举（`VaultError`/`SyncError`/`AuthError`），app 层按需 `anyhow`（规范 A2：库用语义化错误，应用可 anyhow）。

## 5.2 建议的 crate 划分（7 个 crate + 1 个前端目录）

```
PasCode/
├── Cargo.toml                  # [workspace] members = crates/*, resolver = "2"
├── rust-toolchain.toml         # stable
├── crates/
│   ├── model/                  # lavcode-model
│   ├── core/                   # lavcode-core
│   ├── vault/                  # lavcode-vault
│   ├── backup/                 # lavcode-backup
│   ├── git/                    # lavcode-git
│   ├── app/                    # lavcode-app（Tauri 壳，bin）
│   └── cli/                    # lavcode-cli（可选，第一阶段末加）
├── ui/                         # 前端（Vite + TS，Tauri 消费）
├── docs/                       # 现有三份文档 + 本文
└── testdata/                   # golden 文件（C# 版生成的 .lc / 加密备份样本）
```

| crate | 职责（对应原版） | 关键类型 | 依赖方向 |
|---|---|---|---|
| `model` | 领域模型 + 枚举 + 错误基础（`Lavcode.Model`：`FolderModel`/`PasswordModel`/`KeyValuePairModel`/`IconModel`/`Provider`/`StorageType`/`IconType`；含两枚默认图标 path 常量、`"Lavcode_P"` 协议常量） | 全部 `#[derive(Serialize, Deserialize, Clone, PartialEq)]`；Id 用 newtype `VaultId(String)`（B2：避免混淆） | 无（仅 serde/thiserror） |
| `core` | Provider trait 定义 + 设置存储 + 凭据存储（`IService` + `SettingHelper` + keyring 封装） | `trait Vault { list_folders / add_folder / … }`、`trait SyncBackend`（backup 与 git 各自实现）、`Settings`（TOML，非敏感）、`Credentials`（keyring 门面） | → model |
| `vault` | SQLite 本地库：连接、五表 DDL、旧主键迁移（`TryUpdateKvpId` 等价）、CRUD（事务）、墓碑、**AutoMerge 合并算法**（原版 `Service.Sqlite` + `Merge.cs`） | `VaultDb`（持有 `rusqlite::Connection`，`Send` 不保证，线程内使用或加锁由 app 决策）、`Merge::auto_merge(local, remote)` | → core, model |
| `backup` | 备份文件字节格式（LAVCODE1 头/AES/校验）、文件导入导出、**WebDAV 客户端**、历史备份目录（原版 `SqliteSync`：`BaseSyncHelper`/`DavSyncHelper`/`FileSyncHelper`/`HistoryDialog` 逻辑） | `BackupFile::verify/decrypt/encrypt`、`DavClient`（GET/PUT/MKCOL）、`HistoryEntry` | → core, model |
| `git` | GitHub/Gitee REST 薄客户端、Issue=表/Comment=行模型、OAuth 回环回调 + 手动 token（原版 `Service.GitHub`/`Gitee`/`BaseGit` + `OAuthLoginDialog`） | `GitStorage`（实现 core 的 `SyncBackend`/`Vault` 映射）、`OAuth::loopback()` | → core, model |
| `app` | Tauri 壳：窗口/标题栏/文件关联（`.lc` 打开 = 原版 `OnFileActivated`）、系统主题读取、IPC commands（前端 `invoke` 的入口）、进程生命周期（未保存退出确认） | `#[tauri::command]` 组；状态管理（Tauri State） | → core, vault, backup, git, model |
| `cli`（可选） | 无头操作：导入/导出/合并/校验 `.lc`（方便用户脚本化备份，也是 vault/backup 的集成测试载体） | `std::env::args` 子命令 | → core, vault, backup |

**为什么是 7 个而不是更少**：backup 与 git 是两个独立网络栈（WebDAV vs OAuth+REST），放一起会让 `git` crate 背上 WebDAV 依赖；vault 与 backup 拆开是因为合并算法（vault 侧）与字节格式（backup 侧）的变更频率不同，且 backup 的 WebDAV 客户端未来可能单独演进。crate 数不追求少，追求**依赖方向单一 + 每个 crate 有独立测试边界**（规范 D4 分模块实现与验证）。

**Tauri 的 IPC 设计**：前端所有数据操作走 `invoke("...")` → `#[tauri::command]`（async）→ core trait。DTO 用 serde 自动序列化（Rust 的 model 类型直接跨 IPC，注意：`VaultDb` 等内部类型不暴露给前端，command 层做映射，防止前端拿到不该有的能力——对齐 Tauri capability 最小权限）。

## 5.3 各 crate 依赖清单

```toml
# workspace Cargo.toml（公共依赖统一版本；版本均于 2026-12-03 经 crates.io 核实）
[workspace.dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "2"          # 2.0.21
anyhow = "1"
tokio = { version = "1", features = ["rt-multi-thread", "macros", "process"] }
reqwest = { version = "0.13", features = ["json", "stream", "gzip"] }   # 0.13.5；0.13 默认 TLS 即 rustls，无需再选 tls 特性
rusqlite = { version = "0.43", features = ["bundled"] }   # 0.43.0
aes = "0.9"             # 0.9.4
cbc = "0.2"             # 0.2.1；默认特性 block-padding = PKCS7
md-5 = "0.11"           # 0.11.0
sha2 = "0.11"           # 0.11.3
hex = "0.4"             # 0.4.3
uuid = { version = "1", features = ["v4"] }   # 1.29.3
chrono = { version = "0.4", features = ["serde"] }
rand = "0.10"           # 0.10.4
keyring = "4.2"         # 4.2.0
dirs = "7"              # 7.0.0
toml = "1"              # 1.2.3+spec-1.1.0
urlencoding = "2"
tauri = "2"             # 2.x 稳定线（3.0.0-alpha.6 已发布，不用）
```

| crate | 直接依赖（除 std） |
|---|---|
| `model` | serde, serde_json(feature: json 常量), thiserror, hex（图标 path 常量无需），uuid（仅 Id 生成工具函数可放 core，model 保持零运行时依赖更佳） |
| `core` | model, thiserror, serde, toml, dirs, keyring, uuid, rand（state 随机数） |
| `vault` | core, model, rusqlite, thiserror, chrono |
| `backup` | core, model, aes, cbc, md-5, sha2, hex, reqwest, tokio, thiserror, chrono（历史文件命名 yyMMddHHmmssff） |
| `git` | core, model, reqwest, tokio, serde_json, urlencoding, rand, thiserror |
| `app` | tauri, core, vault, backup, git, model, tokio, anyhow, dirs, serde（+ 前端构建由 `tauri-build`/Vite 负责） |
| `cli` | core, vault, backup, model, clap, anyhow |

前端 `ui/`（仅当决策点 1 选定 Tauri）：`vite` + `typescript`，**不建议引入 React/Vue**——46 个界面的组件量用原生 TS + 组件化函数即可承载，避免框架锁定；样式纯 CSS（Fluent 风格自定义属性 `--accent`/`--bg-1`/… 对应原 13 个主题画刷）。若团队更熟悉 React，`@fluentui/react-components`（Fluent UI v9，与 Windows 设计语言同源）是现成替代，代价是 npm 依赖面变大。

## 5.4 测试策略（规范 D6/D7 落点）

| 层 | 手段 |
|---|---|
| 字节兼容 | `testdata/` 放 C# 版真实生成的样本（明文 `.lc`、加密备份 × 2 密码、Git 评论 JSON 样本）；backup crate 做 **golden 字节测试**（解密后与样本库逐字节 diff；加密输出与 C# 版输出逐字节 diff——固定 IV 下确定性成立） |
| 合并算法 | `Merge::auto_merge` 纯函数化（输入两份实体集合，输出合并结果 + 墓碑），对四步规则各写表驱动测试（含“远端更新覆盖”“墓碑传播”“仅一端存在”边界） |
| vault | 内存 SQLite（`:memory:`）单测 CRUD/迁移/墓碑；`sql` 迁移路径用旧格式样本库回归 |
| 网络层 | `reqwest` + `mockito`（或 wiremock）打桩 REST/WebDAV；OAuth 回环回调起真实 `TcpListener` 单测 |
| 一致性 | 与 Windows 版交替操作同一 WebDAV/仓库的 e2e 场景（手工验收清单） |

---

# 6. 决策汇总

| # | 决策点 | 推荐 | 一句话理由 |
|---|---|---|---|
| 1 | GUI 框架 | **Tauri 2（2.x 稳定线）+ 原生 TS/Vite 前端**；备选 iced 0.14 | 唯一能以近零自研成本同时覆盖模糊/圆角阴影/系统色/动画的方案；Rust 保留全部核心逻辑 |
| 2 | 文件格式与加密 | **第一阶段字节级完全兼容**（SQLite 五表 + LAVCODE1/AES-256-CBC 旧算法原样实现）；`LAVCODE2`（argon2+aes-gcm）留作显式里程碑且保留旧格式读取 | 兼容成本低（~150 行加密 + rusqlite），换用户数据零迁移；安全弱点显式记录而非悄悄换格式（规范 C4） |
| 3 | 同步后端 | **reqwest(rustls) 手写三个薄客户端**（github/gitee/webdav 各 150–300 行）；分期：① 本地+文件+WebDAV → ② GitHub/Gitee → ③ Api | 协议面已核实极小，手写成本低于引入第三方 crate 的生命周期风险；OAuth 用回环回调 + 手动 token 兜底 |
| 4 | Windows Hello 替代 | **无解锁基线（忠实原版）+ keyring 4.2.0 存全部凭据**；PAM/fprintd 不做；SQLCipher 主密码单独立项（不互通） | 原版本地模式本就无解锁；Linux 标准凭据库零用户感知，还顺手修掉原版明文存 token 的问题 |
| 5 | 项目结构 | **7-crate workspace**：model / core / vault / backup / git / app（Tauri 壳）/ cli（可选），依赖方向 `app → core → {vault,backup,git} → model` | 业务核心零 GUI 依赖可复用可测；同步/异步边界清晰（vault 同步、网络层 async）；每个 crate 独立测试边界 |

# 7. 待用户决策的开放项

1. **Tauri 2 确认**：接受 WebView（WebKitGTK）依赖与双语言维护成本吗？若硬性要求纯 Rust 单语言，切 iced 0.14 并接受亚克力降级。
2. **OAuth 身份**：是否为 Linux 版注册新的 GitHub/Gitee OAuth App（回环回调必需）？还是第一阶段只做“手动粘贴 token”？
3. **格式升级意愿**：是否接受长期保持旧加密算法（MD5 KDF/固定 IV）以维持与 Windows 版互通？还是计划某时点宣布分道扬镳（启用 LAVCODE2）？
4. **本地库加密（D 方案）**：是否立项“opt-in 主密码（SQLCipher）”？该功能与 Windows 版不互通，需产品层面决策。
5. **前端技术栈细节**：原生 TS（推荐，零框架）还是 React + Fluent UI v9（现成组件，npm 面大）？
6. **包管理/分发**：AppImage + Flatpak（WebKitGTK extension）是否为目标发行版覆盖策略？是否需要 deb/rpm？

# 8. 本文件的验证状态（规范 E4）

- 本文所有 crate 版本号均于 2026-12-03 通过 crates.io API 逐一核实：GUI 四候选（tauri 3.0.0-alpha.6/2.x 稳定线、iced 0.14.0、egui 0.38.0、slint 1.19.1）、同步候选（octocrab 0.55.0、dav-xml-client 0.2.0、fast-dav-rs 0.19.0）、凭据库（keyring 4.2.0、secret-service 6.0.0）、依赖清单（reqwest 0.13.5、rusqlite 0.43.0、aes 0.9.4、cbc 0.2.1、md-5 0.11.0、sha2 0.11.3、hex 0.4.3、uuid 1.29.3、rand 0.10.4、thiserror 2.0.21、toml 1.2.3+spec-1.1.0、dirs 7.0.0）；HTools 依赖树（sqlite-net-pcl 1.8.116 等）核实自 NuGet nuspec。
- 文件格式、表结构、合并算法、OAuth 参数等事实性内容均引用自 `docs/data-model.md` / `docs/features.md`（基于源码 `a540fa7` 逐行侦察）。
- 本文**未包含任何代码**，未执行编译/测试；文中“约 150 行”“约 200–300 行”等工作量估计为估算值，非测量结果。
- 注意：RustCrypto 家族（aes/cbc/md-5/sha2）在 2025–2026 年升到新主版本，API 与早年资料中的 0.8/0.10 不同，实施时以 docs.rs 上对应版本的文档为准。
