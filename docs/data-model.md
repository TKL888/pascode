# Lavcode 数据模型

> 侦察对象：`github.com/hal-wang/Lavcode`（克隆于 `/tmp/lavcode-origin`，提交 `a540fa7`）。
> 本文从 C# 模型类与实体类中还原密码箱的完整数据结构：文件格式、字段定义、关系、加密参数、第三方库。

## 1. 存储后端总览

| 后端 | 载体 | 是否加密 | 序列化 |
|---|---|---|---|
| `Sqlite`（本地） | SQLite 文件 `.lc` | ❌ 明文 | SQLite 表 |
| `Sqlite` + 备份 | `.lc` 文件整体加密后存储（本地文件 / WebDAV） | ✅ AES-256-CBC（MD5 派生密钥、固定 IV） | 头部 + 密文 |
| `GitHub` / `Gitee` | 私有仓库 `LavcodeStorage` 的 Issues + Comments | ❌（依赖私有仓库可见性） | JSON（Newtonsoft，PascalCase） |
| `Api`（自建） | REST 服务（SQL Server / CloudBase） | ❌（传输依赖 HTTPS） | JSON（camelCase） |

四种后端互不互通（首次使用页文案：“你可以随时修改存储位置，但以上各存储位置数据不互通”）。
所有后端共用同一组领域模型：`Lavcode.Model`（`FolderModel` / `PasswordModel` / `KeyValuePairModel` / `IconModel` / `Provider` / `StorageType` / `IconType`）。

---

## 2. 本地密码箱（`.lc` 文件）

### 2.1 文件与路径

| 项 | 值 | 来源 |
|---|---|---|
| 扩展名 | `.lc` | `CommonConstant.SqliteFileExtension` |
| 本地库 | `ApplicationData/Local/localDb1.lc` | `SqliteFileService.SqliteFileName` |
| 远端（WebDAV） | `{davBase}/Lavcode/sync1.lc` | `SqliteSyncConstant.RemoteRootFolder/RemoteFileName` |
| 历史备份 | `Local/History/{yyMMddHHmmssff}`（无扩展名） | `BaseSyncHelper.ReplaceDbFile` |
| 打开文件工作副本 | `Temporary/FileLaunch/{yyMMddHHmmss}` | `FileSyncHelper.LoadFromFile` |
| 同步临时区 | `Temporary/Sync/`：`eTemp`（加密）、`uetemp`（解密）、`tempLocal`（本地拷贝） | `SqliteSyncConstant` |
| 数据库引擎 | **无加密** 的 SQLite（`new SQLiteConnection(path)`，无任何 PRAGMA key） | `Lavcode.Service.Sqlite/ConService.cs` |
| ORM | `sqlite-net-pcl 1.8.116`（经 HTools 1.6.16 传递依赖）；API：`SQLiteConnection`、`Table<T>()`、`RunInTransaction`、`TableChanged` 事件 | csproj / nuspec |

建库 = `ConService.Connect` 时 `CreateTables()` 五张表（`CreateTable<T>` 幂等）；连接时先执行 `TryUpdateKvpId()` 迁移（见 2.5）。

### 2.2 表结构（5 张表）

字段类型由 `sqlite-net` 按 C# 属性与 `[MaxLength]` 注解生成 DDL（`[Column]` 改列名）。

#### `Folder`（文件夹）— `FolderEntity`
| 列 | SQL 类型 | 约束 | 说明 |
|---|---|---|---|
| `Id` | text | PK | Guid 字符串 |
| `Name` | varchar(100) | — | 文件夹名（UI 校验非空；SQLite 不强制长度） |
| `Order` | integer | — | 显示顺序（拖拽排序后逐条回写 0..n-1） |
| `LastEditTime` | datetime (TEXT) | — | 最近编辑时间（C# 属性 `UpdatedAt`，`[Column("LastEditTime")]`）；写入用 `DateTime.Now`（本地时间，无时区） |

#### `Password`（密码条目）— `PasswordEntity`
| 列 | SQL 类型 | 约束 | 说明 |
|---|---|---|---|
| `Id` | text | PK | Guid 字符串 |
| `FolderId` | text | — | → `Folder.Id`（无外键约束，应用级维护） |
| `Title` | varchar(100) | — | 标题（UI 占位“请输入标题”；空时列表显示“无标题”） |
| `Value` | varchar(100) | — | **密码值**（明文） |
| `Remark` | varchar(500) | — | 备注（UI `MaxLength=100000`；SQLite 不强制） |
| `Order` | integer | — | 夹内顺序 |
| `LastEditTime` | datetime | — | 同 Folder |

#### `Icon`（图标，1:1 附属）— `IconEntity`
| 列 | SQL 类型 | 约束 | 说明 |
|---|---|---|---|
| `Id` | text | PK | **= 所属 Folder.Id 或 Password.Id**（同一主键，1:1 关联方式） |
| `IconType` | integer | — | 枚举：1=`SegoeMDL2`，2=`Img`，3=`Path` |
| `Value` | varchar(10485760) | — | 图标内容（见 2.3 三种格式；上限 10MB 的注解值） |

#### `KeyValuePair`（字段，N:1 附属）— `KeyValuePairEntity`
| 列 | SQL 类型 | 约束 | 说明 |
|---|---|---|---|
| `Id` | varchar | PK | Guid 字符串（每次保存 KVP 重新生成） |
| `SourceId` | varchar | — | → `Password.Id`（C# 属性 `PasswordId`，`[Column("SourceId")]`） |
| `Key` | varchar(100) | — | 字段名（默认池：账号/邮箱/手机号/网址/用途 + 自定义） |
| `Value` | varchar(1000) | — | 字段值（UI `MaxLength=40000`；SQLite 不强制） |

> 注：`Id`/`SourceId`/`Key`/`Value` 的列定义为**迁移 SQL 原文**（`ConService.TryUpdateKvpId` 中硬编码的 `CREATE TABLE [KeyValuePair]`，`COLLATE BINARY`）。

#### `DelectedItem`（删除墓碑，同步用）— `DelectedEntity`
| 列 | SQL 类型 | 约束 | 说明 |
|---|---|---|---|
| `Id` | text | PK | 被删条目的原 Id |
| `StorageType` | integer | — | 1=`Folder`，2=`Password` |

语义：SQLite 模式删除条目/文件夹时写入墓碑（`record=true`），合并时墓碑传播（“删除曾经删除过的记录，合并后都不会存在”）。**墓碑表不清理**（`DeleteDeletedItems` 已注释掉）。Git/Api 模式无墓碑（直接删远端行）。

### 2.3 图标数据（Icon.Value 三种格式）

| IconType | Value 内容 | 示例 |
|---|---|---|
| `1` SegoeMDL2 | 单个 Unicode 字符（Segoe MDL2 Assets 码位，如 U+E700–E8F2，`IconSource` 提供约 400 个） | `"🁀"`（单字符） |
| `2` Img | 图片二进制（jpg/jpeg/png/bmp/ico）的 **Base64** 字符串 | `"iVBORw0KGgo..."` |
| `3` Path | SVG path 数据（`d` 属性内容，viewBox 约定 1024×1024 为主） | `"M571.3 703.6c3.9-53.1..."` |

默认图标（`IconModel.GetDefault`，均为 `Path` 类型）：
- 密码默认 `DefaultPasswordIcon`：锁形 path（`M571.3 703.6c3.9-53.1-10.1-105.9...`，长约 800 字符）
- 文件夹默认 `DefaultFolderIcon`：文件夹形 path（`M510.4 243.2c8 27.2...`）
- `IconModel.IsDefault` 判定：`Id==default && IconType==Path && Value∈{两个默认值}`

### 2.4 关系与 ID 策略

```
Folder (1) ──< Password (N)          [Password.FolderId → Folder.Id]
Folder (1) ──── Icon (1)             [Icon.Id = Folder.Id，同主键 1:1]
Password (1) ─── Icon (1)            [Icon.Id = Password.Id，同主键 1:1]
Password (1) ──< KeyValuePair (N)    [KeyValuePair.SourceId → Password.Id]
(任意)   (1) ─── DelectedItem (墓碑) [DelectedItem.Id = 被删条目 Id + StorageType 区分]
```

- **ID**：全部 `Guid.NewGuid().ToString()`（字符串存储）；Icon 不拥有独立 Id，**复用宿主条目 Id**（新建时 `password.Icon.Id = passwordEntity.Id`）。
- **排序**：`Order` 为 int，新增取“同夹最大 Order + 1”（`Order==0` 时触发）；拖拽排序 = 按当前可见顺序批量 `UpdateOrder 0..n-1`。
- **时间戳**：`DateTime.Now` 本地时间写库；合并比较用 `UpdatedAt <=`（本地时区一致才可靠，跨时区设备合并有偏差风险）。
- **删除**：级联删除（Password 删时连带 Icon、KVP；Folder 删时连带夹内所有 Password 的 Icon/KVP + 写墓碑）；应用级实现，无 SQLite 外键 ON DELETE。
- **一致性**：写操作用 `RunInTransaction`；SQLite 库本身无加密、无 WAL 显式设置（引擎默认）。

### 2.5 模式迁移（`TryUpdateKvpId`）

历史版本的 `KeyValuePair` 表主键为 `integer`（`Id integer`）。连接时 `pragma table_info('KeyValuePair')` 探测：列数≠4 抛异常；`Id` 列为 `integer` 则：`BeforeKeyValuePairEntity` 读旧表 → drop 重建为上表 varchar 结构 → 新 `Id = 旧Id + SourceId + 序号`（避免合并冲突）。

---

## 3. 备份/同步文件格式（加密 `.lc`）

整体布局（`BaseSyncHelper` + `SqliteSyncConstant` + `Validator`）：

```
偏移 0                偏移 8                  偏移 72
┌──────────────────────┬──────────────────────────┬─────────────────────┐
│ "LAVCODE1"（8 字节） │ SHA256(MD5(pwd)).ToX2()  │  AES-256-CBC 密文    │
│  魔数                │  大写 hex，64 字节        │  （整个明文 SQLite）  │
└──────────────────────┴──────────────────────────┴─────────────────────┘
   文件头长度 = 72 字节（SyncFileHeaderLength = 8 + 64）
```

| 参数 | 值 | 来源 |
|---|---|---|
| 魔数 | `LAVCODE1` | `SqliteSyncConstant.SyncFileHeader` |
| 校验码 | `SHA256(UTF8(MD5(用户密码).ToX2().ToUpper()))` 大写 hex | `Validator.IsPasswordTrue/IsMd5PasswordTrue` |
| **KDF** | **无标准 KDF**：`key = MD5(UTF8(用户密码)).ToX2().ToUpper()`（32 字符 hex → 32 字节密钥，无盐、无迭代） | `BaseSyncHelper.Password` |
| 对称算法 | **AES-256-CBC**（`Aes.Create()` + 32 字节 Key；`CryptoStream` 即 CBC），**PKCS7** 填充 | `Crypto/Aes.cs`（`PaddingMode.PKCS7` 默认参数） |
| IV | **固定** 16 字节 = `UTF8("Lavcode,the gift")` | `SqliteSyncConstant.AesIv` |
| 密码长度 | 6–32 字符（UI 强制校验；6 字符密码 MD5 后仍是 32 字节密钥） | `Validator.xaml.cs` |
| 解密校验 | ① 文件头正则 `^LAVCODE1[0-9A-F]{64}$`（否则“未能正确解析文件”）② 头内 SHA 与输入密码比对（失败“密码错误”） | `BaseSyncHelper.DecryptFile` |
| 记忆 | 密码设置后存 `SettingHelper.SyncFilePassword`，再次同步自动验证（`IsAutoVerified` → “密码正确，自动打开”） | `SettingHelper` |

> 安全评注：MD5 单轮派生 + 固定 IV + CBC 无完整性校验，属弱方案（帮助文案称“AES256 加密”）。Rust 重建若要兼容读取旧文件，需按上表实现；若允许格式升级，建议 Argon2id/scrypt + AES-GCM/XChaCha20-Poly1305 + 随机 IV（需保留旧格式读取分支）。

### 3.1 合并算法（`Merge.AutoMerge`，仅 Sqlite 模式）

以本地库为最终结果，四步：
1. **墓碑合并**：`DelectedItem` 取并集写入本地；对每个墓碑 Id（按 StorageType）在**本地与远端**都执行物理删除（`record=false`，不再二次记墓碑）。
2. **更新**：本地与远端都存在的 Folder/Password，`远端.UpdatedAt > 本地.UpdatedAt` 时用远端覆盖本地（含 Icon 与 KVP，`UpdatePassword(..., false, false)`）。
3. **新增**：仅远端存在的 Folder 加入本地；仅远端存在的 Password（且其 Folder 存在于本地）加入。
4. 合并完成后：本地库写回、重新加密上传/覆盖文件、本地旧库进 `History/`。

### 3.2 覆盖策略

- 云端/文件 → 本地：下载解密后**整库替换**（`ReplaceDbFile`，旧库进 History），随后重连并广播 `OnDbRecovered` 消息刷新 UI。
- 本地 → 云端/文件：本地库 → 加密 → `PUT`/保存，**不替换本地**。

---

## 4. GitHub / Gitee 存储格式

（`Lavcode.Service.BaseGit`，GitHub 用 Octokit 13.0.0，Gitee 用 REST v5；两者数据布局一致）

- **仓库**：私有仓库 `LavcodeStorage`（不存在则自动创建，描述“Lavcode 存储密码的仓库，请勿手动修改”，`has_issues=true`）。
- **表 → Issue**：4 个 Issue，标题即表名：`Folder`、`Password`、`Icon`、`KeyValuePair`（连接时缺失则创建）。
- **行 → Comment**：每行 = 1 条评论，Body = 实体 JSON（`JsonConvert.SerializeObject`，Newtonsoft **默认**序列化：PascalCase 属性名、`DateTime` 为 ISO 8601 round-trip 格式、枚举为整数；仅 `[JsonProperty]` 改名的字段除外：`UpdatedAt→"LastEditTime"`、`PasswordId→"SourceId"`）。
- 评论 JSON 示例（Password 行）：
  ```json
  {"Id":"...","FolderId":"...","Title":"...","Value":"...","Remark":"...","Order":3,"LastEditTime":"2026-12-03T10:20:30.1234567+08:00"}
  ```
  Icon 行：`{"Id":"<宿主Id>","IconType":3,"Value":"M571.3 ..."}`；KVP 行：`{"Id":"...","SourceId":"<密码Id>","Key":"账号","Value":"..."}`
- **读取**：Issues 分页 20/页拉全量 → 每表 Comments 分页 20/页拉全量 → 内存装配（`GetPasswords` 按 FolderId/Order 排序 + 联装 Icon/KVP）。
- **写**：Upsert = 按 `Id` 相等找评论 → 有则 `PATCH` 更新 Body，无则 `POST` 创建；删除 = 删对应评论（**无墓碑**，跨设备删除不传播，依赖各自最后编辑时间）。
- **风险**：
  - GitHub 评论正文上限 **65535 字节**：`Icon.Value` 若为 Base64 图片（上限 10MB）必然超限 → 图片图标在 Git 模式实际不可用（与 UI 提示“不建议使用图片”一致）；KVP `Value` 超 ~64KB 同样失败。
  - 每次 CRUD 是逐行 HTTP 调用（批量保存 = N 次请求），慢且占配额。
  - 无并发冲突处理（两人同时编辑：后写覆盖，按评论 Id 精确更新）。

---

## 5. 自建 Api 存储格式

客户端（`Lavcode.Service.Api`）↔ 服务（`Lavcode.Asp` EF Core + SQL Server，或 `lavcode-node` CloudBase）：

- **鉴权**：`GET {base}/auth?password=Base64(UTF8(密码))` → `{ "token": "<JWT>" }`（`AuthTokenService`，`ValidAudience="hal-wang"`）；后续请求头 `Authorization: Bearer {token}` + `platform: uwp` + `version: x.y.z`；`HEAD /auth` 验证 token 有效性。
- **端点**（客户端实际调用路径）：
  | 操作 | 请求 |
  |---|---|
  | 密码列表 | `GET password?folderId=` |
  | 新建密码 | `POST password`，Body = `CreatePasswordDto { folderId, title, value, remark, icon{iconType,value}, keyValuePairs[{key,value}] }`（服务端生成 Id/Order/时间戳） |
  | 更新密码 | `PUT password/:passwordId`，Body = `UpdatePasswordDto { folderId, title, value, remark, order, icon?, keyValuePairs? }` |
  | 删除密码 | `DELETE password/:passwordId` |
  | 文件夹 | `GET/POST/PATCH/DELETE folder`（同构，`CreateFolderDto`/`UpdateFolderDto`） |
- **JSON**：服务端 `AddNewtonsoftJson(CamelCasePropertyNamesContractResolver, ReferenceLoopHandling.Ignore)` → **camelCase**；响应 `GetPasswordDto` 含完整 `icon` 与 `keyValuePairs`，由客户端 `ToModel()` 装配。
- 实体与 SQLite 版同构（`Lavcode.Asp/Entities/*`），数据库为 SQL Server（`Z.EntityFramework.Extensions.EFCore 6.14.4` 提供扩展查询）。
- **风险**：登录密码 Base64 走 query string（明文，仅靠 HTTPS）；`ServerCertificateCustomValidationCallback` 恒真（客户端**跳过 TLS 证书校验**，自部署自签证书可用，但存在 MITM 风险）。

---

## 6. 第三方加密 / 序列化 / 存储库清单（库名 + 版本）

### 客户端（`Lavcode.Uwp.csproj` 直接引用 + HTools 传递依赖）
| 库 | 版本 | 用途 |
|---|---|---|
| HTools | 1.6.16 | 作者自研工具库：设置存储（`SettingConfigBase`）、`MessageHelper`/`LoadingHelper`/`PopupHelper`、`TitleBarHelper`/`CommandLauncher`/`GitHubHelper`、`ExitHandler`、`NetLoadingHelper` 等 |
| ↳ sqlite-net-pcl | 1.8.116 | SQLite ORM（经 HTools 传递）——`.lc` 库引擎 |
| ↳ Newtonsoft.Json | 13.0.1 | JSON 序列化（Git 行、拖拽、反馈 Body 等；经 HTools/Octokit 传递） |
| ↳ OneOf | 3.0.205 | 轻量 tagged union（Issue 编号 `OneOf<int,string>`、GuideHandler 队列） |
| ↳ Microsoft.UI.Xaml（WinUI 2） | 2.7.0 | TabView/TeachingTip/DataGrid 等控件 |
| ↳ SharpDX.Direct2D1 | 4.2.0 | 绘图（经 HTools 传递） |
| Microsoft.Extensions.DependencyInjection | 6.0.0 | DI 容器 |
| Microsoft.NETCore.UniversalWindowsPlatform | 6.2.14 | UWP 支持包 |
| Microsoft.Services.Store.Engagement | 10.1901.28001 | 商店内评分 |
| Microsoft.Toolkit.Uwp.UI.Behaviors / DataGrid / Media | 7.1.2 | 行为（DataTriggerBehavior 等）、DataGrid（历史备份）、阴影/裁剪特效 |
| Microsoft.Xaml.Behaviors.Uwp.Managed | 2.0.1 | Interactivity（Interaction/TriggerBehavior） |
| Octokit | 13.0.0 | GitHub REST 客户端（同步 + 反馈 + 公告 + 仓库信息） |
| System.Interactive.Async | 6.0.1 | LINQ to Task |
| DeepCloner | 0.10.4 | 深克隆（模型 `DeepClone` 未用之，模型自带手写 DeepClone；供 HTools 等使用） |
| 系统加密 API | Windows 内置 | `System.Security.Cryptography`：MD5、SHA256、AES（`Aes.Create()`）——**无第三方加密库** |

### 后端 `Lavcode.Asp`（ASP.NET Core 6）
| 库 | 版本 | 用途 |
|---|---|---|
| Microsoft.EntityFrameworkCore / .SqlServer | 6.0.8 | ORM + SQL Server 提供程序 |
| Microsoft.AspNetCore.Authentication.JwtBearer | 6.0.8 | JWT 鉴权 |
| IdentityModel | 6.0.0 | JWT 令牌处理 |
| Microsoft.AspNetCore.Mvc.NewtonsoftJson | 6.0.8 | Newtonsoft JSON 选项（camelCase） |
| Z.EntityFramework.Extensions.EFCore | 6.14.4 | EF Core 扩展查询 |
| Serilog / Serilog.AspNetCore | 2.11.0 / 6.0.1 | 日志 |
| Swashbuckle.AspNetCore | 6.2.3 | Swagger |
| LogDashboard | 1.4.8 | 日志面板 |

### 云函数 `lavcode-node`（CloudBase）
| 库 | 版本 | 用途 |
|---|---|---|
| @cloudbase/node-sdk | 2.10.0 | 腾讯云 CloudBase（数据库/鉴权） |
| @halsp/core、router、lambda、jwt、filter、pipe、inject、validator、swagger、logger、env | ^1.1.1 | 作者自研 Serverless 框架 |
| typescript | ^5.0.4 | 语言 |

---

## 7. Rust 重建兼容性核对清单

1. **读旧 `.lc` 库**：标准 SQLite 文件，无自定义头；5 张表、列名/类型按 §2.2（`LastEditTime`、`SourceId` 两个特例列名）；`DateTime` 以 TEXT 存储（sqlite-net 默认格式 `yyyy-MM-dd HH:mm:ss.FFFFFFF` 风格，解析时做宽松兼容）。
2. **读旧备份文件**：§3 布局；`LAVCODE1` + 64 位大写 hex 校验头；AES-256-CBC/PKCS7，key=MD5 hex 大写，IV=`"Lavcode,the gift"`；密码校验=SHA256(MD5(pwd)) 比对。
3. **Git 仓库读取**：`LavcodeStorage` 私有仓库 4 个 Issue 按标题定位，评论 Body 为 PascalCase JSON（`LastEditTime`/`SourceId` 键名、`IconType` 整数、ISO 8601 时间）。
4. **合并语义**：§3.1 四步（墓碑并集删除 → 新者胜更新 → 新增 → 回写）；墓碑只存在于 SQLite 库。
5. **图标**：三类型（字符/ Base64 图 / SVG path），默认两枚 path 需原样内置（§2.3 已给出开头，完整值见 `IconModel.cs`）；SVG path 在 1024×1024 视图盒渲染。
6. **默认字段**：`账号/邮箱/手机号/网址/用途`，新条目默认生成 3 行空值键值对。
7. **拖拽数据格式**（如需互操作）：文本 `"Lavcode_P" + JSON(PasswordModel[])`。
8. **已知弱安全设计**（重建时修正或兼容保留需明确决策）：本地库明文、备份弱 KDF/固定 IV、密码生成器非 CSPRNG、Api 模式跳过 TLS 校验、Gitee token 走 query。
