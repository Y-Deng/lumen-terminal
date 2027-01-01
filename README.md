# Lumen Terminal

**Lumen 是面向编程和科研写作的原生图形终端。** 打开窗口就能使用 Shell。你可以在一个窗格里用 Neovim 写论文，在另一个窗格里运行计算，按 `Alt+F` 呼出 Lcode 讨论结果。公式、表格和插图显示在编辑或对话的位置，光标仍由终端程序控制。

[快速开始](#快速开始) · [常用操作](#常用操作) · [编辑和预览](#编辑和预览) · [在回复与文件间往返](#在回复与文件间往返) · [插件](#插件) · [从源码开发](#从源码开发)

## 快速开始

### Windows x64

运行 **Lumen-Setup-0.1.0-alpha.20-windows-x64.exe**，默认安装到当前用户的 `%LOCALAPPDATA%\Programs\Lumen`。宿主和安装器列出的组件均可离线安装，无需旧版本或管理员权限。核心安装包含终端、Neovim、LazyVim、原生排版、工作区和插件管理。完整安装另含 Yazi 与 Lcode，后续可分别选装。Pi 插件源码随核心提供，引擎首次使用前需[单独安装](#试用-pi)。

重新运行安装程序可添加、取消勾选或修复组件。在 Lumen 中运行 `lumen component list` 查看组件，`lumen doctor` 检查所选组件的文件是否齐全、大小是否符合清单。Windows PDF 使用系统 PDF 接口。TikZ 另需安装 TeX Live 或 MiKTeX 并提供 pdflatex。

在开始菜单启动 Lumen Rune。也可用 PowerShell 指定首个窗格的工程目录。

~~~powershell
& "$env:LOCALAPPDATA\Programs\Lumen\Lumen-Rune.exe" --cwd "D:\work\paper"
~~~

以下示例假定已装对应组件。退出工具后仍可在原来的窗格继续工作。

| 命令 | 用途 |
| --- | --- |
| `nvim "$env:LUMEN_HOME\sample.md"` | 打开随包示例。把光标移入公式查看源码，移出后查看排版。用 `:q` 退出。 |
| `nvim .\main.tex` | 继续使用 LaTeX 语法编辑论文。普通正文默认保持编辑器的字体和换行。 |
| `nvim .\paper.pdf` 或 `nvim .\plot.png` | 在编辑器中打开独立查看器。用 `q` 关闭预览。 |
| `yazi` | 浏览目录并预览文件。用 `q` 退出并切到浏览位置，用 `Q` 保留进入前的工作目录。 |
| `lumen plugin run pi` | 在当前窗格使用独立的 Pi 客户端，首次使用请先[安装插件与引擎](#试用-pi)。 |
| `lcode` | 在当前窗格启动带原位排版的 OpenCode。可用 `/exit` 返回 Shell。模型和登录需要可用的 OpenCode 配置。 |

### 平台与验证范围

| 平台 | 当前范围 | 说明 |
| --- | --- | --- |
| Windows x64 | 本地 `0.1.0-alpha.20` 体验构建 | [打包及 Windows 验收](apps/lumen-rune/README.md#源码复现)。按组件装配当前源码和锁定的上游依赖。 |
| macOS | 有应用装配和测试脚本 | [macOS 构建](platforms/macos/README.md)。本次未在 Mac 上复验，应用包不含 Windows 版 Lcode。 |
| Linux x86_64 | 有运行文件装配和检查脚本 | [Linux 构建](platforms/linux/README.md)。本次未在 Linux 桌面验收。 |

三个平台共用 Rune 前端和核心库。平台包所带的外部工具、字体和输入法支持可能不同。下文按 Windows 默认键位说明。

## 常用操作

| 操作 | 键鼠 |
| --- | --- |
| 左右分屏、上下分屏 | `Alt+N`、`Alt+D`。浮动层打开时，`Alt+N` 会再开一个浮窗。 |
| 调整大小 | 将鼠标停在平铺窗格的分隔线上，出现调整光标后按住左键拖动。嵌套分屏只调整选中的分隔线。 |
| 平铺导航 | `Alt+H/J/K/L` 分别向左、下、上、右移动焦点，也可以用 `Alt+方向键`。到达边缘后停留在当前窗格。 |
| 浮窗切换 | `Alt+F` 显示或隐藏浮动层，进程继续运行。`Alt+H/K` 或 `Alt+左/上` 向前循环，`Alt+J/L` 或 `Alt+下/右` 反向循环。 |
| 放大当前窗格、还原 | `Alt+Z` |
| 新标签、切换标签 | `Ctrl+Shift+T` 或 `Ctrl+T` 后按 `N`。`Ctrl+T` 后按 `H` / `L` 切换，也可在标签栏滚动。 |
| 选取文本 | 在终端按住左键拖动，双击选词，三击选行。`Esc` 取消选区。 |
| 复制、粘贴 | `Ctrl+Shift+C` 优先复制选区，没有选区时复制当前屏幕文本。`Ctrl+Shift+V` 粘贴。`Ctrl+C` 保留给前台程序。 |
| 在启用了鼠标的程序里选择 | 普通点击和拖动交给程序。按住 `Shift` 拖动可改用终端选区。Lcode 的矢量段落、公式和表格按整块复制。若有原文无法找回，程序会提示并保留剪贴板原有内容。 |
| 缩放、复原 | `Ctrl++`、`Ctrl+-` 或 `Ctrl+滚轮` 调整显示大小，`Ctrl+0` 复原。 |
| 设置与布局 | `Ctrl+,` 打开设置。可调整字体、缩放、滚动和显示选项。`Tab` 切换设置页。 |
| 阅读、返回 | `Ctrl+Shift+M` 打开当前缓冲区的只读快照，`Esc` 返回。 |
| 关闭窗格 | 在 Shell 执行 `exit`。最后一个窗格结束时关闭所在标签，所有标签关闭后退出。 |

### Zellij 风格的窗格和标签操作

先按组合键并松开，再按第二个键。例如，`Ctrl+P` → `D` 在下方分屏。方向键可代替 `H/J/K/L`。**在 Neovim、Yazi 等使用备用屏幕的程序及 Lcode 中，`Ctrl+P/H/N` 保留给程序。** 此时用 `Ctrl+Shift+P/H/N` 操作 Lumen，这组组合键在普通 Shell 中也可用。

| 入口 | 后续按键 | 效果 |
| --- | --- | --- |
| `Ctrl+P` 窗格 | `N` / `R` / `D` | 在当前层新建，或明确向右、向下平铺分屏 |
| `Ctrl+P` 窗格 | `H/J/K/L`、`P` 或 `Tab` | 按方向选中，或循环选择同一层窗格。加 `Shift` 可反向循环 |
| `Ctrl+P` 窗格 | `W` / `E` / `F` | 显隐浮窗、当前窗格在浮动和平铺间转换、放大或还原。至少保留一个平铺窗格 |
| `Ctrl+T` 标签 | `N` / `H` / `L` / `1–9` | 新建、上一个、下一个或按编号跳转 |
| `Ctrl+P` 或 `Ctrl+T` | `X` | 分别关闭当前窗格或整个标签。确认框显示后，按 `Enter` 确认或 `Esc` 取消 |
| `Ctrl+H` 移动 | `H/J/K/L` | 平铺时与相邻窗格交换位置，焦点跟随原进程。浮动时移动当前浮窗 |
| `Ctrl+H` 移动 | `Tab` / `Shift+Tab` | 与下一格或上一格交换。浮窗交换位置和大小，焦点仍在原进程 |
| `Ctrl+H` 移动 | `0` | 浮动时将本标签的全部浮窗恢复为自动叠放 |
| `Ctrl+N` 调整大小 | `H/J/K/L`、`+` / `-` | 平铺时移动对应轴的分隔线，加减键改变最近分屏的大小。浮窗用 `H/L` 调宽度、`K/J` 调高度，加减键同时调整两者 |
| `Ctrl+G` 透传 | 再按 `Ctrl+G` 退出 | 将 Lumen 收到的快捷键通过终端发送给当前程序，包括 `Ctrl+T`、`Alt+N` 和 `Alt+F`。原有终端编码和系统保留键限制仍适用 |

窗格和标签模式执行一次后返回。移动和调整大小可连续操作，按 `Esc`、`Enter` 或再次按入口组合键结束。当前模式和可用按键显示在底栏，隐藏底栏时显示在顶栏。

**用鼠标整理浮窗**　拖标题栏移动，拖任意边或角缩放。点击露出的标题栏置顶。手动调整后浮窗记住相对位置，`Alt+F` 收起再打开、在浮窗之间切换均保留位置。按 `Ctrl+Shift+S` 保存整个窗口的布局，下次可在设置中恢复。

关闭整个窗口时，Lumen 会显示将要关闭的会话数。按 `Esc` 取消，按 `Enter` 确认。Shell 自行退出时无需确认。

在 **设置 → 窗口与布局** 保存当前布局。每个窗口最多 32 个会话，可分布在最多 32 个标签中。保存内容包括活动标签、分屏比例和浮动结构。请另行保存编辑内容，布局不会记录进程、命令、工作目录或历史输出。

- **恢复已保存布局** 通常会追加标签并保留已有会话。如果保存了 32 个会话，可以在刚启动、尚未输入的首个 Shell 中恢复。若超出上限，程序会提示并保持当前布局。
- **启动时恢复已保存布局** 默认关闭。开启后，下次启动直接按最后一次手动保存的布局打开 Shell。读取失败会打开普通 Shell。`--document` 仍优先打开指定文件。

Windows 下显示设置和布局默认保存在 `%LOCALAPPDATA%\LumenRune\display.json` 和同目录的 `layout.json`。并排放置的版本可能共用这两份设置。alpha.14 及更早版本会使用自动叠放，alpha.13 及更早版本不支持超过 16 个标签的布局，若需要切回旧版，请先备份旧布局。

## 编辑和预览

### Neovim

- **局部预览**。Markdown 和 TeX 的普通文字留在终端网格中。公式、标题、表格、插图、已解析的引用和支持的文字样式会就地预览。进入元素时展开该处源码，移出后恢复。标题、表格等按块处理。
- **公式输入**。在 Markdown 或 LaTeX 文件中输入 `$` 会自动配对。没有补全菜单时，可在右侧定界符前按 `Tab` 跳出。沿用 `$...$`、`$$...$$`、`\(...\)` 和常用公式环境。无需将文稿改写为 Typst。
- **图片和 PDF**。用 `+` / `-` 缩放，`0` 适应窗口，`q` 关闭。PDF 支持 `n` / `p`、`PageDown` / `PageUp` 翻页和 `gp` 跳页。图片支持 `h j k l` 平移，`P` 暂停或继续动图。
- **控制排版**。`:LumenToggle` 切换预览，`:LumenRefresh` 刷新，`:LumenErrors` 查看诊断。需要整段排版时用 `:LumenProse` 切换当前缓冲区，再执行一次恢复局部预览。

数学排版由本地 Typst 工作进程完成。转换器只支持一部分 LaTeX 命令，复杂宏包和自定义环境仍应以原始编译结果为准。没有编号信息的引用可能显示为源码。更多示例见 [Rune 使用说明](apps/lumen-rune/README.md)。

### Lcode

`lcode` 使用带 Lumen 显示适配的 OpenCode TUI。输入框、流式回复、命令面板和会话导航仍由 OpenCode 管理。Lumen 在回复原处绘制支持的段落、数学公式和表格，并显示可用的图片预览。`Shift+Enter` 换行，`Enter` 提交。窗口管理快捷键由 Lumen 处理。

## 在回复与文件间往返

例如，工程根目录有 `.git`，文稿在 `edit/report.md`，另一个窗格在 `chat/`。两个窗格可以处于不同子目录，需在**同一个 Lumen 窗口**内。非 Git 工程可以在共同根目录添加空文件 `.lumen-root`。

1. 在 `edit/` 执行 `nvim report.md`。打开浮窗或新标签，在 `chat/` 执行 `lcode`。
2. 在 Neovim 里用 `v` 选择文字，依次按 `Space c o c`。文件路径、行列范围和选中文字追加到 Lcode 草稿，保留之前的输入。普通模式下默认取当前行。确认后再自行提交。
3. 当可见回复包含 `edit/report.md:3:5` 或 `edit/report.md#L3C5` 时，按 `Alt+O`，在列表中选中引用并按回车。Lumen 会聚焦已运行的 Neovim 并定位到第 3 行第 5 列。只有行号时从第 1 列开始。
4. 在 Neovim 普通模式依次按 `Space c o r`，返回原来的 Lcode 窗格和回复位置。也可以执行 `:LcodeReturn`。

`Space` 是随包配置的 Leader。若自定义键位覆盖了映射，可用 `:LcodeSend`、可视选区的 `:'<,'>LcodeSend` 和 `:LcodeReturn`。有多个匹配目标时按提示选择。发送前请关闭 Lcode 的对话框并回到普通输入模式。选区可能包含未保存的内容，请在提交给模型前检查草稿。

## 插件

在 Lumen 内按 `Ctrl+,` → **插件** 查看版本、命令、权限、依赖和最近一次异常退出。复制本地插件目录的完整路径，点击安装或更新，核对清单后确认。设置界面也支持停用、恢复、回滚、卸载和应用剪贴板中的 `键=值`。可执行进程插件以当前用户身份运行，**请只安装读过或信任的代码**。敏感凭据不要放到插件设置中。

### 原生 GUI 插件

alpha.20 支持只包含两个 JSON 文件的界面插件。宿主直接绘制正文、公式、PNG、表格、可筛选列表和按钮。可以在项目之外用[独立 SDK](integrations/sdk/README.md) 创建和打包插件。Python 只在制作阶段使用，安装后可直接从 Lumen 运行。以下命令从 Windows SDK 解压根目录或已安装的 Lumen 根目录执行，使用两个新目录。

~~~powershell
python .\sdk\lumen_gui.py init "$HOME\labboard-src"
python .\sdk\lumen_gui.py build "$HOME\labboard-src" "$HOME\labboard"
~~~

打开 Lumen 终端运行以下命令。输入 Muon、按 Tab 和 Esc 可依次验证筛选、切页和返回 Shell。

~~~powershell
lumen plugin install "$HOME\labboard"
lumen plugin run labboard
~~~

声明式插件不能执行脚本、启动进程、读取工程或请求网络。可信进程插件可以用同一份 GUI 协议和 Python 的 display.gui()，在设置里可单独撤销和恢复由宿主提供的接口权限。这些开关不会限制普通程序的操作系统权限。可在启动 Lumen 前设置 LUMEN_GUI_ONLY=1，只允许插件管理器启动声明式 GUI。应用启动器也受限制，日常使用 Yazi、Lcode 或 Pi 时保持默认设置即可。

### 独立安装和更新

alpha.19 已分离插件宿主。使用本地插件只需要发行包、可信的插件目录和插件声明的运行环境。在 PowerShell 依次执行下面的命令。示例中的两个路径表示同一插件的不同版本，`sample` 是示例 ID，`analyze` 是示例命令。将它们换成实际值，或直接使用后面的随包统计示例。

~~~powershell
lumen plugin inspect C:\MyPlugins\sample-v1
lumen plugin install C:\MyPlugins\sample-v1
lumen plugin run analyze
lumen plugin update C:\MyPlugins\sample-v2
lumen plugin rollback sample
lumen plugin remove sample
~~~

升级需要相同 ID 和更高版本。先关闭使用该插件的所有窗格。宿主保留一个可回退版本，卸载保留独立数据与配置。安装目录里的宿主文件不需要修改。[Windows 验收脚本](platforms/windows/test-plugins.ps1) 可在隔离目录核验各阶段的哈希。

### 试用 Pi

Pi 与 Lcode 可分别使用。核心安装已带 Pi 插件源码。请先准备 Python 3.10+、Node.js 22.19+ 和 npm，在 Lumen 的 PowerShell 中执行以下命令。安装引擎时需要访问 npm 或已有完整缓存。

~~~powershell
lumen plugin install "$env:LUMEN_HOME\examples\plugins\pi"
lumen plugin run pi --setup
lumen plugin run pi
~~~

Pi 使用自己的模型、登录信息和会话。新用户可先运行 `lumen plugin run pi --login`，在 Pi 中执行 `/login`，退出后再启动插件。按 `Alt+O` 跳转到同一工程的 Neovim，按 `Space c o r` 返回，选中文字后按 `Space c o c` 追加到草稿。默认只启用读取工具，`--agent` 允许模型写文件和执行命令。仅在可信目录使用。详见 [Pi 使用和验证指南](docs/plugin-development/pi.md)。

### 试用选区统计

此示例只需用户自行提供 Python 3.10+，无需 pip。若系统未在 PATH 上提供 Python，可从设有 `LUMEN_PYTHON` 的环境启动 Lumen，值为解释器绝对路径。下面的命令在 Lumen 的 PowerShell 中执行。

~~~powershell
$example = Join-Path $env:LUMEN_HOME 'examples/plugins/science'
lumen plugin inspect $example
lumen plugin install $example
lumen plugin list
nvim
~~~

在新缓冲区输入 `2, 4, 6, 8`，按 Esc 后用 `V` 选中这行，再按 **Alt+Shift+M**。浮窗显示样本数、均值 5 和样本标准差 2.58199。按 Enter 关闭浮窗。公式放在 Neovim 的 `l` 寄存器中，按 Esc 再输入 `"lp` 可粘贴，源文件不会自动修改。

| 操作 | 命令 |
| --- | --- |
| 查看命令及诊断 | `lumen plugin help`、`lumen plugin doctor` |
| 在当前 Shell 运行已安装命令 | `lumen plugin run COMMAND`。Yazi 和 Lcode 还可用 `yazi`、`lcode` |
| 启用、停用和移除 | `lumen plugin enable science`、`lumen plugin disable science`、`lumen plugin remove science` |
| 从更高版本的本地目录更新并选择回退 | `lumen plugin update DIR`、`lumen plugin rollback science` |
| 恢复安装器已提供的官方插件 | `lumen plugin install yazi` 或 `lumen plugin install lcode` |

卸载保留用户设置与数据。安装器提供的组件可通过管理器注销，若需回收安装文件，请退出 Lumen 重新运行 Setup 并取消勾选对应组件。首次添加未安装的官方组件也可使用同一离线安装器。没有在线插件市场。

[插件清单和兼容性](docs/plugin-api/manifest.md) · [SDK 和示例](docs/plugin-development/editor.md) · [权限边界](docs/plugin-api/README.md) · [架构图](ARCHITECTURE.md) · [性能测量](docs/performance/README.md)

## 从源码开发

本次 alpha.20 开发分支为 `feature/rune-alpha20`，尚未合并至主分支。准备 Git、Node.js 22+、rustup 以及平台编译工具。在 Windows 上使用 PowerShell 7 和 MSVC 工具链。

```sh
rustup toolchain install 1.99.1 1.91.1
npm run check
npm test
npm run build
npm start
```

无需安装 npm 依赖。首次准备会获取固定版本的 Rune 源码。已有缓存时可用 `node apps/lumen-rune/prepare.mjs --offline` 检查。`npm run build` 编译 GUI 和预览进程。`npm start -- --runtime-dir "/absolute/path/to/runtime"` 可借用完整的运行目录。Windows 的 `npm run setup:windows` 自动获取打包工具及锁定依赖并生成安装程序，详见[源码复现](apps/lumen-rune/README.md#源码复现)。

| 目录 | 职责 |
| --- | --- |
| [apps/lumen-rune](apps/lumen-rune/) | Rune 窗口、终端绘制、输入、选区、跨窗格导航、矢量预览和阅读器 |
| [crates/lumen-core](crates/lumen-core/) | 终端状态、会话布局、图片和预览定位 |
| [crates/lumen-protocol](crates/lumen-protocol/) | 终端与编辑器、富媒体工具之间的消息格式 |
| [crates/lumen-media](crates/lumen-media/) | 文档、图像和数学排版处理 |
| [crates/lumen-platform](crates/lumen-platform/) | 伪终端、系统路径、进程生命周期和工具启动器 |
| [integrations](integrations/) · [platforms](platforms/) | 编辑器、Shell、应用适配以及平台装配与测试 |

Rune 使用独立的 Cargo 工作区和 Rust 1.99.1。根工作区使用 Rust 1.91.1。`cargo test --workspace --locked` 只覆盖共享工作区，请使用 `npm test` 同时运行两组测试。真实界面和工具联动需要另跑平台验收。

[贡献指南](CONTRIBUTING.md) · [架构说明](ARCHITECTURE.md) · [排版和性能测试](apps/lumen-rune/BENCHMARK.md) · [平台验收记录](EVIDENCE.md)
