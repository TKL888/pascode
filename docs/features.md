# Lavcode 功能清单

> 侦察对象：`github.com/hal-wang/Lavcode`（克隆于 `/tmp/lavcode-origin`，提交 `a540fa7`）。
> Lavcode 是一个 UWP（WinUI 2）密码管理器，源码主体为 C#，另有 ASP.NET 后端与 TS 云函数。
> 每个功能标注：**实现位置**（文件 + 关键类/方法）、**UWP/Windows 专有 API**、**Linux 可行性**（✅ 可直接实现 / 🔁 需要替代方案 / ❌ 无法直接实现）。

## 0. 总体架构

- **存储后端抽象**：`Lavcode.IService/IConService.cs`（`IConService.Connect(object args)` / `Refresh()`），四种实现由 `Lavcode.Model/Provider.cs` 枚举选择：
  | Provider | 实现类 | 存储介质 |
  |---|---|---|
  | `Sqlite` | `Lavcode.Service.Sqlite/ConService.cs` | 本地 SQLite 文件（`.lc`） |
  | `GitHub` | `Lavcode.Service.GitHub/GitHubConService.cs`（继承 `BaseGit/BaseGitConService.cs`） | GitHub 私有仓库的 Issues + Comments |
  | `Gitee` | `Lavcode.Service.Gitee/GiteeConService.cs`（继承 BaseGit） | Gitee 私有仓库的 Issues + Comments |
  | `Api` | `Lavcode.Service.Api/ConService.cs` | 自建 REST 接口（`Lavcode.Asp` 或 `lavcode-node`） |
- 业务服务（`IFolderService` / `IPasswordService`）对 SQLite 有完整实现；Git/Api 后端在客户端侧同样复用 `FolderService`/`PasswordService` 的内存/远端映射逻辑（BaseGit 用 Issue=表、Comment=行）。
- 应用入口：`Lavcode.Uwp/App.xaml.cs`（`OnLaunched` / `OnFileActivated` / `OnActivated`）。
- 全局设置：`Lavcode.Uwp/Helpers/SettingHelper.cs`（基于 `HTools.SettingConfigBase` 的 JSON 设置）。
- 依赖注入：`Lavcode.Uwp/ServiceProvider.cs`（`Microsoft.Extensions.DependencyInjection`）。

---

## A. 密码箱与条目核心

### A1. 首次使用向导（存储位置选择）
- **实现**：`Modules/FirstUse/FirstUsePage.xaml(.cs)` + `ProviderSelectButton.xaml(.cs)`。四张大卡片按钮（GitHub / Gitee / Sqlite / Api），各带矢量图标与说明文字；底部勾选“已阅读并同意 隐私政策”（`PpCheckBox`，未勾选弹出 TeachingTip 阻止）。选择后写 `SettingHelper.Provider` 并跳转 `AuthPage`。
- **UWP API**：`Launcher.LaunchUriAsync`（打开隐私政策页）。
- **Linux**：✅ 纯 UI 逻辑，直接实现。

### A2. 本地密码箱创建 / 打开（Sqlite 模式）
- **实现**：`Lavcode.Service.Sqlite/ConService.cs` → `Connect(args.FilePath)`：`new SQLiteConnection(filePath)` + `CreateTables()`（Folder/Password/Icon/KeyValuePair/DelectedItem 五表）+ `TryUpdateKvpId()`（旧版 KeyValuePair 表整数主键 → 字符串主键的迁移）。入口 `Lavcode.Service.Sqlite/SqliteHelper.cs::OpenAsync`。
- 本地库文件：`Modules/SqliteSync/SqliteFileService.cs` → `LocalFolder/localDb1.lc`（扩展名常量 `CommonConstant.SqliteFileExtension = ".lc"`）。
- 新建箱 = 首次连接时自动建表，无显式“创建密码箱”对话框（首次进入即自动创建空库）。
- **UWP API**：`ApplicationData.Current.LocalFolder`（沙盒路径）。
- **Linux**：✅ 直接用 `rusqlite`/`sqlx` 打开任意路径 SQLite 文件即可。

### A3. 密码条目增删改查
- **实现**：
  - 服务层 `Lavcode.Service.Sqlite/PasswordService.cs`：`AddPassword`（事务内写 Password + Icon + KeyValuePairs；Id=Guid；Order 自动递增；重复 Id 抛“不能重复添加”）、`DeletePassword`（级联删 Icon/KVP，默认写 DelectedItem 墓碑）、`UpdatePassword`（事务；KVP 先删后插）、`GetPasswords(folderId)` / `GetPasswords()`（按 FolderId、Order 排序，联查 Icon 与 KVP）。
  - 界面 `Modules/PasswordCore/PasswordDetail.xaml(.cs)` + `PasswordDetailViewModel.cs`：标题/密码/键值对/备注编辑，只读/编辑双态（`EditCommand`/`CancelEditCommand`/`HandleSave`，基于 `_oldPassword` 深比较回滚），密码显隐切换（`OnPasswordVisibleChange`），删除（`DeleteCommand`，二次确认）。
- **UWP API**：无专有（逻辑 + XAML）。
- **Linux**：✅ 直接实现。

### A4. 批量操作（多选 / 全选 / 批量删除 / 批量移动）
- **实现**：`PasswordList.xaml.cs`（`SelectionChanged` 同步 `VM.SelectedItems`、`CB_OnSelectAll`）+ `PasswordListCommandBar.xaml(.cs)`（“+”按钮 ↔ 全选/移动/删除 切换，带缩放动画）+ `PasswordListViewModel.OnDeleteItems`（逐项确认删除）/ `OnMoveTo`（打开 `PasswordMoveToDialog`）。
- **UWP API**：ListView 多选模式。
- **Linux**：✅ 直接实现。

### A5. 文件夹管理（新建 / 编辑 / 删除 / 拖拽换序）
- **实现**：
  - 服务层 `Lavcode.Service.Sqlite/FolderService.cs`：`AddFolder`（事务：Folder + Icon）、`DeleteFolder`（级联删该夹下密码的 Icon/KVP，写 Folder + 各 Password 墓碑）、`UpdateFolder`、`GetFolders`。
  - 界面 `Modules/PasswordCore/FolderList.xaml(.cs)`（WinUI `TabView` 标签页，`CanDragTabs` 拖拽排序 → `Sort()` 逐条回写 Order；右键菜单 添加/编辑/删除）、`FolderEditDialog.xaml(.cs)`（名称 + 图标，空名校验；删除确认文案“确认删除{名称}及其中所有密码项？该操作不可恢复！”）。
  - `FolderListViewModel.cs`：选中项持久化到 `SettingHelper.SelectedFolderId`，通过 `StrongReferenceMessenger`（"FolderSelected"）通知列表刷新。
- **UWP API**：WinUI 2 `TabView` 拖拽。
- **Linux**：✅ 直接实现（标签条 + 拖拽）。

### A6. 键值对字段（默认字段 + 自定义键）
- **实现**：`KeyValuePairEntity`（`SourceId`=PasswordId）；`PasswordDetailViewModel._defaultKeys = ["账号","邮箱","手机号","网址","用途"]`（`GetDefaultKey()` 依次取未用默认键；`SetDefaultKeyValuePairs()` 新建条目默认 3 行）；键选择 `MenuFlyout`（5 个默认键 + 自定义 + 删除，自定义打开 `PasswordKeyValuePairCustomDialog`，提示“长度尽力短”）；键列宽度按最长键文本测量（隐藏 `CalcTextBlock` + `SetKeysLength`）。
- **Linux**：✅ 直接实现。

### A7. 备注
- **实现**：`PasswordEntity.Remark`（`MaxLength(500)` 注解，SQLite 实际不强制长度）；`PasswordDetail.xaml` 多行 TextBox（UI `MaxLength=100000`，AcceptsReturn）+ 复制按钮。
- **Linux**：✅ 直接实现。

### A8. 图标自定义（三种类型）
- **实现**：
  - 模型 `Lavcode.Model/IconModel.cs` + `IconType.cs`：`SegoeMDL2=1`（Value=单字符 Glyph）、`Img=2`（Value=Base64 图片）、`Path=3`（Value=SVG path 数据）；`GetDefault(StorageType)` 内置两套 Path 默认图标（`DefaultPasswordIcon` 锁形 / `DefaultFolderIcon` 文件夹形）。
  - 选择器 `Modules/PasswordCore/IconCtl/IconSelecter.xaml(.cs)`（100×100 圆形按钮 → Flyout：选择图片 FileOpenPicker[.jpg/.jpeg/.png/.bmp/.ico] / 路径图 / Segoe MDL2 符号网格 `IconSource`（约 400 个 U+E700 区段码位，分页加载），提示“建议使用路径图或下方图标”“不建议使用图片，会严重影响备份速度”）。
  - 路径图录入 `SetPathIcon.xaml(.cs)`：粘贴 SVG 文本 → `ImgHelper.PathMarkupToGeometry` 实时圆形预览；帮助链接 `https://lavcode.hal.wang/usage/svgicon`；内置新手引导（`SvgTaught`）。
  - 渲染 `IconControl.xaml` + `IconControlViewModel.cs`：按 IconType 三选一显示 Image / 符号字符 / Path。
- **UWP API**：`FileOpenPicker`（选图片）。
- **Linux**：✅ 直接实现（图片→Base64、SVG path 直接支持、符号字体换本地字体或内置 SVG 集）。

### A9. 密码生成器
- **实现**：`Modules/PasswordCore/PasswordGenerator.xaml(.cs)` + `PasswordGeneratorViewModel.cs`：长度 Slider（4–32，默认 16）、四类字符集 CheckBox（小写/大写/数字默认开，特殊字符默认关；特殊字符集 `` `~!@#$%^&*()_+-={}|[]\:";'?,./ ``）、`GeneratePassword()` 用 `System.Random`（非密码学安全）+ 按类均衡的字符池；以 TeachingTip 形式挂在密码行的“生成”按钮上（`PasswordDetail` 内嵌，`PasswordChanged` 回写条目），提示“该操作将覆盖现有密码”。
- **UWP API**：无。
- **Linux**：✅ 直接实现（建议换 CSPRNG）。

### A10. 复制到剪贴板
- **实现**：`PasswordDetailViewModel.CopyStr(key, value, button)`：`DataPackage.SetText` + `Clipboard.SetContent`，成功后 sticky 提示“已复制 {key}\n受限于UWP，请在关闭软件前粘贴”。入口：密码（`CopyPswd`）、备注（`CopyRemark`）、每个键值对（`CopyKeyValue`）。
- **UWP API**：`Windows.ApplicationModel.DataTransfer.Clipboard`（UWP 限制：进程挂起后剪贴板内容失效，故提示“关闭软件前粘贴”）。
- **Linux**：✅ 直接实现（`arboard` 等；无挂起限制，提示语可去掉）。

### A11. 全文搜索
- **实现**：`Modules/Search/SearchBar.xaml(.cs)`（输入 + Find/Cancel/Refresh 按钮，Enter 触发）→ `StrongReferenceMessenger`（"Search"）→ `PasswordListViewModel.Search`：在 `GetPasswords()` 全库上过滤 `Title/Remark/Value/KeyValuePairs(Key|Value)` 的 `Contains` 子串匹配；搜索打开时 FolderList 隐藏（`ShellPage.IsSearchOpen`）。
- **UWP API**：无。
- **Linux**：✅ 直接实现（可升级为 SQL LIKE / FTS）。

### A12. 跨文件夹拖拽复制条目
- **实现**：`PasswordList.xaml.cs::PasswordListView_DragItemsStarting`：拖出数据 = `"Lavcode_P" + JSON(PasswordModel[])`（`CommonConstant.DragPasswordHeader`）；`DropItems`（VM）解析后改 `FolderId` 逐个 `AddPassword`（复制而非移动，提示“正在复制”；需先选中目标文件夹，否则警告“请先选择一个文件夹”）。
- **UWP API**：`Windows.ApplicationModel.DataTransfer`（DataPackage/StandardDataFormats.Text）。
- **Linux**：✅ 直接实现（自定义 MIME 或内部事件）。

### A13. 拖拽排序（条目 / 文件夹）
- **实现**：`PasswordList.xaml`（`CanReorderItems`，`DragItemsCompleted` → `VM.Sort()` 按可见顺序回写 Order）、`FolderList`（`TabDragCompleted` → `Sort()`）。
- **Linux**：✅ 直接实现。

---

## B. 认证与登录

### B1. Windows Hello 解锁
- **实现**：`Modules/Auth/AuthViewModel.cs::WindowsHelloAuth()`：`KeyCredentialManager.IsSupportedAsync()` → `RequestCreateAsync(ApplicationName, ReplaceExisting)`（首次会触发系统生物识别/PIN 验证，之后复用凭据）。`ShouldAuthWindowsHello` 条件：已初始化 + 当前 Provider 曾有 token + 设置 `IsAuthOpen`（“登录验证”开关，按 Provider 分别存储 `Is{Provider}AuthOpen`）。不支持时显示 `WindowsHelloDisabled` 控件（提示开启 人脸/指纹/PIN，Win10/Win11 两套截图参考，`IsWin11` 按 `Build >= 22000` 判断；重试按钮）。条件编译开关 `#if WITHOUT_HELLO` 可整段剔除。
- **UWP API**：`Windows.Security.Credentials.KeyCredentialManager`（UWP 专属，无桌面等价物）。
- **Linux**：🔁 无法直接实现。替代：本机凭据加密（keyfile / OS keyring 如 Secret Service / TPM 2.0 如 `tpm2-tss`），或直接去掉生物识别，改为“首次打开需手动确认”。

### B2. GitHub OAuth 登录
- **实现**：`Modules/Auth/OAuthLoginDialog.xaml(.cs)`：`Launcher.LaunchUriAsync` 打开 `https://github.com/login/oauth/authorize`（client_id=`f3f682dda48d939fba2c`，scope=`repo read:user`，redirect_uri=`https://tool.hal.wang/v3/oauth/notify/github?protocol=lavcode&...`，state=随机12位）。回调链：远端通知页 → `lavcode://` 协议激活 → `App.OnActivated`（`ActivationKind.Protocol`，解析 `provider=github`）→ `StrongReferenceMessenger` 发消息 → 对话框取 token 存 `SettingHelper.GitHubToken`。等待期间显示“正在等待浏览器返回”对话框。
- **UWP API**：`Windows.System.Launcher`、协议激活（manifest 中注册的 `lavcode://` protocol）、`OnActivated`。
- **Linux**：🔁 需要替代方案（Linux 无此类协议激活）：标准做法为本地回环 HTTP 服务器（`http://127.0.0.1:port/callback`）承接 OAuth 回调，或直接 device code flow。

### B3. Gitee OAuth 登录（含 refresh_token 刷新）
- **实现**：同上对话框（Gitee 分支：`https://gitee.com/oauth/authorize`，client_id=`ab5b...`）；`RefreshGiteeToken()`：`POST https://gitee.com/oauth/token`（`grant_type=refresh_token`）刷新 access_token，`GiteeRefreeToken` 持久化 refresh_token。已登录时静默刷新。
- **UWP API**：同 B2（协议激活）。
- **Linux**：🔁 同 B2 的回环回调替代。

### B4. 云接口（自建 Api）登录
- **实现**：`Modules/Auth/ApiLoginDialog.xaml(.cs)`：输入接口地址 + 密码 → `Service.Api.ConService.CreateTemp().Login(Password)`（`GET {api}/auth?password=Base64(密码)` 换 JWT token）→ 存 `ApiUrl`/`ApiToken`；下次登录先 `VerifyToken`（`HEAD {api}/auth`）失败再弹框。帮助 TeachingTip 说明“一键部署腾讯云 Serverless”并链接 `https://lavcode.hal.wang/usage/api.html`。
- **UWP API**：无（纯 HTTP）。
- **Linux**：✅ 直接实现。

### B5. 自动登录 / 登录验证 / 注销 / 清除登录信息
- **实现**：`AuthPage.xaml.cs::AuthPage_Loaded`：`IsAutoLogin`（默认 true）时自动 `TryLogin()`（有 token 则静默通过，无 token 走对应登录流程）；设置页 `SettingSplitView.xaml`（`HTools SettingSplitView`）：开关“启动时自动登录”“登录验证”（`IsAuthOpen`）、“系统代理”（`UseProxy`，提示“如果 GitHub 或 Gitee 无法联网，请尝试打开或关闭此选项”）、“切换存储类型”（跳 FirstUsePage）、“清除登录信息”（按 Provider 删 token，确认文案“该操作只会清除当前已登录信息，但不会删除任何用户数据”）、“注销登录”（清 token + `IsFirstInited=false`，返回 AuthPage）、“反馈/帮助/隐私政策/支持一下（评分浮层）”。
- **Linux**：✅ 直接实现。

### B6. 系统代理
- **实现**：`IConService.SetProxy(Func<bool>)` 注入；GitHub（`HttpClientHandler.UseProxy`）、Gitee（`HttpClientHandler.UseProxy`）、Api（`HttpClientHandler.UseProxy`）三个客户端在每次请求时读取；Sqlite 模式无网络。
- **Linux**：✅ 直接实现（reqwest 系统代理 / `ALL_PROXY`）。

---

## C. 同步与备份

### C1. GitHub 云同步（Issue/Comment 存储）
- **实现**：`Lavcode.Service.GitHub/GitHubConService.cs`（Octokit 13.0.0）。`Connect`：`GetUserLogin` → `GetRepository`（找不到则自动创建私有仓库 `LavcodeStorage`，描述“Lavcode 存储密码的仓库，请勿手动修改”，开 Issues）→ 拉全部 Issues（分页 20）确保 4 张“表”Issue 存在：`Folder`/`Password`/`Icon`/`KeyValuePair` → 每张表拉全部 Comments 反序列化为实体。CRUD = Issue Comment 的 create/update/delete（`BaseGitConService.UpsertComment/CreateComment/DeleteComment/GetComments`）。
- **UWP API**：无（HTTPS）。
- **Linux**：✅ 直接实现（`octocrab`/reqwest；注意 GitHub 私有仓库对评论正文的 65535 字节上限，见 data-model.md 风险提示）。

### C2. Gitee 云同步
- **实现**：`Lavcode.Service.Gitee/GiteeConService.cs`：直接 `https://gitee.com/api/v5/` REST（token 作 query 参数，5s 超时），逻辑与 GitHub 版一一对应（Issue=表、Comment=行），自动创建私有仓库 `LavcodeStorage`。
- **Linux**：✅ 直接实现。

### C3. WebDAV 备份同步
- **实现**：`Modules/SqliteSync/SyncHelper/DavSyncHelper.cs`：远端 `{baseUrl}/Lavcode/sync1.lc`（`SqliteSyncConstant`）；`Init()` 用 `MKCOL` 创建远端目录以验证凭据；`GetFile()` = `GET` 下载 → 解密；`SetFile()` = 加密 → `PUT` 上传（128KB 分块）。预设网盘（`CloudItems`）：坚果云 `https://dav.jianguoyun.com/dav`、Box、Yandex、4Shared、其他（自定义 URL，`LoginViewModel` 校验 Uri 合法性，文案“WebDAV地址格式不正确”）。账号/密码存 `SettingHelper.DavAccount/DavPassword`，配置界面 `View/LoginDialog.xaml`（网盘类型 ComboBox + 网址 + 账号 + 密码 + 帮助 TeachingTip“可使用什么网盘/如何获取账号/使用费用”）。
- **UWP API**：无（`WebRequest`/HttpWebRequest MKCOL/GET/PUT）。
- **Linux**：✅ 直接实现（reqwest 支持 MKCOL/PROPFIND 等 DAV 方法）。

### C4. 同步文件加密与校验
- **实现**：`Modules/SqliteSync/SyncHelper/BaseSyncHelper.cs`（加解密）、`View/Validator.xaml(.cs)`（密码对话框）、`Crypto/Aes.cs`、`SqliteSyncConstant.cs`。
  - **KDF**：无标准 KDF。`Password = MD5(UTF8(用户密码)).ToX2().ToUpper()`（32 字符 hex）。
  - **AES**：`Aes.Create()` 设 Key=32 字节（→ **AES-256**）、IV=固定 16 字节 `UTF8("Lavcode,the gift")`、PKCS7 填充（`CryptoStream`，即 AES-CBC）。
  - **文件头**：`"LAVCODE1"` + `SHA256(MD5(密码)).ToX2().ToUpper()`（64 hex）= 72 字节；解密时正则 `^LAVCODE1[0-9A-F]{64}$` 校验 + 头内 SHA 比对验证密码（`Validator.IsPasswordTrue`）。
  - **密码规则**：6–32 字符（`Validator` UI 校验，文案“密码长度在 6-32 之间”）；设置一次后自动验证（`IsAutoVerified`，提示“密码正确，自动打开”）。
  - 帮助文案（SyncDialog 引导）：“备份介质需要您使用密码加密。支持多窗口打开备份介质，并进行编辑和保存”。
- **Linux**：✅ 直接实现（`aes` crate CBC + `md-5` + `sha2`，注意兼容其“非标准”KDF 与固定 IV）。

### C5. 同步策略（合并 / 覆盖）
- **实现**：`Modules/SqliteSync/ViewModel/SyncViewModel.cs` + `View/SyncDialog.xaml`（“备份与恢复”对话框，左右两栏：网盘备份 3 按钮 / 文件备份 3 按钮）。
  - **合并**（`Merge.AutoMerge()`，`Modules/SqliteSync/Merge.cs`）四步：① 合并双方 DelectedItem 墓碑并删除对应条目（“删除曾经删除过的记录”）；② 双方都存在的按 `UpdatedAt` 较新者覆盖（“根据最后编辑日期，选择较晚的作为最终结果”）；③ 仅一方存在的添加到结果（“找到二者不同时存在的文件夹或密码，添加至最终结果”）；④ 合并后写回本地并重新上传（“本地先前的内容会备份至历史记录”）。
  - **云端覆盖本地**（`HandleRemoteToLocal`/`HandleFileToLocal`）：下载/取文件 → 直接 `ReplaceDbFile` 覆盖。
  - **本地覆盖云端**（`HandleLocalToRemote`）：本地库 → 加密 → 上传。
  - 合并规则以 TeachingTip 展示（`MergeRulesTeachingTip`，4 条规则原文见 ui-inventory.md）。
- **Linux**：✅ 直接实现。

### C6. 历史备份
- **实现**：`BaseSyncHelper.ReplaceDbFile`：每次同步前把当前本地库复制到 `LocalFolder/History/{yyMMddHHmmssff}`；`View/HistoryDialog.xaml`（DataGrid：备份时间/文件夹数量/密码数量/文件大小(KB)/导出/删除，`SyncHistoryViewModel` 统计历史库内容）；提示“仅记录本地\n不记录 云端 和 导出文件”。
- **UWP API**：`ApplicationData.Current.LocalFolder`。
- **Linux**：✅ 直接实现。

### C7. 文件导入 / 导出
- **实现**：`Modules/SqliteSync/SyncHelper/FileSyncHelper.cs`：`GetFile()` = `FileOpenPicker`（过滤 `.lc`，起始位 PicturesLibrary）→ `DecryptFile`；`SetFile()` = `EncryptFile` → `FileSavePicker`（默认名“Lavcode备份”，起始位 Desktop）→ 覆盖所选文件（`CopyAndReplaceAsync`）。入口即 C5 对话框的“文件导入覆盖/与文件合并/导出为文件”。
- **UWP API**：`Windows.Storage.Pickers.FileOpenPicker/FileSavePicker`。
- **Linux**：✅ 直接实现（原生文件对话框，无沙盒限制）。

### C8. 直接打开 `.lc` 备份文件（文件关联）
- **实现**：`App.OnFileActivated`：收到 `.lc` 文件 → 注册 Sqlite ConService → `SqliteFileService.OpenedFile` → `Frame.Navigate(ShellPage, file)`。`View/SyncFileHandler.xaml(.cs)`：把打开的文件解密复制到 `TemporaryFolder/FileLaunch/` 作为工作副本，`IConService.Connect` 到副本；监听 `SQLiteConnection.TableChanged` 置 `IsDbChanged`，标题栏出现“保存 / 另存为”按钮；退出时若未保存弹三选一“文件未保存：保存并退出 / 不保存退出 / 点错了”（`ExitHandler` 钩住关闭流程）；打开失败 5 秒后自动退出（`DispatcherTimer` + `Application.Current.Exit()`）。文件标题显示在 TitleBar（斜体 Opacity 0.4）。
- **UWP API**：文件激活（manifest 文件关联）、`StorageFile`、`CoreApplication.MainView.CoreWindow.Dispatcher`、`ExitHandler`。
- **Linux**：✅ 直接实现（`.desktop` 文件关联；工作副本 + 脏标记是纯逻辑）。

### C9. 多窗口
- **实现**：**未实现多实例**。`Package.appxmanifest` 中无 `appMultiInstance` 扩展；UWP 进程内仅 `Window.Current` 一个窗口。打开第二个 `.lc` 文件时走 `OnFileActivated`，在**同一窗口**内导航到新文件（原窗口无内容时）；已打开文件时 `App.Frame.CurrentSourcePageType` 判断后不重复处理。UI 引导文案中“支持多窗口打开备份介质”表述与实际不符（实际为单窗口串行打开）。
- **Linux**：✅ 无限制，反而更容易做多窗口（一个窗口一个库文件）。

---

## D. 自建云服务（Api 模式配套）

### D1. ASP.NET 后端（`src/Lavcode.Asp`）
- **实现**：`Program.cs`（GB2312 编码的源文件）：ASP.NET Core 6，`AddNewtonsoftJson`（CamelCase + 忽略引用循环），Swagger（Bearer JWT），JWT 认证（`SecretKey` 配置 → `SymmetricSecurityKey`，`ValidAudience="hal-wang"`，算法 HmacSha256/RsaSha256/Aes128CbcHmacSha256），Serilog 日志，LogDashboard；`Controllers/`：`AuthController`（登录换 token / HEAD 验证）、`FolderController`、`PasswordController`；EF Core + **SQL Server** 存储（`Entities/DatabaseContext.cs` + 与客户端同构的四套 Entity）；`Services/AuthTokenService.cs`。部署：`Dockerfile`（容器化）。
- **Linux**：✅ 后端本身可部署在 Linux（Docker）。客户端对接 ✅。

### D2. 腾讯云 CloudBase 云函数（`src/lavcode-node`）
- **实现**：TS 项目（`@halsp/*` 框架 + `@cloudbase/node-sdk 2.10.0`），`tcb framework deploy` 一键部署 Serverless。路由：`src/actions/password/`（`_.post.ts` 新建、`_.get.ts` 分页列表、`^id.put.ts` 更新、`^id.delete.ts` 删除）、`src/actions/folder/`（同构）+ 图标/键值对子资源（`upsert-icon.dto.ts` 等）；`filters/auth.filter.ts`（JWT 鉴权）；实体 `entities/*` 与 C# 模型同构；`services/dbhelper.service.ts` 等。客户端 `FirstUsePage` 的 Api 卡片说明：“通过自建接口将密码存储在你的数据库中，可控性更强，具体参考文档 lavcode.hal.wang 及源码 lavcode-node 目录，一键搭建云服务，无需服务器”。
- **Linux**：✅ 与 Linux 重建无关（可选部署目标）；若重建客户端，Api 模式只需 HTTP 客户端。

---

## E. 社区、通知与应用级功能

### E1. 反馈（GitHub Issue）
- **实现**：`Modules/Feedback/FeedbackPage.xaml(.cs)` + `FeedbackDialog.xaml(.cs)` + `FeedbackDialogViewModel.cs`：标题 + Markdown 内容（支持预览 `MarkdownPreview` 对话框）→ 复用 GitHub OAuth token → 在 `hal-wang/Lavcode` 仓库创建 Issue，标题固定 `"From client, DO NOT EDIT!"`，Body = `Base64(JSON{title, body, platform:"uwp", version, provider})`。反馈列表 `IssueSource`（标签 `Client Feedback`，分页），Open issues 计数（`Repository.OpenIssuesCount`）。未登录时“注册”按钮打开 GitHub。提示：“反馈完成后，等待短暂时间刷新才展现”“内容公开显示，如果包含隐私信息请选择发邮件”“修改请访问 GitHub 操作相关 Issues”。联系方式图标：GitHub / 邮箱 `support@hal.wang`（mailto）/ 微信二维码 / QQ 群二维码。
- **UWP API**：`Launcher.LaunchUriAsync`。
- **Linux**：✅ 直接实现。

### E2. Markdown 预览
- **实现**：`Modules/Feedback/MarkdownPreview.xaml`：`MarkdownTextBlock`（Microsoft.Toolkit.Uwp.UI.Controls，即 WinUI2 版 Markdig 渲染）渲染反馈内容，支持链接点击。
- **Linux**：✅ 替代渲染（如 `markdown-rs` + webview/自绘）。

### E3. 通知（公告）
- **实现**：`Modules/Notices/NoticesPage.xaml(.cs)` + `NoticesViewModel.cs`：读取固定公告 Issue（`RepositoryConstant.NoticeIssueNumber = 2`，hal-wang/Lavcode）的评论流（`CommentSource` 分页），`CommentList` 控件渲染（作者头像/用户名 + 相对时间 + Markdown 正文）；顶部显示“总数：N”、GitHub 图标（ToolTip 指向公告 Issue URL）、刷新按钮。
- **Linux**：✅ 直接实现（或改为拉官网公告 JSON）。

### E4. GitHub 仓库信息 / Star
- **实现**：`Modules/Git/GitInfo.xaml(.cs)`（标题栏 GitHub 按钮 Flyout 内嵌，Lazy 加载）：源码更新时间（`PushedAt`）、订阅/Star/Fork 三个计数图标（`local:Icon`）、“查看源码”链接、`PartialLoading` 加载指示；文案“喜欢本项目就在 GitHub 点个小星星吧！”。
- **Linux**：✅ 直接实现。

### E5. 商店评分与捐赠
- **实现**：`Modules/Rating.xaml(.cs)`：“开源不易，感谢支持！” + “打分”按钮（`PopupHelper.ShowRating()` → `Microsoft.Services.Store.Engagement 10.1901.28001` 商店内评分）+ 微信支付/支付宝二维码（`/Assets/Images/wxpay.jpg`、`alipay.jpg`）。入口：HelpDialog 的“感谢支持”、FeedbackPage“打分与评价”、设置页“支持一下”。
- **UWP API**：`Windows.Services.Store` / Store Engagement（商店专属）。
- **Linux**：❌ 商店评分无法实现；🔁 替代为 GitHub Sponsors / 打赏链接（二维码部分可保留）。

### E6. 帮助对话框
- **实现**：`Modules/HelpDialog.xaml`：标题栏展示 QQ 群二维码（“更多问题，欢迎加入QQ群”）；正文：安全性（“开源软件，受大众监督；本地模式备份文件均使用 AES256 加密；GitHub/Gitee 使用私有仓库，开发者不会收集你的任何密码信息”——注意文案写 AES256，与实现一致）、使用费用（“完全免费无广告，无附加收费产品（不包括第三方付费网盘、付费 Git 服务等）”）、“感谢支持”评分入口、“更多帮助”链接。
- **Linux**：✅ 直接实现。

### E7. 新手引导（Tutorial）
- **实现**：`Modules/Guide/GuideHandler.cs`（队列式 TeachingTip 步骤器：标题“{目标}（{类型} i/Total）”、跳过/下一步/完成按钮、`End()` 标记已教、支持级联跳过 `SettingMaps`）；引导点（`SettingHelper` 的 taught 标志）：
  - `AddFolderTaught`（新建文件夹：名称→图标，3 步，示例输入“默认文件夹”）
  - `AddPasswordTaught`（添加记录，6 步）
  - `PasswordListTaught`（列表管理：批量操作/右键菜单/查看详情，4 步）
  - `SvgTaught`（路径图：结果区/输入区，2 步）
  - `SyncTaught`（备份：注意事项，SyncDialog 首次打开时）
- **Linux**：✅ 直接实现（tooltip/spotlight 引导组件）。

### E8. 应用自动更新（商店）
- **实现**：`Helpers/UpdateHelper.cs`：启动时（非 DEBUG）`StoreContext.GetDefault().GetAppAndOptionalStorePackageUpdatesAsync()` → 下载并安装。
- **UWP API**：`Windows.Services.Store.StoreContext`。
- **Linux**：❌ 商店更新无法实现；🔁 替代：AppImage/Flatpak 自动更新、或自建更新服务器（检查新版本 + 提示）。

### E9. 主题与背景
- **实现**：明暗主题跟随系统（`ThemeListener` 监听 + `TitleBarHelper.SetTitleBar()` 同步标题栏）；强调色 = 系统 `SystemAccentColor`（`Resources/Colors.xaml` 重定义 13 个强调色画刷 + 两个 `AcrylicBrush`：`PrimaryAcrylicBrush`/`SecondaryAcrylicBrush`，仅 Default 主题字典）；背景装饰 `Modules/Shell/BackSvg.xaml`（12 个强调色半透明三角形“山峰”剪影 + 右下角“主题跟随系统”字样），设置项“背景图片”开关（`IsBgVisible`）；页面 `BackdropMaterial.ApplyToRootOrPageBackground`（WinUI 2 亚克力背景）。
- **Linux**：✅ 直接实现（GTK/egui 主题系统，强调色取系统 accent 或用默认）。

### E10. 自定义标题栏
- **实现**：`HTools.TitleBarHelper.SetTitleBar()`（第三方库 HTools 1.6.16 提供），各页面 `TitleBar` 控件承载 Logo/版本/按钮；`App.OnNavigated` 同步系统返回按钮可见性（`SystemNavigationManager.AppViewBackButtonVisibility`）+ `BackRequested` 处理。
- **Linux**：✅ 直接实现（自绘标题栏或原生 CSD/Server-side decoration）。

### E11. 命令行启动
- **实现**：`App.OnActivated`（`CommandLineActivatedEventArgs`）→ `Helpers/CommandLauncher.cs`（HTools）解析参数 → 预设 `Provider`（如 `--provider github` 一类，见 `CommandLauncher` 实现）。
- **UWP API**：命令行激活（UWP 专属机制）。
- **Linux**：✅ 天然支持（arg 解析即可）。

### E12. 全局异常捕获
- **实现**：`App_UnhandledException`：`MessageHelper.ShowError(ex, 0, "UnhandledException" + sender.GetType())` 并 `Handled = true`（不崩溃，Toast 提示）。
- **Linux**：✅ 直接实现（全局 panic hook / error 弹窗）。

### E13. 隐私政策 / 链接
- **实现**：`CommonConstant.PpUrl = https://lavcode.hal.wang/pp/zh/`；FirstUsePage 勾选框 + 设置页入口；官网 `https://lavcode.hal.wang`。
- **Linux**：✅ 直接实现。

---

## F. UWP/Windows 专有 API 依赖汇总

| 类别 | API | 使用位置 |
|---|---|---|
| 生物识别 | `Windows.Security.Credentials.KeyCredentialManager` | B1 Windows Hello |
| 文件沙盒 | `Windows.Storage`（`ApplicationData`、`StorageFile`、`DataReader/Writer`） | A2、C4、C6、C8 |
| 文件对话框 | `FileOpenPicker` / `FileSavePicker` | A8、C7、C8 |
| 剪贴板/拖拽 | `Windows.ApplicationModel.DataTransfer`（`Clipboard`、`DataPackage`） | A10、A12、A13 |
| 外链打开 | `Windows.System.Launcher` | A1、B2、E1、E3、E4 |
| 激活机制 | `OnLaunched` / `OnFileActivated`（文件关联）/ `OnActivated`（`lavcode://` 协议、命令行） | App.xaml.cs、B2、B3、C8、E11 |
| 进程生命周期 | `Package.Current.Id.Version`、`CoreApplication.MainView`、`Suspending`、`Application.Current.Exit()`、PreLaunch | Global.cs、C8、App.xaml.cs |
| 标题栏/导航 | `SystemNavigationManager`（返回键）、`TitleBarHelper`（HTools 封装） | E10 |
| 商店 | `Windows.Services.Store.StoreContext`、`Microsoft.Services.Store.Engagement` | E5、E8 |
| UI 框架 | WinUI 2（`Microsoft.UI.Xaml 2.7.0`）：`TabView`、`TeachingTip`、`ContentDialog`、`BackdropMaterial`、`DataGrid`、`MarkdownTextBlock`（Toolkit） | 全部界面 |
| 清单 | `Package.appxmanifest`（协议、文件关联；**无**多实例扩展） | B2、C8、C9 |

## G. Linux 重建可行性总结

| 结论 | 功能 |
|---|---|
| ✅ 可直接实现（19 项） | A1–A13 全部核心功能；B4/B5/B6；C1–C8；D1/D2（后端/可选）；E1–E4、E6–E7、E9–E13 |
| 🔁 需要替代方案（3 项） | B1 Windows Hello → keyring/TPM/手动确认；B2 GitHub OAuth → 回环回调或 device flow；B3 Gitee OAuth → 同 B2 |
| ❌ 无法直接实现（2 项） | E5 商店评分（→ GitHub Sponsors/打赏）；E8 商店自动更新（→ 自更新机制） |
| 附加机会 | C9 多窗口在 Linux 上无限制，可作为差异化功能实现 |

**安全注意（重建时建议修正，但需与 Lavcode 格式兼容时保留）**：
1. 本地 `.lc` 库**完全未加密**（明文 SQLite）——Lavcode 原样如此；
2. 备份文件 KDF = 单次 MD5（无盐、无迭代）、IV 固定 `"Lavcode,the gift"`、AES-CBC 无认证标签——弱于现代标准（对比：Argon2id + AES-GCM / XChaCha20-Poly1305 + 随机 IV）；
3. 密码生成器用 `System.Random`（非 CSPRNG）；
4. Gitee token 通过 URL query 传递、Api 模式登录密码走 Base64 query 参数（均为明文传输，依赖 HTTPS）。
