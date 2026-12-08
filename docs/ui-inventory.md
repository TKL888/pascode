# Lavcode UI 结构快照

> 侦察对象：`github.com/hal-wang/Lavcode`（克隆于 `/tmp/lavcode-origin`，提交 `a540fa7`）。
> 全部 46 个 XAML 文件逐一精读（含代码后置），作为 Rust GUI 重建的界面规格依据。中文文本均保留原文。
> 命名空间缩写：`lucv`=Lavcode.Uwp.Controls，`lums`=Modules.Shell，`lumpi`=Modules.PasswordCore，`lus`=Modules.Search，`lusv`=SqliteSync.View，`lumg`=Modules.Git，`lum`=Modules（Rating），`lucvc`=Controls.Comment，`huc`=HTools.Uwp.Controls，`hucs`=HTools.Uwp.Controls.Setting，`hluvp`=HTools 包装的本地控件，`muxc`=Microsoft.UI.Xaml.Controls（WinUI 2），`controls`=WinUI 2。

## 0. 应用导航结构

```
App（Frame 导航）
├─ FirstUsePage        首次使用（Provider 选择）
├─ AuthPage            登录（GitHub/Gitee/Api/Sqlite）
├─ ShellPage           主壳（登录成功 / 文件打开）
│   ├─ TitleBar：Logo | Version+已打开文件名 | SyncFileHandler(保存/另存为) | Commands(搜索/设置/通知/GitHub/云同步)
│   ├─ 文件夹行：FolderList(TabView 标签)  ←→  SearchBar（搜索打开时互斥显示）
│   └─ 内容区：PasswordList(左,MinW300) | GridSplitter(8px) | PasswordDetail(右,2×宽)
├─ NoticesPage         通知（公告 Issue 评论流）
└─ FeedbackPage        反馈（Issue 列表 + 提交对话框）

对话框/浮层（ContentDialog / Flyout / TeachingTip）
├─ OAuthLoginDialog / ApiLoginDialog / WindowsHelloDisabled(控件)
├─ FolderEditDialog / PasswordMoveToDialog / PasswordKeyValuePairCustomDialog / SetPathIcon
├─ FeedbackDialog / MarkdownPreview / HelpDialog / SettingSplitView(侧边面板)
├─ SyncDialog / LoginDialog(WebDav) / HistoryDialog / Validator(备份密码)
└─ IconSelecter(Flyout 内嵌) / PasswordGenerator(TeachingTip 内嵌) / GitInfo(Flyout 内嵌) / Rating(浮层内嵌)
```

页面流转（代码）：`App.SimpleNavFirstPage`（未初始化→FirstUsePage，已初始化→AuthPage）→ `AuthViewModel.Login` 成功 → `ShellPage`；`OnFileActivated` 打开 `.lc` → 直接 `ShellPage`。Settings/Feedback 从 `ShellPage` 的 Frame 导航；Notices 同理。

## 1. 全局主题与资源

| 资源 | 说明 |
|---|---|
| `PrimaryAcrylicBrush` / `SecondaryAcrylicBrush` | `AcrylicBrush`（BackgroundSource=Backdrop，TintOpacity=0.1，后者 Opacity=0.6）——标题栏/列表/命令栏背景 |
| 13 个强调色画刷 | 重定义 `SystemControlBackgroundAccentBrush` 等系统键 → 绑定 `SystemAccentColor`（跟随系统强调色） |
| `LightTextBoxStyle` / `LightPasswordStyle` | 无边框轻量输入框样式（3 列 Grid：Tag 前缀标签 / 内容 / 清除按钮；含完整视觉状态；Glyph `&#xE10A;` 清除、`&#xE052;` 显示密码；CornerRadius=4，MinHeight=36） |
| `LightButtonStyle` / `EllipsisButton` | 轻量按钮样式（HTools 提供） |
| `AccentButtonStyle` | 系统强调按钮（大量用于主操作） |
| `DefaultContentDialogStyle` | 所有对话框统一样式 |
| `SettingSeparator` | 设置项分隔线 |
| 图标体系 | ① Segoe MDL2 符号（`SymbolThemeFontFamily` + Glyph）② 自绘矢量 `PathButton`/`PathIcon`（长 Path Data，1024 视图盒）③ 位图（二维码、截图） |
| 背景装饰 | `BackSvg`：12 个强调色半透明三角形“山峰”剪影（透明度 0.10–0.30 分档）+ 右下角“主题跟随系统” |
| 明暗主题 | 仅 Default 主题字典；明暗跟随系统（`ThemeListener` 监听并重置标题栏） |
| 字体 | `PivotTitleFontFamily`（版本号斜体）、`TextStyleLargeFontSize`（Rating 标题）等系统主题字体 |

---

## 2. 应用根与资源文件（4）

### App.xaml
- **用途**：UWP 应用根 `Application`，合并全局资源字典。
- **主要视觉元素**：无控件；实例化 `ProviderConverter`（x:Name="ProviderConverter"，Provider 枚举→显示名）。
- **布局结构**：`Application.Resources` MergedDictionaries 依次：WinUI 2 `XamlControlsResources` → `HToolsResources` → `Resources/Colors.xaml` → `Resources/Styles/Resources.xaml`。
- **图标与主题资源**：引用 WinUI 2 与 `Lavcode.Uwp.Converters` 命名空间。
- **中文文本**：无。

### Resources/Colors.xaml
- **用途**：全局颜色/画刷资源字典（强调色重定义 + 亚克力）。
- **主要视觉元素**：13 个 `SolidColorBrush`（Key 为系统强调色键名，均绑 `SystemAccentColor`，部分 Opacity 0.9/0.8/0.6）；`PrimaryAcrylicBrush`（TintOpacity 0.1）、`SecondaryAcrylicBrush`（+Opacity 0.6）。
- **布局结构**：`ThemeDictionaries` 仅 `x:Key="Default"`（不区分明暗）；两个 AcrylicBrush 在 ThemeDictionaries 之外。
- **图标与主题资源**：`{ThemeResource SystemAccentColor}`、`{ThemeResource SystemBaseLowColor}`。
- **中文文本**：无。

### Resources/Styles/Resources.xaml
- **用途**：样式聚合中转文件。
- **布局结构**：`MergedDictionaries` → `./TextBox.xaml`。
- **中文文本**：无。

### Resources/Styles/TextBox.xaml
- **用途**：`LightTextBoxStyle`（TextBox）与 `LightPasswordStyle`（PasswordBox）完整 ControlTemplate。
- **主要视觉元素**（模板内）：`GlyphElement`（清除/显示图标）、`DeleteButton`（清除）、`RevealButton`（密码显隐）、`HeaderContentPresenter`、`ContentElement`(ScrollViewer)、`PlaceholderTextContentPresenter`、`DescriptionPresenter`、`BorderElement`、经 `Tag` 绑定的**前缀标签** TextBlock（`IsStrEmptyConverter` 控制显隐）。
- **布局结构**：TextBox 模板 3 列（Auto/*/Auto）×2 行；PasswordBox 模板 2 列（*/Auto）×3 行；视觉状态组 CommonStates（Normal/PointerOver/Pressed/Focused/Disabled）+ ButtonStates。
- **图标与主题资源**：Glyph `&#xE10A;`（清除）、`&#xE052;`（显示）；大量 TextControl 系列 ThemeResource；Setter：CornerRadius=4、MinHeight=36、BorderThickness=0、透明背景。
- **中文文本**：无。

## 3. 公共控件（5，`Controls/`）

### Controls/Comment/CommentList.xaml
- **用途**：某 Issue 下的评论列表（公告页用；作者区可隐藏）。
- **主要视觉元素**：`ListView x:Name="lv"`（单选禁用、无选中态、顶部 1px 分隔线）；项模板：`ScrollViewer`(MaxHeight 600) → 作者按钮（24×24 圆形头像 Image 绑 `User.AvatarUrl` + `User.Login`，点击跳主页）、更新时间（`DateFormatConverter`，`yyyy-MM-dd HH:mm:ss`，Opacity 0.7）、`MarkdownTextBlock x:Name="MarkdownText"`（绑 `Body`，链接可点击）。作者区/时间按 `IsAuthorVisible` + `BooleanConverter` 显隐。
- **布局结构**：ListView → 项内 StackPanel（Margin 20 12）：顶部 Grid（作者左 / 时间右）→ Markdown → 底部时间（右对齐）。
- **图标与主题资源**：`SystemBaseHighColor`（0.2 分隔线）；`DateFormatConverter`、`BooleanConverter`；`x:DataType="octokit:IssueComment"`。
- **中文文本**：XML 注释“某个 Issue 下的Comments”。

### Controls/DialogTitle.xaml
- **用途**：自定义对话框标题栏（标题 + 扩展区 + 关闭按钮），几乎所有对话框使用。
- **主要视觉元素**：标题 `ContentControl`（绑 `Title`，FontSize 18）、扩展区 `ContentControl`（绑 `TitleExtension`，放帮助按钮等）、关闭 `huc:PathButton`（Foreground="Red"，ToolTip“关闭”，`Closable` 布尔控制显隐）。
- **布局结构**：单 Grid 3 列：Auto 标题 / * 扩展 / Auto 关闭（Margin "10 0 -10 0"）。
- **图标与主题资源**：自绘“X”叉形 Path Data。
- **中文文本**：`关闭`（ToolTip）。

### Controls/Header.xaml
- **用途**：页头控件（左标题 + 右内容槽），Feedback/Notices 页使用。
- **主要视觉元素**：模板内 `TextBlock`（绑 `Text`，Margin "80 10 0 0"，垂直居中）+ 右侧 `ContentControl`（放 TitleBar、按钮等）。
- **布局结构**：ControlTemplate 单 Grid 2 列：Auto 文字 / * 内容。根控件 FontSize=20。
- **中文文本**：无。

### Controls/Issue/IssueList.xaml
- **用途**：Issue 列表（反馈页用），项可点击。
- **主要视觉元素**：`ListView x:Name="lv"`（ItemClick 开启，Hand 光标）；项模板（`x:DataType="octokit:Issue"`）：作者按钮（24×24 圆形头像 + `User.Login`）、`回复：`标签 + `Comments` 数量、`Title`（15 号 Bold 截断）、更新时间、`MarkdownTextBlock`（Body 为空时隐藏）。
- **布局结构**：ListView → 项内 StackPanel：5 列行内 Grid（作者/回复：/数量/标题/时间）+ 下方 Markdown（Margin "0 10 0 0"）。
- **图标与主题资源**：`SystemBaseHighColor`（0.2 分隔线）；`DateFormatConverter`、`IsStrEmptyConverter`。
- **中文文本**：`回复：`；XML 注释“Issue 列表”。

### Controls/Logo.xaml
- **用途**：应用 Logo（32×32 矢量，Opacity 0.7）。
- **主要视觉元素**：`Viewbox` → `Grid` 叠放 10 个 `Path` 拼成 Logo 图形（三条斜杠/“川”字造型）。
- **布局结构**：UserControl(Padding=2) → Viewbox → Grid → 10 Path。
- **图标与主题资源**：10 段硬编码 Path Data；硬编码 5 色：`#33a28c`×2、`#338fde`×2、`#33d6dc`×3、`#0a7ac0`×1、`#0a887a`×2。
- **中文文本**：无。

## 4. 认证登录（4，`Modules/Auth/`）

### Modules/Auth/AuthPage.xaml
- **用途**：登录页（认证）。
- **主要视觉元素**：`lums:BackSvg` 背景；顶栏 `lucv:Logo` + `huc:TitleBar`（内含 `lums:Version`）+ `lums:Commands`；中央：`LAVCODE`（22 号）+ 副标题“开源、免费、丰富”（10 号，Opacity 0.6）+ `LoginBtn`（Content“登录”，`AccentButtonStyle`，`VM.TryLogin`）；`local:WindowsHelloDisabled`（Hello 不可用时显示）；`DataTriggerBehavior`：`VM.Loading=True` → 禁用按钮 + Content 改“正在登录”；`VM.SupportWindowsHello` 控制 WindowsHelloDisabled 显隐。
- **布局结构**：根 Grid 三层叠放：BackSvg 全幅 / 顶部 4 列（48/* /auto/200）/ 中央 260 宽 StackPanel（标题+按钮+HelloDisabled 叠放）；页面 `BackdropMaterial` 亚克力背景。
- **图标与主题资源**：`{ThemeResource AccentButtonStyle}`。
- **中文文本**：`开源、免费、丰富`；`登录`（2 处）；`正在登录`；XML 注释“认证页面”。

### Modules/Auth/OAuthLoginDialog.xaml
- **用途**：OAuth 登录等待对话框（GitHub/Gitee 浏览器授权期间）。
- **主要视觉元素**：提示 TextBlock + `muxa:ProgressBar`（IsIndeterminate 横向不定进度条，Margin "0 30 0 0"）。
- **布局结构**：ContentDialog（Title="正在登录"，SecondaryButtonText="取消"）→ StackPanel 垂直：文字 + 进度条。
- **图标与主题资源**：`{ThemeResource DefaultContentDialogStyle}`。
- **中文文本**：`正在登录`；`取消`；`正在等待浏览器返回，请在浏览器中继续操作`。

### Modules/Auth/ApiLoginDialog.xaml
- **用途**：自建云接口登录对话框（接口地址 + 密码 + 帮助）。
- **主要视觉元素**：`lucv:DialogTitle`（Title="云接口登录"）TitleExtension 内帮助 `huc:PathButton x:Name="HelpBtn"`（圆圈问号 Path）+ `TeachingTip x:Name="HelpTeachingTip"`（Title="云接口登录帮助"，RichTextBlock 正文）；表单：`云接口` 标签 + TextBox（Placeholder“输入云接口地址”，绑 `ApiUrl`）、示例提示“如 https://domain.com/lavcode”（Opacity 0.6 跨两列）、`密码` 标签 + PasswordBox（Placeholder“输入云接口密码”，绑 `Password`）；按钮 登录/取消。
- **布局结构**：正文 Grid 300 宽、2 列（Auto/*）×4 行（auto/auto/10/auto）。
- **图标与主题资源**：问号帮助 Path Data；`DefaultContentDialogStyle`。
- **中文文本**：`登录`、`取消`、`云接口登录`、`云接口登录帮助`、`云接口是你自己搭建的网络接口，一般需要有点电脑基础才能够操作`、`Lavcode 源代码提供了一键部署的方式，利用腾讯云 Serverless，无需服务器即可部署使用。`、`详情可浏览`、`云接口使用教程`（链接）、`源码地址`、`https://github.com/hal-wang/Lavcode`（链接）、`密码是在部署时设置的环境变量，用于防止他人调用接口`、`云接口`、`输入云接口地址`、`如 https://domain.com/lavcode`、`密码`、`输入云接口密码`。

### Modules/Auth/WindowsHelloDisabled.xaml
- **用途**：设备未开启 Windows Hello 时的提示与引导（含参考截图）。
- **主要视觉元素**：`RichTextBlock`（16 号，3 个编号段落）；“重试”按钮（AccentButtonStyle，`RetryButton_Click`）；“参考”按钮（`ReferenceBtn`）→ `TeachingTip x:Name="ReferenceTip"`（PreferredPlacement=Top，Title="打开Windows Hello"，HeroContent 为 Win10/Win11 两张截图 Image 按 `IsWin11` 互斥显隐）。
- **布局结构**：StackPanel（300 宽，垂直居中）→ RichTextBlock → 按钮行（横向右对齐）→ TeachingTip。
- **图标与主题资源**：`AccentButtonStyle`；`BooleanConverter`；图片 `/Assets/Images/windows_hello_10.png`、`windows_hello_11.png`（560 宽）。
- **中文文本**：`您的设备未打开Windows Hello，请在系统设置中打开以下任意一项：`、`1、Windows Hello 人脸`、`2、Windows Hello 指纹`、`3、Windows Hello PIN`、`重试`、`参考`、`打开Windows Hello`。

## 5. 首次使用（2，`Modules/FirstUse/`）

### Modules/FirstUse/FirstUsePage.xaml
- **用途**：首次使用页——选择密码存储位置（4 卡片 + 隐私政策勾选）。
- **主要视觉元素**：`lums:BackSvg` 背景；顶栏 `lucv:Logo`（初始 Collapsed）+ `huc:TitleBar`（`lums:Version ProviderVisibility="Collapsed"`）；大标题“选择你的密码存储位置”（30 号 Bold 居中）；横向 ScrollViewer 内 4 个 `firstuse:ProviderSelectButton`（GitHub / Gitee / Sqlite / Api，各自 IconData Path + Description，`OnSelect`）；`CheckBox x:Name="PpCheckBox"`（“已阅读并同意” + `HyperlinkButton`“隐私政策”）；底部说明“你可以随时修改存储位置，但以上各存储位置数据不互通。”（Opacity 0.6，16 号）。
- **布局结构**：根 Grid：BackSvg + 顶栏（4 列 48/* /auto/200）+ 主内容 4 行（1* 标题 / 5* 卡片区 / auto 勾选 / auto 说明）；页面 `BackdropMaterial`。
- **图标与主题资源**：4 段硬编码 IconData（GitHub Octocat / Gitee 圆形 / Sqlite 三柱数据库 / Api 云+数据库）。
- **中文文本**：`选择你的密码存储位置`；`你需要有 github 账号，并且使用过程中必须能够联网，lavcode 将自动为你创建一个私有仓库，使用仓库的 issues 存储密码`；`与 github 类似，但在国内速度较快。（国内用户推荐选择这个）`；`你的密码只存储在本地，丢失电脑或重装系统等会丢失密码。但你可以导出以生成密码库文件，也可以使用任何支持 WebDav 的网盘备份密码。除备份功能外，无任何联网功能。`；`通过自建接口将密码存储在你的数据库中，可控性更强，具体参考文档 lavcode.hal.wang 及源码 lavcode-node 目录，一键搭建云服务，无需服务器。`；`已阅读并同意`；`隐私政策`；`你可以随时修改存储位置，但以上各存储位置数据不互通。`

### Modules/FirstUse/ProviderSelectButton.xaml
- **用途**：单个存储位置选择卡片（图标 + 名称 + 描述，点按触发 `OnSelect`）。
- **主要视觉元素**：`Border`（Tapped 事件 + 卡片阴影）内 StackPanel（Padding 20，CornerRadius 20）：`Viewbox`(100×100) 内 `PathIcon`（Data 绑 `IconData`）、名称 TextBlock（绑 `Provider` 经 `ProviderConverter`，24 号 Bold）、描述 TextBlock（绑 `Description`，Wrap，Opacity 0.9）。
- **布局结构**：UserControl（宽 220，Margin "14 0"，Hand 光标）→ Border → 垂直 StackPanel：图标 → 名称 → 描述。
- **图标与主题资源**：`AttachedCardShadow`（Offset 2、Blur 10、Opacity 0.4、CornerRadius 20）；`SystemAccentBrush7`（卡片底）、`ThemeForegroundBrush`、`SystemAltHighColor`；`ProviderConverter`。
- **中文文本**：无（文本由外部绑定传入）。

## 6. 反馈（4，`Modules/Feedback/`）

### Modules/Feedback/FeedbackPage.xaml
- **用途**：反馈主页（提交/评分入口 + Open issues 计数 + Issue 列表）。
- **主要视觉元素**：`lums:BackSvg`（RowSpan 3）；`lucv:Header`（Text="反馈"）内嵌 `huc:TitleBar`（Margin "-100 0 0 0"）+ 4 个 `local:Icon`（GitHub / 邮箱 / 微信 / QQ群，各带 Path Data、ToolTip 与悬浮说明文字）；2 个 AccentButton：`反馈`（`VM.HandleFeedback`）、`打分与评价`（`Rating_Click`）；`Open issues:` + 计数 TextBlock（绑 `VM.Count`）+ 未获取占位 `未获取` + 刷新按钮（LightButtonStyle，SymbolIcon=Refresh，ToolTip“刷新”）；`luci:IssueList`（绑 `VM.Feedbacks`）。
- **布局结构**：Grid 3 行（auto/auto/*）：Row0 Header 内 2 列（TitleBar + 图标行）；Row1 左按钮组 / 右计数组；Row2 IssueList。
- **图标与主题资源**：4 段 Path Data（GitHub 圆 logo、信封、微信气泡、QQ 企鹅）；`SymbolIcon Refresh`；`AccentButtonStyle`、`LightButtonStyle`；`IsStrEmptyConverter`、`BooleanConverter`；图片 `/Assets/Images/wechat_qr.png`、`qq_group.jpg`（80×80）。
- **中文文本**：`反馈`（Header + 按钮）、`在GitHub中反馈`、`邮箱`、`微信`、`微信扫一扫`、`QQ群`、`欢迎加入QQ群`、`打分与评价`、`未获取`、`刷新`。

### Modules/Feedback/FeedbackDialog.xaml
- **用途**：反馈提交对话框（标题 + Markdown 内容 + 预览）。
- **主要视觉元素**：`lucv:DialogTitle`（Title="反馈"）；标题 TextBox（Placeholder“标题”，绑 `VM.Title`）；内容 TextBox（Placeholder“填写反馈内容（可选，支持 Markdown）”，Wrap、AcceptsReturn、MinHeight 100/MaxHeight 200，绑 `VM.Content`）+ 右下角预览按钮（LightButtonStyle，ToolTip“预览”，`FontIcon Glyph="&#xE7B3;"` 眼睛）；3 条提示 TextBlock（12 号，Opacity 0.6）；按钮 完成（`IsPrimaryButtonEnabled` 绑 `IsLoading`）/ 取消。
- **布局结构**：ContentDialog → StackPanel（340 宽）：标题框 → Grid（内容框 + 预览按钮）→ 提示组。
- **图标与主题资源**：`FontIcon`（SymbolThemeFontFamily，`&#xE7B3;`）；`DefaultContentDialogStyle`、`LightButtonStyle`；`BooleanConverter`。
- **中文文本**：`完成`、`取消`、`反馈`、`标题`、`填写反馈内容（可选，支持 Markdown）`、`预览`、`反馈完成后，等待短暂时间刷新才展现`、`内容公开显示，如果包含隐私信息请选择发邮件`、`修改请访问 GitHub 操作相关 Issues`。

### Modules/Feedback/Icon.xaml
- **用途**：反馈页顶部圆形图标按钮 + 悬浮 Popup 气泡（鼠标进入显示说明）。
- **主要视觉元素**：ControlTemplate：`Button x:Name="Btn"`（40×40，CornerRadius 20，AccentButtonStyle）内 `Viewbox`(20×20) → `Path`（TemplateBinding Data）；`Popup`（IsOpen 绑模板属性，VerticalOffset 44）内 `Border x:Name="PopupBorder"`（亚克力底、强调色边框、Padding "20 10"）→ `ContentControl`（悬浮内容）。
- **布局结构**：Grid：按钮 + Popup（Border → 内容）。
- **图标与主题资源**：`AccentButtonStyle`、`SystemAccentBrush`、`SystemControlAcrylicElementBrush`、`SystemAccentBrush6`。
- **中文文本**：无（内容由外部 Content 传入）。

### Modules/Feedback/MarkdownPreview.xaml
- **用途**：Markdown 预览对话框。
- **主要视觉元素**：`lucv:DialogTitle`（Title="Markdown 预览"）；`MarkdownTextBlock`（绑 `Markdown`，Padding 10，链接可点击）。
- **布局结构**：ContentDialog → DialogTitle → Grid（上边框 1px）→ MarkdownTextBlock。
- **图标与主题资源**：`DefaultContentDialogStyle`、`SystemBaseLowColor`。
- **中文文本**：`Markdown 预览`。

## 7. Git 仓库信息（2，`Modules/Git/`）

### Modules/Git/GitInfo.xaml
- **用途**：GitHub 仓库信息控件（标题栏 GitHub 按钮 Flyout 内嵌，Lazy 加载）。
- **主要视觉元素**：`源码更新时间` 标签（Opacity 0.6）+ 时间（绑 `VM.Repository.PushedAt`，`DateFormatConverter yyyy-MM-dd`）+ `查看源码` HyperlinkButton（`HandleViewSourceCode`）；3 个 `local:Icon`（订阅/Star/Fork 计数，绑 `SubscribersCount/StargazersCount/ForksCount`）；RichTextBlock：“喜欢本项目就在” + Hyperlink `GitHub` + “点个小星星吧！”；`htucl:PartialLoading`（绑 `VM.Loading`）。
- **布局结构**：Grid（MinHeight 120、MinWidth 240）：StackPanel（更新时间行 2 列 + 3 图标行）→ 提示 RichTextBlock → PartialLoading 覆盖。
- **图标与主题资源**：3 段 Path Data（眼睛、五角星、Fork）；`SystemBaseHighColor`（0.6）。
- **中文文本**：`源码更新时间`、`查看源码`、`喜欢本项目就在`、`GitHub`、`点个小星星吧！`。

### Modules/Git/Icon.xaml
- **用途**：图标 + 计数小控件（GitInfo 内显示 Star/Fork/订阅数）。
- **主要视觉元素**：`huc:PathButton`（Data 外部传入，40×50，Padding "10 10"）+ 计数 TextBlock（绑 `Count`，居中）。
- **布局结构**：UserControl → 垂直 StackPanel：PathButton → 计数。
- **中文文本**：无。

## 8. 帮助 / 通知 / 评分 / 搜索 / 设置（5）

### Modules/HelpDialog.xaml
- **用途**：帮助对话框（安全性、费用、支持入口、QQ 群二维码）。
- **主要视觉元素**：`lucv:DialogTitle`（Title="帮助"）TitleExtension 内 QQ 群二维码 Image（`/Assets/Images/qq_group.jpg` 80×80）+ 2 个 TextBlock；RichTextBlock 4 段：① `安全性`（Bold）：“开源软件”（Hyperlink）“，受大众监督”“本地模式备份文件均使用”“AES256”（Hyperlink）“加密”“GitHub/Gitee 使用私有仓库，开发者不会收集你的任何密码信息”；② `使用费用`（Bold）：“完全免费无广告，无附加收费产品”“（不包括第三方付费网盘、付费 Git 服务等）”；③ “开源不易，” + InlineUIContainer（`HyperlinkButton`“感谢支持”→ Flyout → `lum:Rating`）+ “！”；④ 右对齐 `更多帮助` HyperlinkButton。
- **布局结构**：ContentDialog → DialogTitle → StackPanel（340 宽）→ RichTextBlock。
- **图标与主题资源**：`DefaultContentDialogStyle`。
- **中文文本**：`帮助`、`更多问题，`、`欢迎加入QQ群`、`安全性`、`开源软件`、`，受大众监督`、`本地模式备份文件均使用`、`AES256`、`加密`、`GitHub/Gitee 使用私有仓库，开发者不会收集你的任何密码信息`、`使用费用`、`完全免费无广告，无附加收费产品`、`（不包括第三方付费网盘、付费 Git 服务等）`、`开源不易，`、`感谢支持`、`！`、`更多帮助`。

### Modules/Notices/NoticesPage.xaml
- **用途**：通知（公告）页。
- **主要视觉元素**：`lums:BackSvg`（RowSpan 2）；`lucv:Header`（Text="通知"）内 `huc:TitleBar`（Margin "-100 0 0 0"）+ GitHub `huc:PathButton`（ToolTip 绑 `NoticesUrl`，`Git_Click`）+ `总数：` TextBlock（14 号）+ 评论数（绑 `VM.Issue.Comments`）+ `未获取`（11 号，Opacity 0.7）+ 刷新按钮（LightButtonStyle，SymbolIcon=Refresh，ToolTip“刷新”）；`lucvc:CommentList`（绑 `VM.Notices`，`IsAuthorVisible="False"`）。
- **布局结构**：Grid 2 行（auto/*）：Row0 Header 内 4 列（TitleBar / GitHub 按钮 / 计数+刷新 / 200 占位）；Row1 CommentList。
- **图标与主题资源**：GitHub 圆 logo Path Data；`LightButtonStyle`；`IsNullConverter`。
- **中文文本**：`通知`、`总数：`、`未获取`、`刷新`。

### Modules/Rating.xaml
- **用途**：打分与捐赠控件（评分浮层 / 反馈页“打分与评价”）。
- **主要视觉元素**：标题 TextBlock（`TextStyleLargeFontSize`，居中）；`打分` 按钮（AccentButtonStyle，`Rating_Click`，Stretch）；2 列 Grid：微信支付二维码 Image（`/Assets/Images/wxpay.jpg`）+ 支付宝二维码 Image（`alipay.jpg`），均 Stretch=Uniform。
- **布局结构**：UserControl → StackPanel（400 宽）：标题 → 按钮 → 二维码组。
- **图标与主题资源**：`TextStyleLargeFontSize`、`AccentButtonStyle`。
- **中文文本**：`开源不易，感谢支持！`、`打分`。

### Modules/Search/SearchBar.xaml
- **用途**：全局搜索栏（与 FolderList 互斥显示于文件夹行）。
- **主要视觉元素**：`TextBox x:Name="SearchTextBox"`（240 宽，Placeholder“搜索”，绑 `SearchText`，Enter 触发）；3 个 EllipsisButton 按钮：Find（搜索）、Cancel（退出）、Refresh（重搜）。
- **布局结构**：UserControl → Grid（高 48，`PrimaryAcrylicBrush` 背景，4 列 auto/auto/*/auto）：输入框 → 3 按钮。
- **图标与主题资源**：`PrimaryAcrylicBrush`、`ThemeForegroundBrush`、`EllipsisButton`；SymbolIcon Find/Cancel/Refresh。
- **中文文本**：`搜索`（Placeholder）。

### Modules/Setting/SettingSplitView.xaml
- **用途**：设置侧边面板（`hucs:SettingSplitView`，Header="设置"）。
- **主要视觉元素**（自上而下，SettingCell 间以 `SettingSeparator` 分隔）：
  - Switch“启动时自动登录”（绑 `VM.IsAutoLogin`）
  - Switch“登录验证”（绑 `VM.IsAuthOpen`，`VM.Connected` 时显示）
  - Switch“背景图片”（绑 `VM.IsBgVisible`，`VM.Connected` 时显示）
  - Button“切换存储类型”（`OnChangeProvider` → 跳 FirstUsePage）
  - Button“清除登录信息”（`OnCleanLoginInfo`，`VM.IsCleanEnable` 时显示）
  - Switch“系统代理”（绑 `VM.UseProxy`）+ 提示 TextBlock（12 号，Opacity 0.7）
  - Button“反馈” / “帮助” / “隐私政策” / “支持一下”（`RatingButton`，ContextFlyout → `lum:Rating x:Name="Rating"` Lazy）
  - `注销登录` Button（AccentButtonStyle，`Background="#EE3333"` 红色，`VM.IsSianoutEnable` 时显示，`OnSignout`）
- **布局结构**：SettingSplitView → 垂直 StackPanel：[分隔线 + 设置项] 重复，底部注销按钮。
- **图标与主题资源**：`SettingSeparator`、`AccentButtonStyle`、`BooleanConverter`；`#EE3333`。
- **中文文本**：`设置`、`启动时自动登录`、`登录验证`、`背景图片`、`切换存储类型`、`清除登录信息`、`系统代理`、`如果 GitHub 或 Gitee 无法联网，请尝试打开或关闭此选项`、`反馈`、`帮助`、`隐私政策`、`支持一下`、`注销登录`。

## 9. 密码核心（11，`Modules/PasswordCore/`）

### Modules/PasswordCore/FolderEditDialog.xaml
- **用途**：新建/编辑文件夹对话框（图标 + 名称）。
- **主要视觉元素**：`lumpi:IconSelecter x:Name="IconSelecter"`（双向绑 `Icon`）；`名称` 标签 + `TextBox x:Name="FolderNameTextBox"`（MaxLength 100，绑 `FolderName`，Placeholder“文件夹名称”）；按钮 确定/取消（PrimaryButtonClick=`LayoutDialog_PrimaryButtonClick`，空名 sticky 警告“名称不能为空”）。
- **布局结构**：ContentDialog → Border（300 宽居中）→ StackPanel：图标选择器 → 2 列 Grid（auto 标签 / * 输入）。
- **图标与主题资源**：`DefaultContentDialogStyle`。
- **中文文本**：`确定`、`取消`、`名称`、`文件夹名称`。标题由代码拼接：`添加文件夹` / `编辑文件夹`。

### Modules/PasswordCore/FolderList.xaml
- **用途**：文件夹标签页栏（WinUI `TabView`，支持拖拽换序、新增、右键编辑/删除）。
- **主要视觉元素**：`muxc:TabView`（`TabItemsSource=VM.FolderItems`，`CanDragTabs`，`TabDragCompleted`/`TabDragStarting`）；`TabStripFooter` 内添加按钮（EllipsisButton，SymbolIcon=Add，`VM.HandleAddFolder`）；自定义 `TabViewItem` ControlTemplate：`IconControl`(32×32) + `ContentPresenter`（标题）+ 隐藏 CloseButton + `TabSeparator` + 拖拽变换（`LayoutRootScale`）；完整视觉状态组（CommonStates 含 Selected 系列 / DisabledStates / DataVirtualizationStates / ReorderHintStates 四向 DragOverThemeAnimation / DragStates 全状态）；右键 `MenuFlyout`：添加（SymbolIcon Add）、编辑（Icon Edit）、分隔线、删除（红色，Icon Delete）；右侧刷新按钮（EllipsisButton，SymbolIcon Refresh，`VM.HandleRefresh`）；引导锚点 `Border x:Name="AddButtonPosition"`（0×0 透明）。
- **布局结构**：UserControl → Grid（`PrimaryAcrylicBrush` 背景，2 列：* 标签区 / auto 刷新）；TabItem 模板 Grid：右对齐分隔线 + 3 列容器（Auto 图标 / * 标题 / Auto 关闭），根带 ScaleTransform。
- **图标与主题资源**：SymbolIcon Add/Refresh/Edit/Delete；`PrimaryAcrylicBrush`、`TabViewItemSeparator`、`TabViewItemHeaderBackground*`（各状态）、`TabViewItemHeaderForeground*`、`OverlayCornerRadius`（经 `TopCornerRadiusFilterConverter` 转顶部圆角）、拖拽主题（`ListViewItemReorderHintThemeOffset` 等 5 项）。
- **中文文本**：`添加`、`编辑`、`删除`（右键菜单）；注释“用于引导定位”。

### Modules/PasswordCore/IconCtl/IconControl.xaml
- **用途**：通用图标显示控件（按 IconType 三选一渲染）。
- **主要视觉元素**：`Image`（绑 `VM.ImgIcon`，Stretch=UniformToFill，外层 Border 带 SizeChanged）；`Viewbox`（3×3 网格中心）内符号 TextBlock（`SymbolThemeFontFamily`，绑 `VM.SegoeMDL2Icon`）；`Path`（`ApplicationForegroundThemeBrush`，绑 `VM.PathIcon`）。
- **布局结构**：UserControl（DataContext=IconControlViewModel）→ 根 Grid 叠放：图片 Border + 3×3 Grid（0.21*/*/0.21*，Viewbox 居中格）；各层按 `IsEqualConverter`（Img/SegoeMDL2/Path）切 Visibility。
- **图标与主题资源**：`SymbolThemeFontFamily`、`ApplicationForegroundThemeBrush`。
- **中文文本**：无。

### Modules/PasswordCore/IconCtl/IconSelecter.xaml
- **用途**：圆形图标选择按钮（100×100），Flyout 内选图片/路径图/符号网格。
- **主要视觉元素**：根 `Button`（ButtonRevealStyle，CornerRadius 绑自属性）内嵌 `lumpi:IconControl`（双向绑 `Icon`）；`Flyout x:Name="IconFlyout"` 内 StackPanel：2 列按钮（`选择图片` `HandleSelectImg` / `路径图` AccentButtonStyle `HandlePathIcon`）、两行提示（12 号）、`GridView`（412×300，`ItemsSource=Icons` 分页符号集，ItemClick 选中，项模板为 16 号符号 TextBlock，容器样式 `IconGridViewItemStyle`）。
- **布局结构**：UserControl（CornerRadius=100）→ Grid → 铺满 Button → Flyout（按钮行 + 提示 + 图标网格，纵向）。
- **图标与主题资源**：`ButtonRevealStyle`、`AccentButtonStyle`、`SymbolThemeFontFamily`；本地 `IconGridViewItemStyle`。
- **中文文本**：`选择图片`、`路径图`、`建议使用路径图或下方图标`、`不建议使用图片，会严重影响备份速度`。

### Modules/PasswordCore/IconCtl/SetPathIcon.xaml
- **用途**：路径图（SVG path）录入对话框，实时圆形预览。
- **主要视觉元素**：`luc:DialogTitle`（Title="路径图"）TitleExtension 帮助 PathButton（圆环“i”信息图标，`Help_Click` → 打开 `https://lavcode.hal.wang/usage/svgicon`）；`TextBox x:Name="TextBoxElement"`（300 宽，绑 `PathStr`，PropertyChanged 触发，Wrap，MaxHeight 100，Placeholder“请输入路径”）；预览 `Border x:Name="ResultBorder"`（100×100 圆形，BorderThickness 2，边框 SystemBaseHighColor 40%）内 3×3 网格中心 Viewbox→Path（绑 `Data`）；按钮 确定/取消（路径为空/无效时 sticky 警告“请输入路径”“路径无效”）。
- **布局结构**：ContentDialog（DefaultContentDialogStyle）→ StackPanel：输入框（上）→ 圆形预览（下，Margin 上 20）。
- **图标与主题资源**：信息图标 Path Data；`SystemBaseHighColor`、`ApplicationForegroundThemeBrush`。
- **中文文本**：`确定`、`取消`、`路径图`、`请输入路径`。

### Modules/PasswordCore/PasswordDetail.xaml
- **用途**：密码条目详情面板（主编辑区）：标题/密码/键值对/备注，只读与编辑双态，空态引导，承载生成密码教程。
- **主要视觉元素**：
  - 本地资源样式：`PartialBorder`（SecondaryAcrylicBrush 圆角区块）、`SeperatorLine`（1px 渐隐线）、`TailBtn`（LightButtonStyle）、`CopyBtn`（复制按钮，Glyph `&#xE8C8;`）；隐藏测量用 `TextBlock x:Name="CalcTextBlock"`（Opacity 0）。
  - 空态：居中 AccentButton（200 宽，Glyph `&#xE710;` + “添加”，`VM.HandleAddNew`）。
  - `wuxc:CommandBar`（PrimaryAcrylicBrush，DefaultLabelPosition=Right）主命令：删除（Icon Delete）、编辑（Icon Edit）、取消（Icon Cancel）、保存（`SaveBtn`，Icon Save），按 ReadOnly 状态互换显隐。
  - `lumpi:IconSelecter`（80×80，圆角 40，ZIndex 100 悬浮于标题区左上，只读时透明遮罩）。
  - 标题 `wuxc:TextBox x:Name="TitleTextBox"`（LightTextBoxStyle，Tag="标题"，MaxLength 100，Placeholder“请输入标题”）。
  - 密码行（4 列 auto/* /auto/auto）：`密码` 标签；显示态 TextBox / 隐藏态 PasswordBox（LightPasswordStyle，禁显隐按钮）按 `PasswordVisible` 互换（只读加透明遮罩）；显隐切换按钮（30×16 Viewbox 内睁眼/闭眼双 Path，`VM.OnPasswordVisibleChange`）；生成按钮（`PasswordGeneratorBtn`，Glyph `&#xEA80;`，仅编辑态，打开 TeachingTip）；复制按钮（CopyBtn，`VM.CopyPswd`）；教程锚点 `PasswordGeneratorPosition`（0×0）；`TeachingTip x:Name="PasswordGeneratorTip"`（Title="生成密码"，PreferredPlacement=Bottom）内容为 `local:PasswordGenerator`（`PasswordChanged` 回写）。
  - 键值对区块（`IsKeyValuePairsVisible` 时）：`ListView x:Name="ListView"`（绑 `VM.KeyValuePairs`），项：`KeyButton`（宽度随 KeyLength 80–160 动态，文本“请选择/未选择”按只读态切换，`MenuFlyout`：账号/邮箱/手机号/网址/用途（各带 PathIcon）→ 分隔线 → `自定义`（强调色）→ 分隔线 → `删除`（红））+ 值 TextBox（MaxLength 40000，LightTextBoxStyle，占位“无内容:请输入内容”）+ 复制按钮 + SeperatorLine；`AddKvpBtn`（编辑态，ToolTip“添加记录”，Glyph `&#xE710;` + “添加”）/ 只读态提示“打开编辑以添加”（Opacity 0.6）。
  - 备注区块：多行 TextBox（AcceptsReturn，Placeholder“备注”，MinHeight 100，MaxLength 100000）+ 右下复制按钮（`VM.CopyRemark`）。
- **布局结构**：根 Grid 叠放三层（CalcTextBlock / 空态添加 / 主 Grid）；主 Grid 2 行（auto CommandBar / * ScrollViewer 禁横向）→ StackPanel（Margin "20 40 20 0"）→ 3 个 PartialBorder 区块（标题+密码 / 键值对 / 备注）；IconSelecter 以 GridRowSpan=2 + ZIndex=100 悬浮。
- **图标与主题资源**：Glyph `&#xE710;`(Add)、`&#xE8C8;`(Copy)、`&#xEA80;`(Password)；Path 图标：睁眼/闭眼、账号（人形）、邮箱（信封）、手机号、网址、用途（包裹）、自定义（铅笔）；SymbolIcon Delete；`SecondaryAcrylicBrush`、`SystemBaseHighColor`、`ApplicationForegroundThemeBrush`、`SystemAccentBrush`、`PrimaryAcrylicBrush`、`LightTextBoxStyle`、`LightPasswordStyle`、`LightButtonStyle`；`BooleanConverter`、`BooleanToValueConverter`、`IsStrEmptyToValueConverter`。
- **中文文本**：`添加`、`删除`、`编辑`、`取消`、`保存`（命令栏）、`请输入标题`、`标题`、`密码`、`无密码:请输入密码`、`请输入密码`、`生成密码`、`请选择`、`未选择`、`账号`、`邮箱`、`手机号`、`网址`、`用途`、`自定义`、`删除`（菜单）、`无内容:请输入内容`、`添加记录`、`添加`、`打开编辑以添加`、`备注`。注释：“显示密码时，用输入框，因为密码框没法设置只读”“不显示密码时，用密码框”“密码框只读时，加透明层防编辑”“用于教程定位”。

### Modules/PasswordCore/PasswordGenerator.xaml
- **用途**：随机密码生成器面板（作为 PasswordDetail 的 TeachingTip 内容）。
- **主要视觉元素**：`长度` 标签 + `Slider`（绑 `VM.Length`，Min 4、Max 32、Step 1、TickPlacement=Inline）；2×2 CheckBox 网格：`小写字母` / `大写字母` / `数字` / `特殊字符`；`生成` 按钮（AccentButtonStyle，Stretch，`GenerateBtn_Click`）；提示 TextBlock（13 号，Opacity 0.7）。
- **布局结构**：StackPanel 纵向：长度行（2 列 auto/*）→ 选项 2×2 网格 → 按钮 → 提示。
- **图标与主题资源**：`AccentButtonStyle`。
- **中文文本**：`长度`、`小写字母`、`大写字母`、`数字`、`特殊字符`、`生成`、`该操作将覆盖现有密码`。

### Modules/PasswordCore/PasswordKeyValuePairCustomDialog.xaml
- **用途**：键值对“自定义”键名输入对话框。
- **主要视觉元素**：`muxc:TextBox`（占满宽，Placeholder“请输入”，MaxLength 100，双向绑 `Key`）+ 提示 TextBlock（12 号）；按钮 确定/取消。
- **布局结构**：ContentDialog（Title="自定义"，DefaultContentDialogStyle）→ StackPanel：输入框 → 提示（Margin 上 4）。
- **图标与主题资源**：`DefaultContentDialogStyle`。
- **中文文本**：`自定义`（Title）、`确定`、`取消`、`请输入`、`长度尽力短`。

### Modules/PasswordCore/PasswordList.xaml
- **用途**：当前文件夹的密码条目列表（单选/多选、拖拽排序、拖放接收、右键菜单、底部批量命令栏）。
- **主要视觉元素**：本地样式 `CmdBtnStyle`（LightButtonStyle 派生）；引导锚点 `PasswordItemPosition`（0×0 右上）；`ListView x:Name="PasswordListView"`（绑 `VM.PasswordItems`，`CanDragItems`/`CanReorderItems`/`AllowDrop`，选中/点击模式与 `PasswordListCommandBar.IsMultiSelect` 联动，事件：DragItemsStarting/Drop/DragOver/DragItemsCompleted/ItemClick/SelectionChanged）；项模板（60 高）：`lumpi:IconControl`（46×46，PrimaryAcrylicBrush 底）+ 标题 TextBlock（16 号，空显示“无标题”）+ 备注 TextBlock（12.6 号，Opacity 0.6，2 行截断）；自定义 ItemContainerStyle（`ListViewItemPresenter` 重写：强调色 SystemAccentBrush2–5 各状态背景 + Reveal 边框 + 完整视觉状态组）；`MenuFlyout`（Opened 时捕获目标项）：添加（SymbolIcon Add）、移动（SymbolIcon MoveToFolder）、分隔线、删除（红，SymbolIcon Delete）；1px 分隔 Border；`local:PasswordListCommandBar x:Name="PasswordListCommandBar"`（40 高，`IsSelectAll`/`IsItemSelected` 联动，OnSelectAll/OnMoveTo/OnAdd/OnDelete）。
- **布局结构**：UserControl → Grid 3 行（* 列表 / 1px 分隔 / 40 命令栏）；项模板 2 列 Grid（auto 图标 / * 标题+备注 2 行）。
- **图标与主题资源**：SymbolIcon Add/MoveToFolder/Delete；`PrimaryAcrylicBrush`、`SecondaryAcrylicBrush`；`SystemAccentBrush2/3/4/5`、`ListViewItemCheckBrush/CheckBoxBrush/CheckMode`、`ListViewItemDragThemeOpacity/Background/Foreground`、`ListViewItemDisabledThemeOpacity`、焦点/Reveal 系列、`LightButtonStyle`。
- **中文文本**：`无标题`（空标题占位）、`添加`、`移动`、`删除`（右键菜单）。

### Modules/PasswordCore/PasswordListCommandBar.xaml
- **用途**：列表底部批量操作栏（“+”添加 ↔ 全选/移动/删除 切换，带缩放动画）。
- **主要视觉元素**：`MultipleButton`（40 宽列，LightButtonStyle，Glyph `&#xE762;` 复选框，ToolTip 随 `IsSelectAll` 显示“全选/取消全选”，内嵌缩放动画 `MultipleButtonScaleAnimation` 1→1.2→1）；`AddButton`（第 3 列铺满，SymbolIcon Add，ToolTip“添加”，显隐动画 `AddButtonOpenAnimation`/`AddButtonHideAnimation` 缩放 0↔1）；`CommandBarGrid`（叠放同列，显隐动画）：全选按钮（Glyph `&#xE8B3;` + “全选/取消全选”）、移动按钮（Glyph `&#xE8DE;` + “移动”，IsEnabled/Opacity 随 `IsItemSelected`）、删除按钮（Glyph `&#xE74D;` + “删除”），3 列 + 2 条 1px 分隔。
- **布局结构**：UserControl → Grid 2 行（1px 亚克力上边 / *）→ 第 2 行 3 列（40 入口 / 1px / * 内容列，AddButton 与 CommandBarGrid 叠放互斥）；动画经 `Microsoft.Xaml.Interactivity` EventTriggerBehavior + `StartAnimationAction`（`VisualExtensions.NormalizedCenterPoint=0.5` 居中缩放）。
- **图标与主题资源**：Glyph `&#xE762;`(Checkbox)、`&#xE8B3;`(SelectAll)、`&#xE8DE;`(MoveToFolder)、`&#xE74D;`(Delete)；SymbolIcon Add；`SymbolThemeFontFamily`、`SecondaryAcrylicBrush`、`LightButtonStyle`；`BooleanToValueConverter`；Toolkit Animations（ScaleAnimation）。
- **中文文本**：`取消全选`/`全选`（两态互换）、`添加`（ToolTip）、`移动`、`删除`。

### Modules/PasswordCore/PasswordMoveToDialog.xaml
- **用途**：将选中密码“移动至”其他文件夹的选择对话框。
- **主要视觉元素**：`lucv:DialogTitle`（Title="移动至"）TitleExtension 副标题“请选择目标文件夹”（11 号，Opacity 0.6）；`ListView`（280 宽内，绑 `VM.FolderItems`，`SelectedItem=VM.SelectedFolder`，单选；项模板 40 高 2 列：`lumpi:IconControl` 30×30（PrimaryAcrylicBrush 底）+ 名称 TextBlock（15 号，空显示“标题”，截断））；空态 TextBlock“暂无其他文件夹”（Opacity 0.5，按 `NumCompareConverter` 计数互斥显隐）；按钮 确定/取消。
- **布局结构**：ContentDialog（DefaultContentDialogStyle）→ 280 宽 Grid：ListView 与空态文字叠放互斥。
- **图标与主题资源**：`PrimaryAcrylicBrush`、`DefaultContentDialogStyle`；`NumCompareConverter`、`IsStrEmptyToValueConverter`。
- **中文文本**：`确定`、`取消`、`移动至`、`请选择目标文件夹`、`标题`（空名占位）、`暂无其他文件夹`。

## 10. 同步与备份（5，`Modules/SqliteSync/View/`）

### Modules/SqliteSync/View/SyncDialog.xaml
- **用途**：备份与恢复对话框（网盘备份 + 文件备份，各 3 种策略；合并规则说明）。
- **主要视觉元素**：`lucv:DialogTitle`（Title="备份与恢复"）TitleExtension 内 3 个 `huc:PathButton`：① ToolTip“历史记录”（文件夹+时钟 Path，`History_Click`）② ToolTip“WebDav设置”（用户+圆环 Path，`DavSetting_Click`）③ ToolTip“密码设置”（锁+钥匙 Path，`PasswordSetting_Click`）；`Grid x:Name="Container"`（380 宽，2 列 */20/* × 2 行 */auto）：左列 `DavTitle`“使用网盘备份”（Bold）+ 3 按钮（`RemoteMergeBtn`“与云端合并” AccentButtonStyle、`DavToLocalBtn`“云端覆盖本地”、“本地覆盖云端”）；右列 `FileTitle`“使用文件备份”（Bold）+ 3 按钮（“与文件合并” AccentButtonStyle、“文件导入覆盖”、“导出为文件”）；底部跨列：`MergeRules` 按钮（LightButtonStyle，Content“备份合并规则”，强调色前景）+ `TeachingTip x:Name="MergeRulesTeachingTip"`（4 条规则 RichTextBlock）；首次打开触发新手引导（`SyncTaught`，指向 Container）。
- **布局结构**：ContentDialog → DialogTitle → Container Grid（左网盘 3 按钮 / 右文件 3 按钮 / 底部合并规则）。
- **图标与主题资源**：3 段 Path Data（文件夹+时钟 / 用户+圆环 / 锁+钥匙）；`DefaultContentDialogStyle`、`AccentButtonStyle`、`LightButtonStyle`、`SystemAccentBrush`。
- **中文文本**：`备份与恢复`、`历史记录`、`WebDav设置`、`密码设置`、`使用网盘备份`、`与云端合并`、`云端覆盖本地`、`本地覆盖云端`、`使用文件备份`、`与文件合并`、`文件导入覆盖`、`导出为文件`、`备份合并规则`（按钮+Tip 标题）、`1、删除曾经删除过的记录。不管是在备份介质中删除，还是在本地被删除，合并后该文件夹或密码都不会存在。`、`2、找到二者都存在的文件夹或密码，根据最后编辑日期，选择较晚的作为最终结果。`、`3、找到二者不同时存在的文件夹或密码，添加至最终结果。`、`4、合并后，本地和云端（或文件）都会更新，本地先前的内容会备份至"历史记录"，可随时导出或删除。`

### Modules/SqliteSync/View/LoginDialog.xaml
- **用途**：WebDAV 设置对话框（网盘类型/网址/账号/密码 + 帮助）。
- **主要视觉元素**：`lucv:DialogTitle`（Title="WebDav 设置"）TitleExtension：帮助 `PathButton x:Name="HelpBtn"` + `TeachingTip x:Name="WebDavHelpTeachingTip"`（Title="WebDav帮助"，3 段：可使用什么网盘/如何获取账号/使用费用，含 WebDAV 百科与坚果云官网 Hyperlink）；表单 Grid（300 宽，2 列 auto/* × 4 行）：`网盘类型` + ComboBox（绑 `VM.CloudItems`/`VM.SelectedCloud`，项显示 `CloudItem.Name`）；`网址` + `UrlTextBox`（仅 `CloudType=Other` 时显示，Placeholder“支持WebDAV的地址”）；`账号` + `AccountTextBox`（Placeholder“网盘账号”）；`密码` + `AccountPasswordBox`（Placeholder“网盘密码”）；按钮 完成/取消（`LayoutDialog_PrimaryButtonClick`，URL 非法时 sticky“WebDAV地址格式不正确”）。
- **布局结构**：ContentDialog → DialogTitle → 4 行 2 列表单。
- **图标与主题资源**：问号 Path Data；`DefaultContentDialogStyle`；`IsEqualConverter`；本地 `Label` 样式（右对齐居中）。
- **中文文本**：`完成`、`取消`、`WebDav 设置`、`WebDav帮助`、`可使用什么网盘？`、`只要是支持`、`WebDAV`（链接）、`的网盘都支持同步`、`国内推荐坚果云`、`如何获取账号?`、`以坚果云为例，在`、`坚果云官网`（链接）、`注册账号即可`、`使用费用`、`本软件完全免费无广告，无附加收费产品`、`但某些网盘可能会收费，与本软件无关`、`网盘类型`、`网址`、`支持WebDAV的地址`、`账号`、`网盘账号`、`密码`、`网盘密码`。

### Modules/SqliteSync/View/HistoryDialog.xaml
- **用途**：备份本地记录（历史库）对话框，DataGrid 列表。
- **主要视觉元素**：`lucv:DialogTitle`（Title="备份本地记录"）TitleExtension 帮助 PathButton（问号图标，`Help_Click` → sticky“仅记录本地\n不记录 云端 和 导出文件”）；`controls:DataGrid`（绑 `VM.HistoryItems`，单选择、只读、AutoGenerateColumns=False）5 列：`备份时间`（DataGridTextColumn 绑 `FileName`，`DateParseConverter` yyMMddHHmmssff→yyyy-MM-dd HH:mm:ss）、`文件夹数量`（`FolderCount`）、`密码数量`（`PasswordCount`）、`文件大小(KB)`（`Size`）、操作列（DataTemplate：`导出` 按钮 AccentButtonBackground/Foreground `Export_Click` + `删除` 按钮 红底白字 `Delete_Click`）。
- **布局结构**：ContentDialog → DialogTitle → Grid → DataGrid。
- **图标与主题资源**：问号 Path Data；`DefaultContentDialogStyle`、`AccentButtonBackground`、`AccentButtonForeground`、`LightButtonStyle`；`DateParseConverter`。
- **中文文本**：`备份本地记录`、`备份时间`、`文件夹数量`、`密码数量`、`文件大小(KB)`、`导出`、`删除`。

### Modules/SqliteSync/View/SyncFileHandler.xaml
- **用途**：文件保存操作栏（以文件方式打开 `.lc` 且有修改时，显示于标题栏）。
- **主要视觉元素**：`Border`（Visibility 绑 `IsDbChanged`）内 `保存` 按钮（AccentButtonStyle，Stretch，Padding "6 0"，`UpdateToFile_Click`）+ `另存为` 按钮（AccentButtonStyle，Margin "10 0 0 0"，`SaveAs_Click`）。
- **布局结构**：UserControl（Visibility 绑 `OpenedFile` 非空，Margin "0 2"）→ Border → 横向 StackPanel：保存 → 另存为。
- **图标与主题资源**：`AccentButtonStyle`；`IsNullConverter`、`BooleanConverter`。
- **中文文本**：`保存`、`另存为`。代码内文案：`当前备份文件已经被编辑，但未保存，确认退出？` / `文件未保存` / `保存并退出` / `不保存退出` / `点错了`、`文件打开失败\n窗口将在5秒后自动关闭`、`密码正确，自动打开`、`正在清理`、`保存完成`。

### Modules/SqliteSync/View/Validator.xaml
- **用途**：备份密码设置/验证对话框（设置一次后自动验证）。
- **主要视觉元素**：`PasswordBox x:Name="PasswordBox"`（绑 `InputPassword`，Placeholder“请输入同步密码”）；说明 TextBlock×2（12 号）。
- **布局结构**：ContentDialog（Title="备份密码"，按钮 确定/取消，`LayoutDialog_PrimaryButtonClick`：空值 sticky“请输入密码”；长度 6–32 校验 sticky“密码长度在 6-32 之间”；验证失败“密码错误”）→ StackPanel（200 宽，左对齐垂直居中）。
- **图标与主题资源**：`DefaultContentDialogStyle`；本地空 `Label` 样式。
- **中文文本**：`备份密码`、`确定`、`取消`、`请输入同步密码`、`加密文件的密码，防止同步文件泄露`、`设置一次，自动验证`。

## 11. 主壳（4，`Modules/Shell/`）

### Modules/Shell/ShellPage.xaml
- **用途**：应用主壳页（标题栏 + 文件夹/搜索行 + 列表|详情双栏）。
- **主要视觉元素**：`local:BackSvg`（跨 3 行铺底）；标题栏 Grid（`PrimaryAcrylicBrush`，4 列 48/* /auto/200）：`lucv:Logo` / `huc:TitleBar`（4 列内 Grid：`local:Version` 左 + 已打开文件名 TextBlock 右（15 号斜体 Opacity 0.4，绑 `OpenedFile.Name`，空时隐藏））/ `lusv:SyncFileHandler x:Name="SyncFileHandler"`（Lazy，`OnLoaded=LoadUI`）/ `local:Commands`（`IsSearchOpen` 双向绑）；`hluvp:FolderList x:Name="FolderList"`（Lazy，搜索打开时隐藏）与 `lus:SearchBar x:Name="SearchBar"`（Lazy，叠放互斥）；内容区 3 列（* MinW 300 / 8 / 2*）：`hluvp:PasswordList x:Name="PasswordList"`（Lazy）/ `mtuc:GridSplitter`（8 宽，`SystemAccentColor` 50% 背景，中心 glyph `&#xE769;` 提示图标）/ `hluvp:PasswordDetail x:Name="PasswordDetail"`（Lazy）。
- **布局结构**：Page（`BackdropMaterial`）→ 根 Grid 3 行（32 标题栏 / auto 文件夹或搜索行 / * 内容区双栏）。
- **图标与主题资源**：`PrimaryAcrylicBrush`、`SystemAccentColor`（Splitter 50%）、`SymbolThemeFontFamily`（`&#xE769;`）；`BooleanConverter`、`IsNullConverter`；`BackdropMaterial`。
- **中文文本**：无。

### Modules/Shell/Commands.xaml
- **用途**：标题栏右侧菜单按钮组（注释“顶部的菜单”）。
- **主要视觉元素**（横向 StackPanel，5 个 `huc:PathButton`，间距 16）：搜索（放大镜 Path，ToolTip“搜索”，`SearchBtn_Click`，`IsSearchVisible` 反显）、设置（齿轮 Path，ToolTip“设置”，`SettingBtn_Click`，仅文件启动时显示）、通知（喇叭 Path，ToolTip“通知”，`NoticeBtn_Click`）、GitHub（Octocat Path，ToolTip“GitHub”，Flyout 内嵌 `lumg:GitInfo` Lazy，`GitFlyout_Opened`）、云同步（云+箭头 Path，ToolTip“云同步”，`Sync_Click`，`IsSyncVisible` 反显——仅 Sqlite 模式且非文件启动）。
- **布局结构**：横向 StackPanel 5 按钮。
- **图标与主题资源**：5 段矢量 Path Data（放大镜/齿轮/喇叭/Octocat/云箭头）；`BooleanConverter`。
- **中文文本**：`搜索`、`设置`、`通知`、`云同步`（ToolTip；GitHub 为英文）。

### Modules/Shell/BackSvg.xaml
- **用途**：应用背景装饰（“山峰”剪影 + 主题标注）。
- **主要视觉元素**：`Viewbox`（UniformToFill，底边居中，Visibility 绑 `ImgVisible`）内 1600×900 Grid：12 个三角形 Path（三点闭合），填充 `SystemAccentColor`，不透明度分档 0.10/0.15/0.16/0.18/0.20/0.22/0.22/0.23/0.24/0.28/0.30/0.30；右下角 TextBlock（12 号，`ThemeForegroundBrush`，Opacity 0.3，Margin 右 20 下 10）。
- **布局结构**：UserControl → 根 Grid 叠放：Viewbox 背景 + 角落文字。
- **图标与主题资源**：`SystemAccentColor`（12 处）、`ThemeForegroundBrush`。
- **中文文本**：`主题跟随系统`。

### Modules/Shell/Version.xaml
- **用途**：标题栏左侧版本号（“Lavcode v{版本}（渠道）”）。
- **主要视觉元素**：TextBlock 3 个 Run：`Lavcode ` + `v` + 版本字符串；可选 Border 内 TextBlock（`IsProviderVisible` 时）：`（` + Provider（`ProviderConverter` 转换）+ `）`。
- **布局结构**：UserControl（垂直居中，Margin 左 10，15 号斜体，Opacity 0.4，`PivotTitleFontFamily`）→ 横向 StackPanel：主文本 + 括号渠道。
- **图标与主题资源**：`PivotTitleFontFamily`；`BooleanConverter`、`ProviderConverter`。
- **中文文本**：无（仅全角括号）。

## 12. 组件装配关系（重建参考）

```
ShellPage ─ BackSvg + Logo + TitleBar[Version, 文件名, SyncFileHandler, Commands]
          ─ FolderList ⇄ SearchBar
          ─ PasswordList ─ PasswordListCommandBar
          ─ GridSplitter
          ─ PasswordDetail ─ IconSelecter + PasswordGenerator(Tip) + PasswordKeyValuePairCustomDialog
Commands ── Flyout(GitInfo[Icon×3]) / SettingSplitView(Rating) / SyncDialog
SyncDialog ─ LoginDialog(WebDav) + HistoryDialog + Validator + DavSyncHelper/FileSyncHelper
FolderList ─ FolderEditDialog(IconSelecter) / PasswordMoveToDialog
PasswordList ─ PasswordMoveToDialog / PasswordListCommandBar
SetPathIcon ← IconSelecter（路径图按钮）
HelpDialog ─ Rating / FeedbackDialog ─ MarkdownPreview
```

- 懒加载模式：`Lazy`（`DeferLoadStrategy`）+ `FindName` 触发初始化（PasswordList/PasswordDetail/FolderList/SearchBar/SyncFileHandler/GitInfo/Rating 均如此）。
- 消息总线：`Microsoft.Toolkit.Mvvm` 的 `StrongReferenceMessenger`（消息名：`FolderSelected`、`Search`、`AddNewPassword`、`OnDbRecovered`、`OnGitHubNotify`/`OnGiteeNotify`）。
- 对话框统一模式：`ContentDialog` + `DialogTitle` + `QueueAsync<T>()`（HTools 扩展，返回 `IResultDialog<T>.Result`）。
- 新手引导锚点：0×0 透明 `Border`（`AddButtonPosition`、`PasswordItemPosition`、`EditBtnPosition`、`PasswordGeneratorPosition`）供 TeachingTip 定位。

## 13. 统计

| 分组 | 文件数 |
|---|---|
| 应用根 + 资源（App/Colors/Styles） | 4 |
| 公共控件（Controls/） | 5 |
| 认证登录（Auth/） | 4 |
| 首次使用（FirstUse/） | 2 |
| 反馈（Feedback/） | 4 |
| Git（Git/） | 2 |
| 帮助/通知/评分/搜索/设置 | 5 |
| 密码核心（PasswordCore/，含 IconCtl） | 11 |
| 同步备份（SqliteSync/View/） | 5 |
| 主壳（Shell/） | 4 |
| **合计** | **46** |

> 所有 XAML 均已逐一完整精读；每个文件的中文文本原文已逐条列出，可直接用于 Rust GUI 的文案与布局还原。