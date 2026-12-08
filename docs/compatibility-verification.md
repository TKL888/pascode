# Lavcode 文件格式兼容性验证报告

> 日期：2026-12-05。对应任务：收尾阶段的“文件格式兼容性验证”。
> 验证对象：`lavcode-core` 的 LAVCODE2 密码箱容器与 JSON 数据模型
> （`crates/core/src/crypto.rs` / `model.rs`），以及对旧格式文件的拒绝行为。
> 规范依据：《AI Rust 工程开发规范》D6（功能一致性验证）、E4（不虚构验证结果）、
> C4（数据格式兼容需显式评估与声明）。

## 1. 结论摘要

| 结论 | 状态 |
|---|---|
| LAVCODE2 容器：Rust 实现与公开规范**双向一致**（Rust 写 → Node 独立读回；Node 写 → Rust 独立读取） | ✅ 已验证通过 |
| LAVCODE2 密码箱：编辑 → 保存 → 独立脚本读回，**数据结构无损坏**（差异恰好为预期编辑） | ✅ 已验证通过 |
| LAVCODE1（原版 Windows 加密备份）：**不兼容**（产品决策），Rust 版结构化拒绝（`InvalidMagic`，无 panic） | ✅ 拒绝行为已验证；**读取能力未实现** |
| 明文 SQLite `.lc`（原版本地库）：**不支持**（Rust 版密码箱是 LAVCODE2+JSON，无 SQLite 实体层），结构化拒绝 | ✅ 拒绝行为已验证；**支持能力未实现** |
| 与真实 Lavcode（Windows 版）的字节级互操作 | ❌ **未验证——无法获得真实样本**（见 §2） |

## 2. 为什么没有真实 Lavcode 样本（验证缺口声明）

任务要求“从 Lavcode 的 Releases 或文档中获取示例密码箱文件，或在 Windows 上
创建最小密码箱”。三条路径在本环境均不可行，如实记录：

1. **无 Windows/UWP 环境**：Lavcode 是 UWP（WinUI 2）应用，只能在 Windows 上
   运行；本验证机为 Linux，无法运行原版生成真实备份文件。
2. **上游不附带样本**：Lavcode 仓库与 Releases 分发的是应用包（.appx/.msixbundle），
   不含示例密码箱；用户密码箱均为私有数据，无公开样本可下载。
3. **github.com 本机不可达**（验证当日 `git ls-remote` 超时）：无法重新克隆原版
   源码（原侦察克隆 `/tmp/lavcode-origin` 已不存在）逐字节核对加密常量。本次
   LAVCODE1 样本构造依据 `docs/data-model.md` §3 的规范记录（其自身侦察自原版
   提交 `a540fa7`）。**若该记录与原版实际实现有出入，构造的样本也会随之失真**
   ——但此风险只影响“LAVCODE1 拒绝测试”的样本真实性，不影响 LAVCODE2 的
   双向验证结论（LAVCODE2 规范完全由本仓库定义）。

因此，按任务要求：**真实 Lavcode 密码箱的打开验证无法完成，此缺口以本文档为准**。
下文所有“样本”均为按规范文档构造的等价样本，构造工具链（sqlite3 + openssl +
Node/hash-wasm）与本项目的 Rust 代码零重叠，避免“同一实现自证”。

## 3. 样本构造方法（可复现）

| 样本 | 工具链 | 生成方式 |
|---|---|---|
| `testdata/lavcode1_plain_db.lc` | sqlite3 CLI | 按 `data-model.md` §2.2 重建五表 DDL（Folder/Password/Icon/KeyValuePair/DelectedItem）+ 虚构示例数据；时间戳用 sqlite-net 默认 TEXT 风格 |
| `testdata/lavcode1_backup_sample.lc` | openssl CLI | LAVCODE1 规范：`LAVCODE1` 魔数 + `SHA256(UTF8(MD5(pwd)大写hex))` 大写 hex 头 + AES-256-CBC/PKCS7（key = MD5 大写 hex 字符串的 ASCII 字节，IV = `Lavcode,the gift`）；脚本自检“头部格式 + 解密回路逐字节一致” |
| `testdata/lavcode2_node_sample.lc2` | Node 26 + hash-wasm 4.x + node:crypto | LAVCODE2 规范：51 字节头部（魔数+版本+盐+KDF 参数+nonce，整体作 GCM AAD）+ Argon2id(192MiB/t2/p4) 派生 32 字节密钥 + AES-256-GCM；内容为固定虚构密码箱 |

生成脚本：`scripts/make_lavcode1_sample.sh`、`scripts/vault-verify/create_lavcode2.mjs`。

## 4. 验证项与结果（2026-12-05 实际执行）

编排入口：`scripts/vault-verify/run_roundtrip.sh`（Rust 侧与 Node 侧交叉验证）。

| # | 验证项 | 方法 | 结果 |
|---|---|---|---|
| 1 | Rust 侧完整回路：构造密码箱（2 文件夹/3 条目/键值对/墓碑）→ `encrypt_vault` 落盘 v1 → `decrypt_vault` 读回 → 编辑（改 1 密码、增 1 条目、增 1 墓碑、touch）→ 保存 v2 | `crates/core/examples/vault_edit_roundtrip.rs` | ✅ v1=5002B、v2=6137B，读回自检通过 |
| 2 | **独立解密读回 v1/v2**：Node（hash-wasm Argon2id + node:crypto AES-256-GCM，与 Rust 的 argon2/aes-gcm crate 为不同实现）解密 + 结构校验（PascalCase 键名、`LastEditTime`/`SourceId` 特例键、枚举为整数 1..3/1..2、RFC3339 时间戳、字段完备性、无旧键名残留） | `scripts/vault-verify/verify_lavcode2.mjs` | ✅ 两版本均 PASS |
| 3 | **编辑后数据结构无损坏**：`--compare` 断言 v1→v2 差异**恰好**为 1 处密码变更 + 1 个新增条目 + 1 个新增墓碑，其余字段逐字段一致（JSON 规范化比较） | 同上 | ✅ PASS |
| 4 | **Node → Rust 方向**：Node 独立创建的 LAVCODE2 golden 文件被 Rust `decrypt_vault` 正确解密，内容与脚本写入的固定值逐项一致（含 SecretString 字段、图标、墓碑） | `crates/core/tests/golden_formats.rs::node_made_lavcode2_decrypts_to_expected_content` | ✅ 通过 |
| 5 | LAVCODE1 加密备份样本 → Rust 版拒绝 | 同上 `lavcode1_backup_is_gracefully_rejected` | ✅ `Err(InvalidMagic(b"LAVCODE1"))`，无 panic |
| 6 | 明文 SQLite `.lc` → Rust 版拒绝 | 同上 `plain_sqlite_lc_is_gracefully_rejected` | ✅ `Err(InvalidMagic)`，无 panic |
| 7 | 错误密码读 golden 文件 | 同上 `node_made_lavcode2_wrong_password_is_auth_failure` | ✅ `Err(AuthFailure)`（GCM 认证拒绝，不产生垃圾明文） |
| 8 | 篡改/截断/参数越界健壮性 | `crates/core/src/crypto.rs` 既有单元测试（8 个） | ✅ 基线 `cargo test` 全绿时一并通过 |

## 5. 兼容性结论（现状，如实陈述）

1. **LAVCODE2（本仓库格式）**：序列化/解析与公开规范双向一致，编辑-保存-读回
   无数据损坏。任何按 `crypto.rs` 模块文档实现的第三方代码都应能读写本格式
   （已用 Node 实现实证一个方向对）。
2. **LAVCODE1（原版备份格式）**：**不互通，且无读取计划内的实现**。这是产品
   决策（`crypto.rs` 模块文档与 `lib.rs` 均声明“按产品决策采用更强算法”）：
   原版格式为单轮 MD5 派生 + 固定 IV + AES-CBC 无认证标签，弱于现代标准。
   `VaultCipher` trait 已为旧格式读取预留扩展点（实现一个 MD5+AES-CBC 密码器
   注入 `decrypt_vault_with` 即可，公共 API 不变），但**当前不存在**该实现。
3. **明文 SQLite `.lc`（原版本地库）**：**不支持**。原版“本地密码箱”是明文
   SQLite 五表数据库；本项目的密码箱是 LAVCODE2 加密容器 + JSON 文档，没有
   SQLite 实体层（无 rusqlite 依赖、无五表 CRUD、无 `TryUpdateKvpId` 迁移、
   无实体级 AutoMerge）。用户从 Windows 版迁移数据只能靠手工重建或未来的
   导入工具（见 §7）。
4. **Git 模式（Issue=表/Comment=行）**：未实现实体级模型；`lavcode-sync` 的
   GitHub 后端是文件级 Contents API 语义（`docs/sync-backends.md` §5），与原版
   仓库布局不互通。

## 6. 架构文档与实现的偏离（如实记录）

`docs/architecture-decision.md` §2.4 的原推荐是“**第一阶段：选项 A，字节级完全
兼容**（LAVCODE1 + SQLite 五表原样实现），LAVCODE2 留作显式里程碑且保留旧格式
读取”。实际实现选择了 LAVCODE2-only（依据其后的产品决策）。该文档未随之更新。
本项目按现状声明：**Linux Rust 版的密码箱文件与 Windows 版 Lavcode 的任何文件
（`.lc` 本地库、LAVCODE1 备份、Git 仓库数据）均不互通**。`README.md` 的
“已知限制”与此一致。若未来要恢复互通，路径见 §7。

## 7. 验证缺口清单（未验证 / 未实现事项）

| 缺口 | 影响 | 建议路径 |
|---|---|---|
| 无真实 Lavcode 样本做过任何互操作测试 | “能否打开用户的旧密码箱”完全未验证 | 获得一台 Windows 机器 + 原版 Lavcode 后，用其生成 LAVCODE1 备份与 `.lc` 库各一份，替换本目录的构造样本重跑 golden 测试 |
| LAVCODE1 读取未实现 | 旧备份文件无法导入 | 实现 `VaultCipher` 的 MD5+AES-CBC 变体（规范已在 `data-model.md` §3 完整记录，约 100–150 行） |
| SQLite 实体层未实现 | 旧 `.lc` 库无法导入；实体级 AutoMerge 无从谈起 | 立项 vault crate（rusqlite 五表 + 迁移 + Merge），并提供“LAVCODE1/SQLite → LAVCODE2”一次性迁移工具 |
| GUI 无落盘写回 | `save_item` 仅内存更新（代码注释已声明），重启后编辑丢失 | core 提供“解锁时派生一次密钥并缓存”的 API 后接通保存链路（GUI 侧注释已记录该架构变更） |
| LAVCODE1 样本常量未经原版源码核对 | 拒绝测试的样本可能与真实旧文件有细节差异 | github.com 可达后克隆 `a540fa7` 核对 `SqliteSyncConstant.cs`/`BaseSyncHelper.cs`/`Aes.cs`/`Validator.xaml.cs` |

## 8. 复现步骤

```bash
# 1. 构造 LAVCODE1 规范样本（sqlite3 + openssl，自检头部与解密回路）
bash scripts/make_lavcode1_sample.sh testdata

# 2. 安装 Node 验证依赖（hash-wasm，仅此一个包）
cd scripts/vault-verify && npm install && cd ../..

# 3. 端到端：Rust 编辑-保存回路 + Node 独立读回/比较 + 双向 golden 测试
bash scripts/vault-verify/run_roundtrip.sh

# 4. 仅跑格式 golden 测试（样本已存在时）
cargo test -p lavcode-core --test golden_formats
```

## 9. 安全注记

- 所有样本数据均为虚构（密码 `lavcode-test-2026`、示例条目），不含任何真实凭据；
  样本可安全提交进仓库。
- 验证脚本的任何输出都不打印密码/键值对明文（摘要仅含计数、标题、键名）。
- 本验证**不能**证明本项目加密实现“安全”——只能证明“与规范一致”。加密算法
  选择的弱点分析（以及“处理真实密码前请自行审计”的提醒）见 `README.md` 安全说明。
