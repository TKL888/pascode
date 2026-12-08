# Lavcode Linux（Rust 重写版）

> **项目定位**：本项目是 [Lavcode](https://github.com/hal-wang/Lavcode)（hal-wang 开发的
> 开源 UWP/WinUI 2 密码管理器，C#）的 **Linux Rust 重写**——不是官方项目，也不与其
> 共享代码。目标是在 Linux 桌面复刻 Lavcode 的核心体验（密码箱、条目管理、密码生成、
> 网盘/仓库同步），技术栈为 Rust workspace（`core`/`sync`/`gui` 三 crate）+
> Tauri 2 + Svelte 5 前端。
>
> ⚠️ **重要**：本实现使用**新加密容器格式 `LAVCODE2`**（Argon2id + AES-256-GCM），
> 与 Windows 版 Lavcode 的任何文件（明文 SQLite `.lc` 本地库、`LAVCODE1` 加密备份、
> GitHub/Gitee Issue 数据）**均不互通**。这是显式的文件，详见
> [docs/compatibility-verification.md](docs/compatibility-verification.md)。
>
> ⚠️ **安全提醒**：这是一个重写实现，尚未经过正式安全审计。**在处理真实密码之前，
> 请自行审计代码**（尤其是 `crates/core/src/crypto.rs` 与 `crates/gui/src/lib.rs`）。

## 目录

- [当前功能状态](#当前功能状态)
- [不支持或降级的功能及原因](#不支持或降级的功能及原因)
- [从源码构建和运行](#从源码构建和运行)
- [测试与验证](#测试与验证)
- [安全说明](#安全说明)
- [项目结构](#项目结构)
- [已知限制与后续方向](#已知限制与后续方向)

## 当前功能状态

对照 [docs/features.md](docs/features.md)（原版功能侦察清单）逐项标注。
图例：✅ 已实现 · 🟡 部分实现 · 🔁 以替代方案降级实现 · ❌ 未实现 · 🚫 平台无法实现

### A. 密码箱与条目核心

| # | 原版功能 | 状态 | 说明 |
|---|---|---|---|
| A1 | 首次使用向导（存储位置选择） | 🟡 | 改为“打开即用”：自动创建/自动解锁默认密码箱（keyring）；无四 Provider 选择向导，同步提供方配置在设置页；解锁页保留为手动回退 |
| A2 | 本地密码箱创建/打开 | ✅ | LAVCODE2 加密容器 + JSON 文档；默认路径自动创建/自动解锁（原版为明文 SQLite `.lc`，格式不同，见安全说明） |
| A3 | 密码条目增删改查 | ✅ | 新建/删除/编辑 ✅ 且自动落盘写回（每次变更重加密约 1s；写盘失败回滚，见已知限制） |
| A4 | 批量操作（多选/批量删除/移动） | ❌ | |
| A5 | 文件夹管理（新建/编辑/删除/拖拽换序） | 🟡 | 新建/删除 ✅（自动落盘，两步确认）；重命名/拖拽换序 ❌ |
| A6 | 键值对字段（默认键 + 自定义键） | 🟡 | 条目页键值对增删改 ✅，“账号/网址”绑定列表行 ✅；默认键池（账号/邮箱/手机号/网址/用途）自动填充未强制 |
| A7 | 备注 | ✅ | 条目页编辑备注 |
| A8 | 图标自定义（三种类型） | 🟡 | 三类型渲染 ✅（SVG path / Base64 图片 / Segoe MDL2 符号→无该字体时诚实降级为 emoji）；图标选择器 UI 为占位 |
| A9 | 密码生成器 | ✅ | OS 级 CSPRNG（rand `SysRng`）+ zxcvbn 强度评估；**优于原版**（原版用非密码学 `System.Random`），长度 8–64、四字符集、实时防抖生成 |
| A10 | 复制到剪贴板 | ✅ | `tauri-plugin-clipboard-manager`（capability 仅授 write-text）；密码/生成结果可复制 |
| A11 | 全文搜索 | ❌ | |
| A12 | 跨文件夹拖拽复制条目 | ❌ | |
| A13 | 拖拽排序（条目/文件夹） | ❌ | 列表按 `Order` 排序展示，无拖拽换序 UI |

### B. 认证与登录

| # | 原版功能 | 状态 | 说明 |
|---|---|---|---|
| B1 | Windows Hello 解锁 | 🔁 | UWP 专属 API（`KeyCredentialManager`）无法实现。替代：**全部凭据存 OS keyring**（Secret Service/KWallet，`keyring` crate）——比原版明文 JSON 设置文件更安全；无生物识别解锁；**启动自动解锁入口即基于该 keyring**（登录密码解锁） |
| B2 | GitHub OAuth 登录 | 🔁 | UWP `lavcode://` 协议激活在 Linux 不存在。现状：设置页**手动粘贴 PAT**（token 存 keyring）；OAuth 回环回调方案已论证未实现（[docs/architecture-decision.md](docs/architecture-decision.md) §3.3） |
| B3 | Gitee OAuth（含 refresh_token） | ❌ | Gitee 同步后端本身未实现 |
| B4 | 云接口（自建 Api）登录 | ❌ | Api 模式客户端未实现 |
| B5 | 自动登录/登录验证/注销 | 🟡 | 凭据经 keyring 持久化（等效自动登录）；无“登录验证”开关与注销流程 |
| B6 | 系统代理 | ❌ | 无应用内开关；reqwest 默认遵循 `http_proxy`/`no_proxy` 环境变量 |

### C. 同步与备份

| # | 原版功能 | 状态 | 说明 |
|---|---|---|---|
| C1 | GitHub 云同步 | 🔁 | **文件级 Contents API** 单文件同步（`Lavcode/sync1.lc`）；支持 **OAuth Device Flow 设备码登录**（自建 OAuth App Client ID，无需手动建 PAT）或手动 PAT；上传/下载在「云同步」对话框。原版为实体级 Issue=表/Comment=行存储，两者仓库布局**不互通**（有意决策，见 [docs/sync-backends.md](docs/sync-backends.md) §5） |
| C2 | Gitee 云同步 | ❌ | 未实现；接入方式与待核实差异点已文档化（docs/sync-backends.md §6） |
| C3 | WebDAV 备份同步 | 🟡 | 后端完整：MKCOL/PUT/GET/HEAD/DELETE + Basic Auth，预设网盘（坚果云等）只是 base_url 差别；**真实服务器 e2e 已验证**（上传/下载/冲突检测/往返一致性）。GUI 已接入「云同步」对话框的上传/下载 |
| C4 | 同步文件加密与校验 | ✅ | LAVCODE2：Argon2id KDF + AES-256-GCM 认证加密 + 头部作 AAD；**强于原版** LAVCODE1（MD5 单轮 KDF、固定 IV、CBC 无认证），但不兼容 |
| C5 | 同步策略（合并/覆盖） | 🟡 | 库层**保守冲突策略** `upload_conservative`（远端被改则拒绝自动覆盖，四象限语义）✅ + e2e 验证；原版三按钮语义中“本地覆盖云端”= 盲覆盖 ✅；**实体级 AutoMerge 四步合并 ❌**（属后续 vault crate） |
| C6 | 历史备份（History 目录） | ❌ | |
| C7 | 文件导入/导出 | 🟡 | LAVCODE2 密码箱文件创建/打开 ✅；原版 `.lc`/`LAVCODE1` 导入导出 ❌ |
| C8 | 直接打开 `.lc` 备份文件（文件关联） | ❌ | 本版无 SQLite 实体层，`.lc` 不是本版格式 |
| C9 | 多窗口 | ❌ | 单窗口（原版实际也是单窗口串行；Linux 无此限制，可作差异化功能） |

### D. 自建云服务

| # | 原版功能 | 状态 | 说明 |
|---|---|---|---|
| D1 | ASP.NET 后端对接 | ❌ | 不在本次重写范围（服务端与客户端 Api 模式均未实现） |
| D2 | 腾讯云 CloudBase 云函数对接 | ❌ | 同上 |

### E. 社区、通知与应用级功能

| # | 原版功能 | 状态 | 说明 |
|---|---|---|---|
| E1 | 反馈（GitHub Issue） | ❌ | |
| E2 | Markdown 预览 | ❌ | |
| E3 | 通知（公告） | ❌ | |
| E4 | GitHub 仓库信息/Star | ❌ | |
| E5 | 商店评分与捐赠 | 🚫/❌ | UWP 商店评分无法实现；打赏入口未实现 |
| E6 | 帮助对话框 | ❌ | |
| E7 | 新手引导（TeachingTip 队列） | ❌ | |
| E8 | 应用自动更新（商店） | 🚫/❌ | 商店更新无法实现；自更新机制未实现 |
| E9 | 主题与背景 | 🟡 | 明暗主题三态（跟随系统/浅色/深色）✅；Acrylic 以 CSS `backdrop-filter: blur()` **近似**（降级：不复刻 Windows 合成引擎）；强调色为固定亮蓝 `#1a73e8`，不跟随系统 accent |
| E10 | 自定义标题栏 | 🔁 | Tauri 默认窗口装饰，无自绘标题栏 |
| E11 | 命令行启动 | ❌ | 无参数解析 |
| E12 | 全局异常捕获 | ❌ | 无全局 panic hook（Rust 侧错误经 `Result` 上抛呈现） |
| E13 | 隐私政策/链接 | ❌ | |

## 不支持或降级的功能及原因

| 功能 | 处置 | 原因 |
|---|---|---|
| Windows Hello 解锁（B1） | 🔁 keyring 凭据库替代 | `Windows.Security.Credentials.KeyCredentialManager` 是 UWP 专属 API，无桌面等价物；且原版中它只用于“云端登录验证”，本地模式本就无解锁。Linux 标准做法是 Secret Service/KWallet，`keyring` crate 零用户感知，还顺带修复了原版明文存储 token 的问题 |
| GitHub/Gitee OAuth（B2/B3） | 🔁 手动 PAT（GitHub）/ ❌ 未实现（Gitee） | 原版走 UWP `lavcode://` 协议激活，Linux 无此机制。回环 HTTP 回调方案已论证（需注册新 OAuth App），当前以“设置页粘贴 PAT”落地；Gitee 后端整体未实现 |
| UWP Acrylic 背景（E9） | 🔁 CSS `backdrop-filter: blur()` 近似 | WinUI 2 合成引擎的 Acrylic 无法逐像素复刻；Web 技术栈以半透明 + 背景模糊近似（视觉降级，功能不受影响）。强调色未跟随系统 accent（读取 GNOME/KDE accent 属可选增强） |
| 商店评分 / 商店自动更新（E5/E8） | 🚫 无法实现 | `Windows.Services.Store` 为商店专属。替代路径（GitHub Sponsors、AppImage/Flatpak 自更新）未实现 |
| `LAVCODE1` 备份 / 明文 SQLite `.lc`（A2/C7/C8） | ❌ 不兼容（产品决策） | 原版备份格式为单轮 MD5 KDF + 固定 IV + CBC 无认证标签，弱于现代标准；本实现采用 LAVCODE2（Argon2id + AES-256-GCM）。`VaultCipher` trait 已为旧格式读取预留扩展点，但**当前无实现**；旧数据迁移需未来 vault crate + 迁移工具（见 compatibility-verification.md §7） |
| 实体级 GitHub Issue=表/Comment=行同步（C1） | 🔁 文件级 Contents API | 与 WebDAV 后端统一语义（同一 trait、同一冲突策略），LAVCODE2 备份本就是整体加密字节流，适合单文件存储；实体级模型留待“与 Windows 版互通”场景再立项 |
| 实体级 AutoMerge 四步合并（C5） | ❌ 未实现 | 合并算法属 vault crate（SQLite/实体层）职责；当前以文件级保守冲突策略护栏替代（只严不松：原版是无校验覆盖） |
| 条目/编辑落盘（A3） | 🟡 内存更新 | `save_item` 当前只更新内存；流畅保存需要 core 提供“解锁时派生一次密钥并缓存”的 API（否则每次保存重跑 Argon2id ≈1s），属架构变更，已在代码注释中声明为后续里程碑 |
| 搜索/批量操作/拖拽/文件夹管理（A4/A5/A11–A13） | ❌ 未实现 | 非本次收尾范围；数据模型（`Order`、墓碑）已为这些功能预留 |

## 从源码构建和运行

### 系统依赖

| 依赖 | 用途 | Debian/Ubuntu 参考包 |
|---|---|---|
| Rust stable（rustc ≥ 1.85，edition 2024；实测 1.100.1） | 全部 Rust crate | rustup |
| Node.js ≥ 20（实测 v26）+ npm | 前端构建（Svelte 5 + Vite） | nodejs npm |
| WebKitGTK 4.1 + libsoup-3.0 + JavaScriptCore | Tauri Linux 构建与运行 | `libwebkit2gtk-4.1-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev` |
| `pkg-config`、`build-essential`（gcc/ld） | 原生依赖探测与链接 | 同左 |
| Python 3（仅 e2e 验证脚本） | WebDAV 测试服务器 | python3 |

> 国内网络提示：仓库 `.cargo/config.toml` 已配置 RsProxy 镜像加速 crates.io
> （实测直连仅 ~1.3 KB/s）；删除该文件即回退官方源。所有依赖校验和已锁定在
> `Cargo.lock`，镜像提供相同字节内容，不影响校验。

### 构建与运行

```bash
# 1. 前端构建（产出 crates/gui/frontend/dist，Tauri 打包消费）
cd crates/gui/frontend
npm install
npm run build
cd ../../..

# 2. 运行 GUI —— 注意：Tauri 的 debug 构建固定加载 build.devUrl
#    （Vite 开发服务器 http://localhost:1420），而非内嵌 frontendDist；
#    只跑 cargo run 而不启动 dev server 会白屏报 Connection refused。
#    以下三选一：

# 2a. 开发模式（前端热更新；tauri-cli 一次性安装，之后一条命令搞定）
cargo install tauri-cli --locked
cargo tauri dev

# 2b. 不装 tauri-cli 的开发模式：手动起前端 dev server，再跑 debug 二进制
npm --prefix crates/gui/frontend run dev   # 终端 1（监听 localhost:1420）
cargo run -p lavcode-gui                   # 终端 2

# 3. 独立运行（release 构建内嵌 frontendDist，无需 dev server；需先完成第 1 步）
cargo build --release -p lavcode-gui
./target/release/lavcode-gui               # GUI 需要系统 WebKitGTK
```

首次启动无需任何配置：应用自动在 `~/.local/share/lavcode/vault.lc2` 创建默认
密码箱并直达主界面（加密密钥为一次性随机密钥，存系统凭据库，由电脑登录密码
解锁）；之后每次启动从 keyring 读密钥自动解锁。解锁页降级为回退入口（手动
路径 + 主密码，供恢复与高级场景）。同步配置在设置页（WebDAV/GitHub），凭据
存入系统 keyring（service 名 `lavcode`）。GitHub 推荐 OAuth 设备码登录（自建
OAuth App Client ID，勾选 Enable Device Flow）；多设备恢复请在设置中设置相同的
「同步密码」，远端文件用它加密。

## 测试与验证

```bash
# 静态检查与单元/打桩集成测试（e2e 测试未编排时自动跳过，不依赖外部进程）
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# WebDAV 同步端到端（本机无 Docker 依赖：编排脚本自动起一个 Python stdlib
# 实现的真实 HTTP 测试服务器，跑字节级 + 全链路两组 e2e 后清理）
bash scripts/webdav_e2e.sh

# LAVCODE2 格式兼容性双向验证（需要 Node.js；首次先装 hash-wasm：
#   cd scripts/vault-verify && npm install && cd ../../..）
bash scripts/vault-verify/run_roundtrip.sh

# 构造 LAVCODE1 规范样本（sqlite3 + openssl，供 golden 拒绝测试使用）
bash scripts/make_lavcode1_sample.sh testdata
```

验证结论（2026-12-05 实测）与**验证缺口**（无法获得真实 Lavcode 样本、
LAVCODE1/SQLite 不兼容等）如实记录在
[docs/compatibility-verification.md](docs/compatibility-verification.md)。

## 安全说明

### 加密算法与 KDF 参数（LAVCODE2 容器）

密码箱文件 = 51 字节头部 + AES-256-GCM 密文（末尾 16 字节认证标签）：

| 项 | 值 |
|---|---|
| 魔数 | `LAVCODE2`（8 字节） |
| 格式版本 | `1`（u32 LE） |
| KDF | **Argon2id**（RFC 9106 / v0x13）：内存 **192 MiB**、迭代 **t=2**、并行度 **p=4**、盐 **16 字节**（每次加密 OS CSPRNG 随机）——OWASP 交互式认证最低推荐档 |
| 派生密钥 | 32 字节（AES-256） |
| 对称加密 | **AES-256-GCM**（认证加密），nonce **12 字节**（每次加密随机） |
| AAD | 魔数到 nonce 的整个头部参与认证：KDF 参数/盐/nonce 与密文绑定，任何篡改都导致认证失败 |
| 密码校验 | 无独立校验头——错误密码表现为 GCM 认证失败（`AuthFailure`），不产生垃圾明文 |
| 解析防御 | 盐长 8..=1024、t≤64、m 64 MiB..4 GiB、p≤16 越界拒绝；截断/篡改返回结构化错误而非 panic |

明文密码箱是 **JSON 文档**（PascalCase 键名对齐原版模型，含 `LastEditTime`/
`SourceId` 特例键），仅在加解密边界以明文短暂存在，落盘/传输前整体加密。

### 与原版 Lavcode 的安全对比

| 维度 | 原版（Windows） | 本实现 |
|---|---|---|
| 本地库 | **明文 SQLite**（无库级加密） | LAVCODE2 整体加密容器（改进） |
| 备份 KDF | 单轮 MD5、无盐 | Argon2id 192 MiB/t2/p4、16B 随机盐（显著改进） |
| 备份加密 | AES-256-**CBC**、固定 IV `Lavcode,the gift`、无认证标签 | AES-256-**GCM**、随机 nonce、头部+密文认证（改进） |
| 凭据存储 | 明文 JSON 设置文件 | OS keyring（Secret Service/KWallet）+ 设置文件 0600 且不含凭据（改进） |
| 密码生成 | `System.Random`（非密码学） | OS CSPRNG（rand `SysRng`）+ zxcvbn 强度评估（改进） |

### 启动自动解锁（keyring 模式，默认入口）

- 密码箱固定位于 `~/.local/share/lavcode/vault.lc2`（XDG 数据目录）：首次启动
  自动创建，之后自动解锁直达主界面；
- 加密密钥为 OS CSPRNG 生成的一次性随机密钥（256-bit），存系统凭据库
  （keyring，service `lavcode`、user `vault-key`），**不在界面展示、不明文落盘**；
- keyring 由电脑登录密码解锁（GNOME Keyring / KWallet 的会话 keyring）：
  用户的操作只是“打开程序”；
- **安全权衡**：任何能在当前已登录会话中读取 keyring 的进程或用户都能打开密码箱
  ——安全边界是操作系统会话，而非独立记忆的主密码。需要独立秘密时使用手动解锁页
  （主密码模式）；注意 keyring 模式密码箱的密钥不可人记忆，手动模式只适合以
  主密码创建的密码箱。

### 必须知晓的限制与提醒

1. **这是重写实现，未经正式安全审计。在处理真实密码之前，请自行审计代码**——
   至少通读 `crates/core/src/crypto.rs`（容器格式与 KDF）、`crates/gui/src/lib.rs`
   （IPC 边界与敏感字段流转）与 `crates/gui/src/settings.rs`（凭据存储）。
2. **与 Windows 版不互通**：LAVCODE2 文件无法被原版 Lavcode 打开，原版
   `.lc`/`LAVCODE1` 文件也无法被本实现打开（详见 compatibility-verification.md）。
3. 主密码**不存储、不可恢复**：忘记主密码即永久丢失密码箱内容（无后门）。
4. 密码明文会短暂经过：IPC（`reveal_item_password`/`get_item`，用户主动触发）、
   系统剪贴板（复制功能，残留遵循系统剪贴板行为）。敏感字段在 Rust 侧用
   `secrecy::SecretString` 包装（`Debug` 脱敏、drop 清零），但 `String` 形态
   过 IPC 时不受清零保护。
5. 每次变更会整体重加密密码箱（Argon2id 约 1s，界面有“正在加密保存…”提示）；
   写盘失败时内存状态回滚并报错，不会静默丢失。密钥缓存加速是后续性能优化项。
6. Tauri 配置未启用 CSP（`tauri.conf.json` 的 `csp: null`）；前端为本地构建
   资源、无远程内容加载，风险有限，发布前可考虑收紧。

## 项目结构

```text
PasCode/
├── Cargo.toml                 # workspace（core/sync/gui；edition 2024）
├── .cargo/config.toml         # crates.io RsProxy 镜像（国内加速，可删）
├── crates/
│   ├── core/                  # lavcode-core：数据模型、LAVCODE2 加解密、密码生成器
│   │   ├── src/{crypto,model,generator,error}.rs
│   │   ├── tests/golden_formats.rs      # 独立工具链样本的 golden 测试
│   │   └── examples/vault_edit_roundtrip.rs  # 编辑-保存回路示例（配合 Node 验证）
│   ├── sync/                  # lavcode-sync：SyncBackend 抽象、WebDAV/GitHub 后端、
│   │   ├── src/{backend,webdav,github,conflict,error}.rs   # 保守冲突策略
│   │   └── tests/             # mockito 打桩 + e2e_webdav.rs（真实服务器）
│   └── gui/                   # lavcode-gui：Tauri 2 壳 + Svelte 5 前端
│       ├── src/{lib,main,settings}.rs   # IPC 命令、keyring 凭据存储
│       ├── frontend/          # Vite + TS + Svelte 5（5 个页面，手写 CSS）
│       └── tests/e2e_vault_webdav.rs    # 全链路 e2e（加密→同步→解密）
├── scripts/
│   ├── make_lavcode1_sample.sh        # LAVCODE1 规范样本构造（openssl）
│   ├── webdav_e2e_server.py           # 无 Docker 的 WebDAV 测试服务器
│   ├── webdav_e2e.sh                  # e2e 编排（起服务器→跑测试→清理）
│   └── vault-verify/                  # Node 独立验证脚本（hash-wasm）
├── testdata/                  # golden 样本（全部虚构数据，可安全入库）
└── docs/                      # 侦察/决策/验证文档（features、data-model、
                               # architecture-decision、sync-backends、
                               # ui-inventory、compatibility-verification）
```

依赖方向：`gui → {core, sync}`，`core` 与 `sync` 互不依赖（业务核心零网络
依赖、网络层零业务依赖）；e2e 全链路测试放在 gui（唯一的同时依赖两者的
集成点）。

## 已知限制与后续方向

**当前不能做的（重要）**：

1. 无搜索、批量操作、拖拽排序；
2. GUI 未接入同步的上传/下载（仅“测试连接”；库层能力已具备并经 e2e 验证）；
3. 与 Windows 版数据零互通（格式决策，见安全说明）；
4. 文件夹重命名未实现（需删除后重建）；
5. 无密钥缓存加速：每次变更整体重加密（约 1s）。

**后续方向**（按依赖顺序）：

1. **密钥缓存加速**：core 增加“解锁时派生一次密钥并缓存”的 API，消除每次变更
   约 1s 的重加密（保存链路已接通，此项为性能优化）；
2. **vault crate**：SQLite 实体层（五表）+ 实体级 AutoMerge + `LAVCODE1`
   `VaultCipher` 读取实现 + 旧数据迁移工具（恢复与 Windows 版的迁移路径）；
3. **GUI 功能补齐**：搜索、文件夹重命名、同步上传/下载按钮（呈现原版
   三按钮语义 + 冲突时的用户选择）；
4. **GitHub/Gitee OAuth 回环回调**、Gitee 后端、历史备份、系统代理开关。
# pascode
# pascode
# pascode
# pascode
