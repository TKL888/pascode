# Rust 审查报告：PasCode workspace（收尾阶段任务 3）

> 日期：2026-12-05。审查范围：整个 workspace（`lavcode-core` / `lavcode-sync` /
> `lavcode-gui`），含本次交付新增的 e2e 测试、golden 测试与 example。
> 审查依据：《AI Rust 工程开发规范 V1.1》（A 节硬约束 / E 节交付审计）与
> rust-review 技能规则集。
> 角色假设：`core`/`sync` 按**库**标准审查（公开 API 设计规则从严），
> `gui` 按**应用**标准审查（简单性规则）。edition 2024，rustc 1.100.1。

## 总体结论

代码质量高：**未发现 Must fix 级缺陷**（无内存安全问题、无可达 panic、无
unsound trait 实现、无凭据明文落盘）。非测试代码中的 `unwrap`/`expect` 全部
是带明确理由的程序不变量依赖（规范 A2 允许）或应用入口的不可恢复失败。
需要修复的问题集中在**安全加固**（CSP、常数时间比较）与**不可信输入路径的
健壮性打磨**，见下文。

## 工具验证结果（全部实际执行，2026-12-05）

| 命令 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | 首次失败（本次交付新增的 3 个文件不符合 rustfmt）→ `cargo fmt --all` 修复后**通过** |
| `cargo clippy --workspace --all-targets -- -D warnings` | **通过**（0 警告；fmt 修复后对 core 复核仍通过） |
| `cargo test --workspace` | **65 个测试全部通过**（core 单元 29 + golden 4 + sync 打桩 15 + sync e2e 5 + gui e2e 2 + doc 0） |
| `bash scripts/webdav_e2e.sh`（真实 HTTP 服务器） | **通过**（sync 字节级 5/5 + gui 全链路 2/2） |
| `bash scripts/vault-verify/run_roundtrip.sh`（格式双向验证） | **通过**（详见 docs/compatibility-verification.md） |

注：`cargo test --workspace` 在 e2e 环境变量未设置时自动跳过真实服务器用例
（打印跳过说明），因此 CI/本地无服务器时依然全绿；e2e 由编排脚本显式驱动。

## Must fix

无。逐项核对过规范 A 节：

- **A3 unsafe**：全 workspace 零 `unsafe`、零 `unsafe impl Send/Sync`、零
  `transmute`（grep 证实）。
- **A2 panic 路径**：非测试代码零 `panic!`/`unreachable!`/`todo!`；外部输入
  （密码箱文件字节、HTTP 响应、设置 JSON）的全部解析路径返回结构化错误，
  并有截断/篡改/越界参数的专项单元测试（crypto.rs 8 个）与 golden 测试覆盖。
- **trait 契约**：`PartialEq` 手写实现（SecretString 字段）与 `Eq` 缺席一致
  （Vault/PasswordItem/KeyValuePair 只 derive/impl PartialEq，不进
  BTreeMap/HashMap 键位），无派生不一致问题；`RemoteVersion` 的
  `PartialEq`/`Eq`/`Hash` 由 derive 一致生成。
- **锁安全（A5）**：GUI 的 `Mutex<VaultState>` 无跨 `.await` 持锁
  （`open_vault`/`create_vault` 在 `spawn_blocking` 完成后才 `lock_state`）；
  中毒锁按错误返回（`lock_state`），未用 `into_inner` 吞掉。
- **析构/取消**：无自定义 Drop；sync 层 Future 均 `Send`（async_trait 默认），
  无 select! 取消场景。

## Should fix

### 1. Tauri 未启用 CSP（`crates/gui/tauri.conf.json:25`）

**规则**：Tauri 安全指南（纵深防御）；密码管理器应假定前端会渲染不可信输入。
**问题**：`"csp": null` 显式禁用了 Content-Security-Policy。前端
`IconCtl.svelte` 会把**密码箱文件内**的图标值渲染为 `<img src="data:...">`
（IconType::Img）与 SVG path（IconType::Path）——打开一个恶意构造的密码箱
文件就是不可信输入进入 DOM 的场景。当前 Svelte 转义 + 纯本地构建资源使实际
风险有限，但对密码管理器而言 CSP 是廉价的纵深防御。
**修复**（发布前验证 dev/build 两种模式无回归；Vite 产物无内联脚本，样式若
含内联需保留 `'unsafe-inline'` 于 style-src）：

```json
"csp": "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'; object-src 'none'; base-uri 'self'"
```

### 2. SecretString 相等比较非常数时间（`crates/core/src/model.rs:240`、`270`）

**规则**：CWE-208（Observable Timing Discrepancy）；secrecy crate 的设计意图。
**问题**：手写的 `PartialEq` 用 `==` 比较 `expose_secret()` 出的 `&str`
（提前退出）。本项目的比较都发生在进程内本地逻辑（测试断言、同步等价检查），
计时侧信道攻击面极小；但作为密码管理器，对密码值使用常数时间比较更符合
secrecy 的威胁模型，成本几乎为零。
**修复**（`subtle` 是 secrecy 的既有传递依赖，显式加入 workspace 依赖即可）：

```rust
use subtle::ConstantTimeEq as _;
// KeyValuePair::eq / PasswordItem::eq 内：
self.value.expose_secret().as_bytes()
    .ct_eq(other.value.expose_secret().as_bytes())
    .unwrap_u8()
    == 1
```

## Consider

### 3. 不可信输入解析路径上的 5 处 `expect`（`crates/core/src/crypto.rs:134,145,157,162,176`）

`EncryptedVault::decode` 用 `.expect("take(N) 已保证长度为 N")` 把 `take()`
的 `&[u8]` 转固定数组。不变量真实成立（`take` 先检查剩余长度）且理由已注明
（规范 A2 允许“依赖程序不变量 + 明确原因”），**不是缺陷**；但这是处理任意
文件字节的入口，用辅助函数可以把“证明不变量”变成“编译器保证”：

```rust
fn take_array<const N: usize>(bytes: &[u8], off: &mut usize) -> Result<[u8; N]> {
    let s = take(bytes, off, N)?;
    Ok(s.try_into().expect("take 已保证长度"))  // 或进一步用 slice::try_into + 显式 Err
}
```

（若要求零 expect，可让 `take_array` 在长度不符时返回 `MalformedHeader` 而
非 panic——把不变量检查留在运行时分支里。）

### 4. `Method::from_bytes(b"MKCOL").expect(...)`（`crates/sync/src/webdav.rs:72`）

编译期常量 token，注释已说明不可能失败。**可接受**；如想消除，可提为
`fn mkcol() -> Method` 配 `// 不变量：b"MKCOL" 是合法方法 token` 的单次
expect + `std::sync::OnceLock`，但收益甚微，维持现状合理。

### 5. 错误上下文携带服务端响应体摘要（`crates/sync/src/github.rs:235,245`）

`SyncError::HttpStatus.context` 含响应体前 200 字符（`summarize` 截断）。
本项目的同步载荷是 LAVCODE2 **密文**，即使服务端回显请求内容也不是明文；
GitHub/WebDAV 错误体通常是通用消息。低风险，保留（对定位故障有价值）。
注意 `resp.text().await.unwrap_or_default()` 在体读取失败时降级为空串——
错误路径上的合理降级，不掩盖主错误。

### 6. `to_json` 的明文中间形态（`crates/core/src/model.rs:20-25,363`）

secrecy 0.10 刻意不给 `SecretString` 实现 `Serialize`，本项目用
`serialize_secret_string` 重新放开——安全边界是“JSON 只在加密容器内短暂
存在，落盘/传输前整体加密”（注释与 lib.rs 约定已声明）。**设计决策成立**，
但 `Vault::to_json` 是 pub API，误用（直接落盘明文）无编译期阻挡。建议：
doc 注释加显著警告，或改名为 `to_json_unencrypted` 之类的自警示名称。

### 7. 远程路径未做百分号编码（`crates/sync/src/backend.rs:79-81`）

`normalized_remote_path` 拒绝空路径与 `..`（路径穿越防护到位），但其余字符
原样拼入 URL，注释要求“调用方保证 URL-safe”。原版固定路径
`Lavcode/sync1.lc` 满足；含空格/中文的路径会产生畸形 URL（reqwest 报错，
不会静默出错）。建议把约定升级为校验：拒绝非 URL-safe 字符并返回
`InvalidConfig`，把调用方契约变成代码保证。

### 8. 凭据经 IPC/内存的明文 String 形态（`crates/gui/src/settings.rs:157-163`、`lib.rs:433-446`）

keyring `get_password()` 返回 `String`（crate API 如此，无法要求零化）；
`save_settings` 的 `webdav_password`/`github_token` 以明文 `String` 过 Tauri
IPC（IPC 本身是 JSON 序列化，改用 SecretString 参数不改变线上形态）。
均为平台固有约束，README 安全说明已如实披露。凭据**存储**侧无问题：
keyring + settings.json 0600 且不含凭据 + 前端零持久化（无
localStorage/sessionStorage，grep 证实）。

### 9. 应用入口 `expect`（`crates/gui/src/lib.rs:489`）

`run()` 的 `.expect("Tauri 应用启动失败")`：窗口/资源初始化失败属不可恢复
错误，带明确消息的 panic 是应用入口的惯常做法。**可接受**。

## 敏感数据泄露专项审计（任务 3 明确要求）

| 泄露面 | 结论 |
|---|---|
| **日志** | 项目无日志框架依赖（无 tracing/log），非测试代码零 `println!/eprintln!/dbg!`（grep 证实；仅 example 输出不含敏感值的摘要 JSON）。**无日志泄露面** |
| **panic 消息** | 非测试代码零 `panic!`；`expect` 消息仅含不变量说明与文件路径，无敏感值；测试 panic 输出的是虚构测试数据 |
| **Debug 输出** | 密码值/键值对值均 `SecretString` 包装，Debug 脱敏；有专项测试 `secrets_are_redacted_in_debug`（通过）。`WebDavConfig`/`GithubConfig` 派生 Debug 但密码/token 字段是 SecretString，同样脱敏 |
| **错误消息** | `InvalidMagic` 仅含文件前 8 字节（魔数，非敏感）；`AuthFailure` 不含任何内容；`VaultParse` 仅含 serde_json 位置信息（不回显输入，且只在解密成功后调用）；`SyncError` 见 Consider #5 |
| **IPC 边界** | 列表行（`ItemSummaryDto`）不含密码明文，仅 `has_password` 布尔；键值对值在详情页明文过 IPC 是**有意的产品决策**（注释声明）；密码明文仅在用户主动 `reveal_item_password`/复制时过 IPC |
| **落盘** | 密码箱 = LAVCODE2 整体加密；设置文件 0600 且不含凭据；凭据在系统 keyring；前端零持久化。golden/样本数据全部虚构 |
| **剪贴板** | 复制功能会把明文写入系统剪贴板（产品功能，同原版）；残留遵循系统剪贴板行为，README 已披露 |

## 值得保持的做法（What's already good）

- **密码生成器**（`generator.rs:138-154,194-197`）：OS CSPRNG + 拒绝采样消除
  模偏差 + Fisher–Yates 均匀洗牌 + “每字符集至少一次”约束，且有
  `random_source_is_os_csprng` 类型级测试锁定随机源——显著优于原版
  `System.Random`。
- **加密容器防御深度**（`crypto.rs`）：头部整体作 GCM AAD（KDF 参数/盐/nonce
  与密文绑定）、盐长与 t/m/p 越界拒绝（防恶意文件资源耗尽）、截断/篡改/错
  密码全部结构化错误 + 专项测试。
- **凭据分层**（`settings.rs`）：keyring 存敏感凭据、设置文件 0600 无凭据、
  keyring 错误如实上抛不静默降级明文——对原版明文 JSON 的明确安全改进。
- **并发卫生**（`gui/lib.rs`）：Argon2id CPU 密集操作走 `spawn_blocking`、
  锁不跨 await、中毒锁按错误返回——规范 A5/A2 的正面样板。
- **冲突策略双层测试**：`upload_conservative` 四象限既有内存 fake 单元测试
  （conflict.rs），又有真实服务器 e2e（e2e_webdav.rs / e2e_vault_webdav.rs），
  TOCTOU 窗口在文档中如实声明（只严不松）。
- **golden 测试的独立性**：样本由项目外工具链构造（sqlite3/openssl/Node
  hash-wasm），Rust 读外部实现产出的文件 + Node 读 Rust 产出的文件，双向
  避免“同一实现自证”。
- **零 `unsafe`、零 `#[allow]` 抑制**、错误类型全部 thiserror 语义化并携带
  上下文（规范 A3/A4 的干净记录）。

## Lint 配置说明

项目未设 `[lints]` 表，当前以 `clippy -- -D warnings`（默认 lint 集）作为
门禁且全绿。按规范 A4“不要求无理由开启 pedantic”，不建议默认加严；若未来
想机器化捕获本报告 Consider 级的机械问题（如 `clippy::expect_used`、
`clippy::unwrap_used` 属 pedantic 组），可考虑引入
[BeautifulRust](https://github.com/morganlinton/BeautifulRust) 的 lints 配置
作为**独立 CI 步骤**（非 `-D warnings` 门禁），本次审查中它至少能自动标出
#3/#4 两处 expect 供人工复核。

## 修复优先级汇总

| 优先级 | 项 | 位置 |
|---|---|---|
| Should（发布前） | #1 启用 CSP | tauri.conf.json |
| Should（近期） | #2 常数时间比较 | model.rs |
| Consider（择机） | #3–#9 | 见各节 |
