# Lumen Iced · 历史版本使用说明

Iced 开发版已弃用。当前操作与快捷键见 [Rune 使用说明](../apps/lumen-rune/README.md)。以下内容只适用于旧版。

本页适用于 Iced 兼容版。主线使用 [Lumen Rune](../README.md)。

## 0.9.0-dev.22 · Neovim 长文档预览缓存

默认每个终端的预览文件上限为 256 MiB。在 Neovim 里输入 `:LumenCache` 可查看上限及本编辑器的公式、标题和表格缓存用量。输入 `:LumenCache 512` 可为当前 Neovim 设置 512 MiB 并刷新预览。若要给后续会话设置默认值，可在 PowerShell 启动 Neovim 前设置 `$env:LUMEN_PREVIEW_CACHE_MIB = '512'`。接受 16 到 2048 的整数，环境变量无效时采用 256。

公式和排版图片最多缓存 384 项，用到容量的 75% 后开始回收。保留所有可见分屏中正在使用的图片，优先回收远离视口、最久未使用的项。可见内容可以用到整个上限。写入空间不足时，公式与图片预览会尝试释放本编辑器的闲置缓存，只对失败项自动重试一次。仍不足时可用 `:LumenCache` 调整，或在关闭其他占用空间的预览后用 `:LumenRefresh` 刷新。原文始终保留。

## 0.9.0-dev.21 · GPU 终端绘制与性能面板

运行 `Lumen-Iced.exe` 即可使用新的终端绘制路径。每个可见窗格复用常用中英文字符的像素蒙版和行缓冲。滚动跟随终端历史行复用，改动一个字符会更新该行。组合字符、彩色字形、特殊占位和超出缓存预算的字符由 Iced 原路径绘制。公式、图片与光标保留各自的裁剪和遮挡次序。

使用 **Ctrl + Shift + F12** 打开或关闭性能面板。面板会主动按窗口刷新节奏采样，每半秒更新显示。日常使用建议关闭，恢复按需唤醒。

- FPS 和 P95 表示窗口帧事件频率和帧间隔的第 95 百分位。绘制准备为各窗格构建绘制指令的平均 CPU 耗时，不含驱动提交和显示器延迟。
- PTY 表示向某个窗格写入后到该窗格下一批输出的时间。异步输出也可能先到达，不能用来测量物理按键到屏幕的延迟。
- 缓存量仅统计终端字形纹理与行缓冲的分配大小。上传行数为各可见窗格合计的平均每帧更新量。

如果遇到显卡驱动兼容或字形问题，可在解压目录用 PowerShell 临时选择旧的文字绘制路径。关闭这个 PowerShell 后设置失效。

```powershell
$env:LUMEN_RENDERER = "classic"
.\Lumen-Iced.exe
```

测试命令沿用下节。新版 `performance.json` 额外记录 P99、行上传数、字形上传数和网格缓存占用。测试结束后用 `meter.png` 检查面板显示。

## 0.9.0-dev.20 · 输入与滚动

解压到新目录后运行 `Lumen-Iced.exe`。原有快捷键、字体、缩放和滚轮步长保持不变。终端收到输出后自动刷新，隐藏工作区的动画不再单独触发前台定时重绘。

### 性能回归

在仓库根目录用 PowerShell 运行下列命令。将 `$pkg` 指向解压后的目录。测试会打开独立窗口，请保持窗口可见。每次使用新的输出目录。

```powershell
cargo test --release --locked -p lumen-core --test replay -- --ignored --nocapture
$out = Join-Path $env:TEMP ("lumen-perf-" + [guid]::NewGuid())
$env:LUMEN_PERF_CHECK = "dense"
try {
    node platforms/windows/smoke.mjs "$pkg/Lumen-Iced.exe" $pkg $out
    Get-Content "$out/performance.json"
} finally {
    Remove-Item Env:LUMEN_PERF_CHECK -ErrorAction SilentlyContinue
}
```

`dense` 使用 2400×1320 窗口和混合中英文。设为 `1` 可测默认窗口。测试会依次写入 40 个字符，记录 ConPTY 回显进入终端网格前的时间，去掉最初 3 次。随后滚动 120 帧，并进行 120 帧单字符更新。`drawMeanUs` 是终端组件准备绘制指令的平均微秒数，`interval` 是去除最初 8 帧的窗口帧间隔，受显示器刷新率影响。空闲计数包含测试专用的每秒一次唤醒。未测实体键盘、输入法或显示器上屏延迟。

## 0.9.0-dev.19 · 在终端里查看和使用计算结果

在 Lumen 的 PowerShell 输入 `lumen demo`。命令结束后可以继续输入，向上滚动可找回尚未被清理的图像。

```powershell
lumen math '\int_0^1 x^2\,dx=\frac{1}{3}'
@('z,D','0,0','0.25,0.56','0.5,0.5','0.75,0.19','1,0') | lumen plot
@('name,value','alpha,1','beta,2') | lumen table
'# Energy $E=mc^2$' | lumen markdown
lumen show "$env:LUMEN_HOME\examples\lumen-show.md"
git diff --no-color | lumen diff
```

换成自己的文件即可运行 `lumen show '.\图 1.png'`、`lumen show paper.pdf --page 2`、`lumen plot fit.csv`。`lumen show` 会按扩展名识别图片、PDF、Markdown、CSV、TSV 和补丁文件。GIF 取首帧，PDF 一次展示一页，连续翻页仍可用 `nvim paper.pdf`。`lumen diff` 将统一差异按行着色。省略路径的 `lumen show` 将管道文本当作 Markdown。

### 对象操作

1. 在 Shell、内置 Neovim、Yazi 或 Lcode 中按 `Ctrl+Shift+O`，再按画面中的字母。超过 26 个对象时用 `PageUp` 和 `PageDown` 翻页。
2. `Tab` 和 `Shift+Tab` 切换对象，`Backspace` 返回字母选择，`Esc` 退出。`+`、`-` 或滚轮缩放，`H J K L` 平移，`0` 复位。查看 `lumen plot` 曲线时，`←`、`→` 逐个读取输入数据点，`Home` 和 `End` 跳到首尾。
3. `V` 查看或收起源码，可用 `J`、`K` 或滚轮上下浏览。`Y` 复制源内容。`S` 将当前预览的完整像素另存为 PNG，Windows 目录为 `%LOCALAPPDATA%\LumenIced\exports`。它不带选取标记，分辨率取决于预览缓存。
4. 同一工作区先打开 `lcode` 或 `nvim`。选好对象后按 `C` 追加到 Lcode 输入草稿，按 `E` 在 Neovim 新开临时窗口，按 `I` 写入 Neovim 的小写 `l` 寄存器。用左右键选目标，核对底栏的窗格号和文件或会话标题后按 `Enter` 确认。按 `Esc` 可取消选择目标。Neovim 应处于普通模式，Lcode 应处于可输入状态。草稿留给你自行发送，临时窗口不会改动原文件。使用寄存器时原有的 `l` 内容会被替换，切到编辑位置后在普通模式按 `"lp` 粘贴。

公式的源内容通常为 TeX。表格和曲线可以取回其 Markdown、CSV 或 TSV 数据。文件图片和 PDF 返回路径，发送给 Lcode 的内容是文字，未附加二进制文件。纯 Kitty/SIXEL 图片或缺少可靠来源的对象仅支持查看和保存。选择器保存打开时的快照，流式回复更新后可以退出并重新选择。

### 从计算脚本输出

便携包 `sdk` 目录提供 Python 3.10+ 和 C++17 接口。解释器和编译器需自行准备，接口只依赖标准库及 Lumen 随包命令。

```powershell
python "$env:LUMEN_HOME\examples\render.py"
clang++ -std=c++17 "-I$env:LUMEN_HOME\sdk" "$env:LUMEN_HOME\examples\render.cpp" -o render.exe
.\render.exe
```

管道和文件文本采用 UTF-8，每次最多 64 KiB。CSV/TSV 表格上限为 40 行、12 列。曲线接受一列 y 或两列 x,y 及可选表头，按输入顺序连接 2 至 4096 个数据点。Markdown 支持标题、正文、数学公式、表格、代码，以及文件所在目录内的独立相对路径图片。管道文本不读取图片文件。Shell 每个屏幕的历史对象最多保留 64 个或 64 MiB 像素，清屏、覆盖和会话关闭会影响可见内容。

## 0.9.0-dev.18：分屏缓存、版本信息和工程 TikZ 导言

可见图片跨 Neovim 分屏共用预览缓存。图片加载或外部更新只刷新相关预览，文档没有改动时复用解析结果。
Lumen 的设置页显示程序版本、配套运行时版本和源码提交。基础 Shell 可以在未配置 Neovim 或 Yazi 时启动。完整便携包继续自带这些工具。

在工程下创建一个只含宏包、TikZ 样式和宏定义的导言片段，例如 `tex/preview-preamble.tex`。在 Neovim 执行 `:LumenTikzPreamble tex/preview-preamble.tex`，再用 `:LumenTikzEnable` 启用当前缓冲区。片段路径以 Git 或 `.lumen-root` 工程根目录为准，选择在本次 Neovim 会话内生效。外部编辑片段后可用 `:LumenRefresh` 更新，`:LumenTikzPreamble!` 恢复默认导言区。片段与图形在临时文档中编译。

## 0.9.0-dev.17：长 TikZ 图形预览

长图的结束行在视口下方时，预览从屏内的图形开头显示，并等比适应当前窗口的剩余空间。
波浪线和螺旋线使用 `\usetikzlibrary{decorations.pathmorphing}`，可直接读取同一 TeX 文件中的声明。
请从完整解压的新目录启动 `Lumen-Iced.exe`，再在 Neovim 中执行 `:LumenTikzEnable` 并把光标移出图形环境。

## 0.9.0-dev.16：在 Lcode 回复和 Neovim 之间跳转

1. 在同一个 Lumen 窗口中分别运行 `lcode` 和 `nvim`。
2. 在 Lcode 滚动到包含文件引用的回复，按 **Alt+O**。选择例如 `sections/result.tex:42:7` 的引用，再按 Enter。列表也识别带 `#L42` 的本地 Markdown 链接。带空格的路径可以用反引号括起来。
3. Lumen 聚焦已打开的 Neovim 并定位。按 **Space → c → o → r**（`<leader>cor`）或运行 `:LcodeReturn`，回到原 Lcode 回复的位置。未提交的输入和 Neovim 的未保存编辑会保留。

两个窗格可以位于同一 Git 工程的不同子目录。普通目录可以在共同的项目根目录创建空的 `.lumen-root` 文件。多个匹配的 Neovim 窗格会出现选择列表。原来的 `<leader>coc` 仍把选区追加到 Lcode 草稿。

### TikZ 和工程内图片

在要预览的 TeX 或 Markdown 缓冲区执行 `:LumenTikzEnable`，把光标移出图形源码。支持 TeX 的 `\begin{tikzpicture}…\end{tikzpicture}` 以及 Markdown 中标记为 `tikz` 的围栏代码块。TikZ 使用 PATH 中的 `pdflatex` 及其 `standalone` 和 TikZ 宏包。便携包沿用系统的 TeX 安装。文档中显式声明的 `\usetikzlibrary{...}` 可用于 TeX 图形。

预览使用独立的图形源码。依赖论文自定义宏或其他导言区定义的复杂图形可能需要先导出成 PDF，使用 `\includegraphics` 引用。`:LumenErrors` 查看预览错误，`:LumenTikzDisable` 关闭当前缓冲区的 TikZ 预览。

普通图片会自动预览，`\includegraphics` 和 Markdown 的图片块可引用同工程内其他子目录的本地图片。单独打开图片时使用 `nvim 文件.png`，在查看器中按 `q` 返回。

## 0.9.0-dev.15：Lcode 内直接 Alt+N 新建窗格

在 Lcode 中按 `Alt+N` 可直接新建终端，无需先按 Ctrl+G。当前是平铺窗格则新建平铺窗格；
当前是浮窗则新建另一浮窗，并聚焦新窗格。原 Lcode 进程和未发送草稿保留。
新窗格里输入 `exit` 关闭后可返回原 Lcode。设置或关闭确认弹窗打开时，此快捷键不会穿透弹窗。
从新版 Lumen 启动后生效；已运行的旧版程序不会自动获得修复。

## 0.9.0-dev.14：正文与行内公式统一排版

含公式的段落、标题、列表和引用使用与普通回复相同的原生文字绘制；只有公式转换为图片。
中文字体跟随 Lumen 设置。分式、积分等较高公式会扩大所在视觉行的空间，前后正文保留在行内，长段落按窗格宽度换行。
公式使用与 Neovim 相同的墨迹边界和基线测量，并以三倍像素密度传输。
渲染失败时保留该公式源码和提示，其他文字及公式仍显示。独立公式、表格和图片继续使用原有富媒体方式。

使用新目录中的 `Lumen-Iced.exe` 启动，然后重新打开 `lcode`；运行中的旧进程不会自动更新。
本版随包 Neovim 默认保留英文拼写检查并忽略中文/CJK；不会改写用户论文。

## 0.9.0-dev.13：标签快捷键与浮窗选区修复

在 lcode 内也可以直接先按 `Ctrl+T`、松开后按 `l` / `h` 切换到下一个 / 上一个 Lumen 工作区标签，无需先按 Ctrl+G。
`Ctrl+T n` 新建标签，`Ctrl+T x` 请求关闭，Esc 或再按一次 Ctrl+T 取消标签模式。
Ctrl+T 是 Lumen 保留的组合键；Ctrl+P 继续打开 lcode 自身命令菜单。

主窗格 Neovim 与浮动窗格 lcode 的选区联动仍使用 Space → c → o → c。
查找目标时，普通临时文件不会再占用 Lumen 候选目录的扫描上限；临时目录内容较多也可以找到同目录 lcode。
从新版程序重新打开两端后生效；旧程序与旧窗格不会自动替换其已加载的代码。

## 0.9.0-dev.12：Neovim 选区发送到 lcode

1. 在两个 Lumen 窗格中进入同一项目目录，分别运行 `nvim` 和 `lcode`。从 dev.16 起，两个窗格也可以位于同一工程的不同子目录。
2. 在 Neovim 中用 `v`、`V` 或 `Ctrl+V` 选择内容，依次按 **Space → c → o → c**（`<leader>coc`）。普通模式下发送光标所在整行。
3. 切换到 lcode 窗格。文件绝对路径、起止行列、选区内容会追加到原有输入草稿末尾。继续输入问题，最后自行按 Enter 发送。

也可运行 `:LcodeSend` 发送当前行，或 `:10,20LcodeSend` 发送指定行范围。
同目录有多个新版 lcode 时，会先显示目标列表；不会广播。没有匹配目标、输入处于弹窗/命令模式或超时时，Neovim 会提示。
支持未保存的修改：发送的是缓冲区快照，不会保存或修改原文件。块选区按各行记录位置。
位置从 1 开始、终点包含在内；C 为 Unicode 码点列，另外记录 UTF-8 字节列和虚拟列偏移，便于区分中文/Tab。
单次选区约 64 KiB，过大时提示缩小范围。必须在新版 Lumen 中重新打开两端；旧 lcode 没有接收入口。
默认不自动切换窗格、不提交问题、不执行选中代码；已有 `<leader>coc` 映射会保留，可改用 `:LcodeSend`。

## 0.9.0-dev.9：Yazi 图片清理修复

在终端输入 `yazi` 浏览文件。切到文本或目录时，PNG/JPEG 的预览会随 Yazi 的擦除输出清理；
浮窗和缩放后也适用，无需手动关闭图片。按 `q` 退出 Yazi 返回 Shell。
本版继续使用与 dev.8 相同的 OpenCode 配置共享和深色界面。

## 共用 OpenCode 配置的富媒体 TUI

双击 `Lumen-Iced.exe`，仍然进入终端。在任意平铺或浮动窗格输入：

```powershell
cd C:\你的项目目录
lcode
```

`lcode` 启动随包提供的 OpenCode 2.4.3 Lumen 分支。界面、输入框、命令菜单、
会话、模型选择和权限确认仍由原版 OpenCode TUI 管理；富媒体直接占据回复里的原位置。
无需另开预览栏。`opencode` 命令仍按系统 PATH 运行你安装的版本。
退出用原版 `/exit`（等待命令建议后 Enter）或其配置的退出键，返回同一个 Shell。
Windows 下界面完成退出后，剩余后台清理最多等待 1.5 秒，再清理该次启动拥有的进程树。
优先连接 OpenCode 已有的后台服务，退出 Lcode 不停止该服务；没有服务时启动自有后端，
仍使用相同配置和数据库。显式 `lcode --server URL`、`--standalone` 保留上游含义。
模型认证和用户配置沿用 OpenCode；没有预装 API Key，不改写你的模型配置。
默认共用官方 stable/latest 通道的 `opencode.db`、`service.json`、`latest/tui` 状态，
也尊重上游 XDG、`OPENCODE_CONFIG_DIR`、`OPENCODE_CONFIG`、`OPENCODE_DB` 等覆盖。
旧版 Lcode 的 `opencode-lumen.db` 和 `lumen/tui` 数据保留，不会自动合并到官方历史中。
随包程序由 Lumen 升级，禁止其自更新覆盖富媒体适配；模型、代理、权限和快捷键仍由 OpenCode 配置。
已验证与官方 OpenCode 2.4.3 共用服务；不能保证任意未来服务版本的 API 兼容。

界面采用低饱和深色、紧凑标签栏和柔和绿色焦点边框。浮窗保留可拖动标题栏与底部缩放把手，
“收起”或 Alt+F 隐藏浮窗组。设置以居中面板覆盖终端，打开/关闭不改变底层终端行列数；
点击右上角“设置”或底部缩放百分比进入，Esc 关闭。TUI 内 Ctrl+, 默认仍交给应用。

- `Ctrl + P` 打开原版命令菜单；其他 OpenCode 快捷键继续传入 TUI。
- `Alt + N` 直接新建终端；平铺中创建平铺、浮窗中创建浮窗，无需先按 Ctrl+G。
- `Ctrl + G` 暂时切换到 Lumen 的其他窗格快捷键，再按一次返回 TUI。
- `Alt + F` 始终直接收起 / 显示浮窗，无需先按 Ctrl+G；透传模式也保留此键。
  最大化的浮窗会先恢复布局再收起，进程和内容保留；再次按 Alt+F 恢复。
  Alt+N、Alt+F、Ctrl+G、Ctrl+T 是 Lumen 保留的键，因此会与工具中自定义的同名键冲突。
- PgUp/PgDn、鼠标滚轮由 TUI 处理；Ctrl+滚轮和 Lumen 设置可调整显示缩放。
- 支持回复的顶层标题/段落内公式、独立公式块、Markdown 表格、独立图片链接。
  图片支持本地路径、HTTP(S) 和 data URI；公式使用 `$...$`、`\(...\)`、
  `$$...$$` 或 math/latex/tex 代码块。普通文字和程序代码保持原版绘制。
- 富媒体使用像素绘制，复制原文请使用 OpenCode 的消息复制命令；终端拖选不会提取图片中的文字。
  渲染失败会保留源码并显示错误；模型生成的 Markdown 不会作为代码执行。

边界：不是全部 LaTeX/HTML/嵌套 Markdown 的排版器；列表、引用中嵌套的富媒体、行内图片、
附件形式图片以及 GIF 动画尚不属于本次验收范围。单个富媒体源 32 KiB、下载图片 16 MiB、
表格最多 128 行/24 列，并受像素/队列预算约束。大内容超限时保留原文。
只支持在 Lumen 内使用此增强入口；Linux/macOS、真实模型账户、物理键盘和中文 IME 本次未验收。
旧 Windows 0.8.1 稳定版及已有发行目录保留；测试记录见随包 test-evidence。

## 保留的标题公式与中文字体设置

- Markdown 标题内的 `$...$` 和 `\(...\)` 作为公式排版，与标题文字共用一个预览块。
  反引号代码片段里的美元符号保持原文；光标进入标题仍可编辑源码。
- 打开右上角“设置”或 `Ctrl + ,`，从“中文字体”选择本机已安装且含中文字形的字体。
  选择即时作用于终端中文正文、Neovim 标题/表格，并保存到 Lumen 的
  `display.json`；“恢复默认字体”取消指定。终端格子大小和西文等宽字体保持稳定。
  安装新字体后重启 Lumen 可刷新列表。公式符号仍使用数学字体。
  OpenCode 已有富媒体回复会自动跟随字体设置更新，通常在数百毫秒内开始重绘；无需重启或调整窗格。
  富文本以最高 3 倍像素密度排版，保持原字号和布局；大块内容仍受总像素预算限制。
  增补 `\operatorname`、`\operatorname*`、`\dfrac`、`\tfrac`、`\sqrt[n]`、矩阵、
  `\substack`、上下附标、`\boxed`、`\pmod`、文本和基本命名颜色。也接受独立的 `\[...\]`。
  `\mathscr` 使用当前数学字体的花体映射；`array` 暂按居中矩阵排版，不保证复现列格式。
  自定义宏、外部 LaTeX 宏包和全部颜色模型仍不支持，失败保留源码和错误提示。

## 0.9.0-dev.2 显示与操作

- `Ctrl + =`（或 `Ctrl + +`）、`Ctrl + -` 放大/缩小，`Ctrl + 0` 恢复 100%；
  `Ctrl + 滚轮` 也可缩放。界面、终端正文和预览一起缩放，范围 75%–250%，设置自动保存。
- 点击右上角“设置”或按 `Ctrl + ,`：可点击调节字号、分屏、浮动/平铺、显示浮窗、
  放大窗格、关闭窗格及保存布局；“完成”或 Esc 收起。终端区域默认保持紧凑。
- Neovim 默认显示绝对当前行号及相对行号，开启鼠标定位、拖选、滚轮和分屏操作。
  `Shift + 拖动` 则选择终端文本。禅模式或手动关闭行号不会因切换侧栏被强制重置。
- PNG/JPEG/WebP/GIF 和 PDF 预览共同使用 `+` / `-` 缩放、`0` 适配、`hjkl`/方向键平移、
  `q` 关闭预览并返回缓冲区。Space 始终留给 leader；GIF 暂停/继续改为 `P`。
  PDF 的 `n`/`p`、PgDn/PgUp、`gp` 翻页操作保留。
- Markdown 的 `#` 至 `######` 标题和竖线表格使用原生图像预览，支持中文、列对齐和
  单元格 `$...$` 公式。光标进入对应内容时显示源码，离开后恢复预览，不修改文件内容。
  表格上限 12 列、40 行、源描述 4096 字节；超限/失败保留源码并提示。
  这不是完整 HTML/CSS 或所有 Markdown 扩展的实现，复杂嵌套样式仍可能显示为原文字面内容。

旧 Windows 0.8.1 发行目录与标签继续保留。

0.8.1 修复文件中后段公式触发行高缓存的稀疏数组序列化错误，避免预览消失。
重复的布局异常只提示一次；布局恢复后，新的异常仍会正常提示。

行内公式始终保留在正文中。分式、积分等高公式通过 Neovim 的窗口局部显示留白扩展所在行的高度，
不再替换成 [math] 后移到段落下方。留白只影响显示，不给文件添加空格或换行。
每个分屏按自己的宽度计算软换行；光标、鼠标和菜单使用 Neovim 同一套调整后的网格。
字号仍为统一的 2/3 倍栅格比例，单行短下标保留最多 3 个逻辑像素的基线微调。
只在可见公式、相关文本或窗口布局变化时重排，不在每次移动光标时重新生成公式图片。

0.7.8 检测本地 PDF/图片文件的版本变化并失效旧页面缓存，空闲预览也会更新。
补充 which-key 这类屏蔽窗口事件、等待按键的弹窗遮挡检测，不强制重排正文。
正常 `exit` 会移除空工作区，最后一个会话关闭时退出程序；异常退出仍保留错误输出。
向启用鼠标协议的 TUI 发送带位置的滚轮事件；按住 Shift 可滚动终端自身历史。
Shift+Enter / Ctrl+Enter 使用独立的 CSI-u 按键编码，普通 Enter 仍保持原行为。
OpenCode 的完整交互验证范围见本次发行报告，不将协议单测视为所有版本兼容。

0.7.7 在编辑器空闲时只核对可见预览的屏幕几何，修复自动换行、折叠、行号列及
插件移动浮窗后没有光标事件时保留旧图片位置的问题。布局改变才发送更新，
不重新生成所有公式图片；菜单更新仍不强制重绘正文。折叠中的内容不覆盖折叠摘要。
这不表示所有偶发错位均已排除；新场景应提供文件副本及操作步骤继续回归。

当前默认主线为 `main`，本次修复基于 Windows Iced 0.8.0，旧版目录与标签均保留；
`iced-native` / `iced-v0.7.6` 保留迁移前的原生版本引用。
旧 Tauri 程序已转为 `deprecated-tauri` 弃用归档，原始标签 `v0.10.0` 不变。
两种程序的包和配置仍可并存，不自动覆盖旧安装。这不是完成 Kitty 全兼容或 Linux 验证的声明。

## 运行

完整解压本次 `Lumen-Iced-0.9.0-dev.3-windows-x64` 开发包（文件名可能带候选序号），双击 `Lumen-Iced.exe`。
旧稳定版仍可从 `Lumen-Iced-0.8.1-windows-x64.zip` 独立运行。
不要只复制 EXE。需要 Windows x64、可用的 wgpu 图形后端；目前仅在开发机验收。
在 PowerShell 中直接输入 `nvim 文件名` 或 `yazi 文件夹`。
Yazi 用 `j/k` 或方向键选择图片，`q` 退出；本版通过实际终端协商使用 SIXEL 预览。
安装 [PowerShell 目录跟随配置](YAZI_SHELL.md) 后，直接输入 `yazi`：`q` 退出并让当前终端切换到浏览目录，`Q`（Shift+q）退出并保留启动目录。配置仅作用于 Lumen 的 PowerShell 窗格。
自带 Neovim 0.12.6 和 Yazi 26.9.1，使用独立启动器，不读取系统 Neovim/Yazi 配置。
普通 PowerShell 仍正常加载用户的 Shell profile；验收模式才使用 `-NoProfile`。

## 键盘和窗口

0.6.1 修正了所有光标都显示成细竖线的问题：Neovim 普通模式显示高对比度实心方块，
插入模式显示 3 像素竖线，替换模式显示 3 像素下划线（遵循应用请求的形状）。
深色背景采用亮金色，浅色背景自动改用深色；方块内文字反色保持可读，中文覆盖完整双宽字符。
光标保持常亮，只在当前窗格绘制；仍遵循应用的隐藏请求，查看终端历史时不显示输入光标。
此补丁不改变公式/图片布局，也不迁移或覆盖现有 `nvim-0.6` 隔离配置。

模式快捷键是“先按组合键，再按字母”，不是所有键一起按。`Esc` / `Enter` 返回普通模式。

| 操作 | 快捷键 |
| --- | --- |
| 在当前层新建窗格 | `Alt N` 或 `Ctrl P` 后 `n`；当前为浮窗时新建浮窗，否则新建分屏 |
| 左右 / 上下分屏 | `Ctrl P`，然后 `r` / `d` |
| 方向切换窗格 | `Alt h/j/k/l` / `Alt 方向键`，或 `Ctrl P` 后 `h/j/k/l` / 方向键；浮窗之间切换并置前 |
| 循环切换当前层的所有窗格 | `Ctrl P` 后 `p` 或 `Tab`；`Shift Tab` 反向，重叠浮窗也能切换 |
| 当前窗格浮动 / 平铺 | `Ctrl P`，然后 `e` |
| 显示 / 隐藏浮窗组 | `Alt F`（包括 TUI 和透传模式），或 `Ctrl P` 后 `w`；尚无浮窗时创建一个；不终止进程 |
| 当前窗格放大 / 还原 | `Ctrl P`，然后 `f` |
| 关闭窗格 | `Ctrl P`，然后 `x`，再确认；成功执行 `exit` 自动移除窗格 |
| 新建 / 上一个 / 下一个 / 关闭工作区 | `Ctrl T`，然后 `n/h/l/x` |
| 调整大小 | `Ctrl N`，然后 `h/k/-` 缩小、`j/l/+` 增大；这是简化版缩放规则 |
| 移动 | `Ctrl H`，然后方向键；平铺交换相邻窗格，浮窗改变位置 |
| 快捷键透传 / 解锁 | `Ctrl G`；编辑器需要 Ctrl P 等按键时使用 |
| 复制 / 粘贴 | 鼠标选中后 `Ctrl Shift C` / `Ctrl Shift V` |
| 保存布局 | `Ctrl Shift S` |

浮窗顶部可拖动，底部可调整大小。分屏、浮动、标签切换都保留同一 PTY/进程。
0.7.5 在浮窗中执行新建（包括窗格模式 `n/r/d`）会继续创建浮窗；
隐藏浮窗组或聚焦平铺窗格后再新建，才创建平铺分屏。
浮窗切换不会把焦点移到被遮住的平铺层，选中的浮窗自动置前。
关闭当前浮窗后优先聚焦剩余浮窗，最后一个浮窗关闭后回到平铺层。
最多 32 个终端、16 个工作区，新建平铺/浮窗与布局保存/恢复使用同一上限。
标签栏可以横向滚动；标签切换键仍可循环到全部工作区。保留上限以限制进程/内存用量，
不是承诺 32 个重型任务同时运行的性能。与 Zellij 的默认键位尽量相近，但不是完整复刻。
窗口关闭、窗格关闭都会确认；关闭会终止该窗格的进程树，请先保存编辑内容。
0.6.4 在 Shell 正常退出时立即通知界面移除窗格，不再等 ConPTY 输出管道的 2 秒超时。
进程树、图片缓存和 PTY 的释放在后台进行；界面按当前 20 毫秒事件节拍接收退出通知。
这不是识别输入中的 `exit` 字符串来提前关闭：仍等待 Shell 真正退出，不影响编辑器中输入该单词。
非零退出或等待进程失败时仍保留窗格和末尾诊断（这条错误路径仍最多等待 2 秒输出排空），可用关闭快捷键移除。
验收同时检查真实 PowerShell 的分屏、浮动、最后窗格退出延迟，以及失败退出诊断、后台缓存和子进程清理。

布局只在主动保存时写入 `%LOCALAPPDATA%\LumenIced\layout.json`。
启动时恢复窗口结构并创建新 Shell，**不会恢复内存中的进程、命令或未保存的编辑内容**。
损坏/超限布局不会执行任何命令，不会覆盖稳定版配置。

## Neovim 原生公式

直接输入 `nvim 文件.md` 或 `nvim 文件.tex`。随包隔离插件自动启用。
内置演示：`nvim "$env:LUMEN_HOME\examples\math.md"`。
行内演示：`nvim "$env:LUMEN_HOME\examples\inline.md"`。
紧凑排版演示：`nvim "$env:LUMEN_HOME\examples\compact.md"`。
正文中写 `能量 $E=mc^2$ 保持行内` 或 `公式 \(\alpha+\beta\) 后接文字`。
0.7.3 统一公式基础字号为 18 逻辑像素，不再按“一行/四行”分别缩放整张公式。
按实际图片尺寸自动预留行高；根号、上下标、分式、求和、积分需要多少空间就预留多少。
分式保留展示式的完整分子/分母，求和与积分符号仍遵循数学排版的自然尺寸。
同一行的多个公式共享预留行，不遮挡下一行文字。插件隐藏源码并按渲染图片的实际宽度
插入行内占位，左右正文由 Neovim 重新排版，不再留下原 LaTeX 长度的大块空白。
`:LumenInlineRows 0` 使用自动行高（默认）；1–8 设置最少预留行数，不改变公式字号，
也不再将高公式压缩到指定行数。极高公式超出 40 行时保留源码并提示。
演示：`nvim "$env:LUMEN_HOME\examples\readable.md"`。预留空间只影响显示，不写入文件。
光标移入行内公式会露出源码，移开后恢复预览。占位随 Neovim 的折行、横向滚动和分屏移动。
0.7.4 使用排版引擎的真实数学基线对齐正文，不再在预留区域内垂直居中。
按实际字形分别预留上下空间；增加空行不会让公式下沉，括号和下标也不改变基线。
软换行处为完整公式预留连续位置，按该显示行的最高公式扩展上下空间，
相邻正文随 Neovim 的网格一起移动。同一文件的不同窗口分别计算换行留白，
不更改正文、自动折行选项或公式基础字号。超出窗口宽度的行内公式保留源码并提示，
而不是显示半张图片。过宽的展示公式仍会按窗口宽度等比例缩小。
0.7.5 在光标进入/离开公式导致源码展开/收起时，重新判定换行与行内占位，
并更新 Neovim 的占位与预留行；不再残留必须打开侧栏才恢复的段后预览位置。
图片缓存和私有锚点保持不变，无关光标移动不会触发重新排版或重新生成图片。
0.7.6 将菜单遮挡与正文布局分离：补全菜单、浮动菜单出现、更新、选择和关闭时，
仅更新图片的可见裁剪区域，不再把菜单覆盖的字符误判成损坏的公式占位。
即使菜单完全盖住编辑区，也保留正文占位与预留行；高公式的未遮挡部分保留原尺寸和基线。
输入补全前缀等不改变公式布局的编辑保留既有标记，不再强制重绘整个缓冲区。
这里的布局更新不是重新生成整个文件的公式图片：源码修改时仍会重新扫描受大小限制的当前
缓冲区，但只为可见范围计算预览；有效占位改变时才更新标记，未改变的图片继续使用缓存。
对齐与折行演示：`nvim "$env:LUMEN_HOME\examples\baseline-wrap.tex"`。
字号对比演示：`nvim "$env:LUMEN_HOME\examples\consistent-size.tex"`。
保留原有自动折行设置。折行尾文与预留行之间若只有空白，图片可使用这段空白；
正文、边框和其他图片仍不能覆盖；视口边缘滚动出屏的内容正常裁剪。
宽度超过 128 格、渲染失败或超出当前视口资源上限的公式保留源码。
在独立一行写 `$$\\frac{a+b}{c}$$`，或用单独的 `$$` / `\\[`、`\\]` 包住多行公式。
只有光标进入对应公式/图表的源码范围时，该环境才露出源码；移开即恢复预览。
插入、命令行、可视模式不再使其他环境全部退出预览。
侧栏、Snacks 禅模式和弹出窗口按各自位置、层级裁剪，不再关闭整页预览。
0.7.2 关闭 Neovim 内置 TeX 语法的 Unicode 公式替换，避免图片后面又出现一份
希腊字母、箭头和上下标字符。普通窗口和禅模式只保留图片预览；进入公式编辑、
关闭预览或渲染失败时保留原始 LaTeX，不回退到 Unicode 公式。语法配色和原文中的
Unicode 文字不受影响。此设置在随包运行时生效，不覆盖已保存的个人配置或论文文件。
`:LumenToggle` 开关预览，`:LumenRefresh` 强制刷新。

支持常用分式、根号、积分、求和、上下标与矩阵。Neovim Lua 插件调用随包的 Rust 渲染助手
（MiTeX → Typst → RGBA），取得图片与尺寸后负责布局；Lumen v3 接收私有资源 ID 和占位信息，
以 wgpu 绘制，不再解释公式源码。不依赖 WebView、浏览器、TeX 安装或网络，数学字体已内嵌。
支持行内和独立展示公式；不是完整 LaTeX 宏包兼容层。
代码围栏、行内反引号代码中的公式不渲染。未知语法、超长公式或渲染失败时保持源码可见。
每个公式最多 4096 字节，不执行宏定义，不读取公式中引用的外部文件。
普通光标移动复用同一图片，不清空再重绘；进入某个环境仅撤销该环境，关闭预览和退出 Neovim 才全部撤销。
新协议是 Lumen 插件接口，并不意味着任意第三方 Neovim 渲染插件都能免适配运行。
0.6.2 支持显式公式编号 `\tag{1}`、`\tag{A.1}`、`\tag{\text{B.2}}`，以及不加括号的 `\tag*{1}`。
编号排在公式右侧，不提供全文自动编号或 `\ref` 交叉引用。原文不会被删除编号或改写。
0.6.3 默认将独立展示公式（包括编号）作为一个整体，在当前 Neovim 窗口的正文区域水平居中，
不计行号栏；分屏、浮动和窗口尺寸变化后自动重新居中。过宽公式仍等比缩小到窗口内。
行内公式保持在相邻文字之间，图片的缩放、平移和对齐方式不变；此调整不修改论文原文或编辑器配置。
同屏最多 256 个资源描述，插件最多缓存 384 项；公式助手仍每批最多 24 项，自动逐批处理，
已渲染内容保留，失败项不会挤占成功公式的额度。助手仍有 20 秒超时、768 MiB 内存限制。
失败时保留源码，并在 Neovim 行尾标记“预览失败”。输入 `:LumenErrors` 查看行号和详细原因，
修正后提示自动清除；`:LumenRefresh` 可手动重试。超出 256 项或行内宽度限制时也会提示。
演示 `nvim "$env:LUMEN_HOME\examples\dense.md"` 包含 96 个不同的行内公式、编号和一个故意写错的公式。
Neovim 原文件和撤销历史不变；关闭预览恢复窗口原先的 conceal 选项。

## TeX 原文件预览（0.7.0）

`nvim 文件.tex` 自动识别 `$...$`、`\(...\)`、`$$...$$`、`\[...\]`，
以及 `equation`、`align`、`gather`、`multline`、`displaymath`、`eqnarray` 和相应星号环境。
`\label` 仅在渲染副本中略过，源文件不变；显式 `\tag` 仍显示，不进行全文自动编号或引用解析。
光标进入环境起止行之间会显示整个环境源码，其他环境保持预览。

`\includegraphics{images/photo}` 支持省略扩展名、`\graphicspath` 及 PDF 的 `page=N`。
显示本地 PNG/JPEG/WebP/GIF/PDF，可引用同工程内的图片。图像在预览区域等比显示，
不模拟 LaTeX 的浮动体布局及所有长度/裁切参数。进入 `figure` 环境可编辑图像源码。
基础 `tabular` 的 `l/c/r` 列、文字和 `$...$` 单元格公式可渲染为简化表格；
最多 12 列、40 行，不复刻 booktabs 的精确样式。

TeX 局部预览支持基本公式、表格和图片。从 dev.16 起可按需启用 TikZ。识别到的失败项保留源码并显示诊断，`:LumenErrors` 查看原因。
注释与 verbatim/lstlisting/minted 内的内容不渲染。不会修改论文原文、撤销记录或系统 Neovim 配置。

## Neovim 中看图片

在 Lumen 终端输入 `nvim 'C:\图片\photo.png'`；已在 Neovim 内可以使用 `:edit 路径.png`
或 `:LumenImage 路径.png`。图片缓冲区只读，避免把二进制照片误写成文本；`:q` 关闭。
支持 PNG、JPEG、WebP 静态图、GIF 动画及多页 PDF（Windows 自带 PDF 渲染组件）。
`nvim 'C:\文件\动画.gif'` 或 `nvim 'C:\文件\文档.pdf'` 即可直接打开，不需要浏览器或外部转换器。

查看器键位：`+` / `-` 放大缩小，`0` 适应窗口；图片用 `h/j/k/l`、方向键和滚轮平移；
`P` 暂停/恢复 GIF，`q` 关闭预览并返回正文缓冲区。

PDF：`n` / `PageDown` 下一页，`p` / `PageUp` / `b` 上一页，
`gg` 首页、`G` 末页、`数字G` 指定页，`gp` 输入页码；也保留 `[` / `]` 和 `Ctrl B/F`。
适应窗口时 `j/k`、上下方向键和滚轮翻页；放大后先平移，到页边界再翻页。
翻页键无需等待组合键超时。快速连续翻页取消过期请求，以最后一次请求为准；
解码期间保留上一页并标明正在加载及当前显示页码。视口内有页码、缩放和按键提示。
0.7.1 取消 PDF 缓冲区的空格映射，保留空格作为 Neovim 的 leader 键；
例如 `<Space>|` 分屏照常使用。当前 GIF 同样保留 Space leader，改用 `P` 暂停/恢复。
命令：`:LumenZoom 200`（25–800%）、`:LumenPan 0 20`（相对平移百分比）、
`:LumenPage 2` / `:LumenPage next`、`:LumenPause`。先放大再平移；不会修改原文件。
PDF 预览是页面图像，不包含文本选取、搜索、链接点击、表单编辑或密码输入界面。

Markdown 中单独一行写 `![说明](images/photo.png)` 即可自动显示本地图片。
文件名有空格时可用 `![说明](<images/中文 photo.png>)`。暂不支持行内链接与标题参数。
自动预览仅允许文档目录及子目录内的相对路径；符号链接解析后也必须留在该目录。
上述本地链接也可预览 GIF 和 PDF 首页。网络图片、UNC 路径、父目录图片、SVG 不自动加载；
显式打开本地文件不受文档目录限制。Markdown 中 `:LumenZoom 200` 增大图片预留行高（25–400%）。
源图片最多 32 MiB、边长 16384、64M 像素；PDF 最多 64 MiB。
静态图/PDF 下采样到最长边 2048，GIF 到 1024；放大不重新解码原始分辨率，极高倍率会变模糊。
GIF 最多 120 帧、总 RGBA 64 MiB，保留帧延时及有限/无限循环；超限会拒绝，不静默截短。
每个 Neovim 的图片和公式各最多一个后台进程，20 秒超时、每进程 768 MiB 内存上限；它不是安全沙箱。
每个终端私有磁盘缓存默认上限 256 MiB，Neovim 最多缓存 8 个闲置资源页，单视口最多 8 个资源，
渲染工作线程缓存 128 MiB。终端传输的是私有资源 ID，不把大文件反复塞进控制序列。
超限/损坏文件显示错误或保留链接源码。PDF 和大文件解码不会阻塞终端 UI。

图片随 Neovim 分屏、滚动、终端缩放与浮动重新定位，按窗口边界裁剪。
光标进入链接时露出源码，退出 Neovim 后移除覆盖层并释放会话渲染缓存。
外部修改文件后用 `:LumenRefresh` 重新读取；部分滚出视口的 Markdown 图片按虚拟行裁剪。
新版本使用独立的 `nvim-0.6` 配置目录，不覆盖旧版中你修改过的配置。

## 你的 LazyVim 配置

本版导入了你提供的 `Desktop\nvim` 中的 Lua 配置和锁文件；没有复制聊天记录、
`.omo`、`.codegraph`、备份目录或其他历史。原文件夹和稳定版均不修改。
34 个插件源码按你的锁文件固定版本随包提供，第一次启动不需要下载插件。
首次运行会将配置复制到 `%LOCALAPPDATA%\LumenIced\nvim-0.6\config\lumen-iced`；
可以编辑这个副本，后续启动不会覆盖已有文件。数据、缓存也位于同一 `nvim-0.6` 目录。
保留 `kj` 退出插入、`gh/gl` 行首尾、`<Space>ft` Neovim 内部浮动终端等个人键位。

Windows 适配：使用随包 win32yank 剪贴板；不强制启动 Linux 的 `clangd-18`；
禁用原 image.nvim/ImageMagick PDF 转换和 math-conceal 覆盖层，公式与本地图片由原生层负责。
禁止自动插件更新、项目 `.lazy.lua`、自动 Mason/Tree-sitter 安装；补全使用 Blink Lua 模式。
语言服务器、外部格式化器、额外 Tree-sitter parser、OpenCode 可执行程序没有随包安装，需按需配置。
供将来手动使用的 Linux `config/tex.lua` 未自动加载；本版 PDF 预览使用独立的 Windows 原生实现。
插件、字体等许可证保留在随包源码和 `third-party`；固定下载清单为 `integrations/nvim/plugins.lock.json`。

## 实现边界

- Iced 0.14 + wgpu，alacritty_terminal 0.25.1，portable-pty 0.9 + 固定 Microsoft ConPTY。
- Kitty：inline RGB/RGBA/PNG、zlib、分块传输、查询、placement ID、删除。
- Kitty 动画：帧追加/编辑、基础帧与背景、偏移、透明混合/替换、帧合成、删除帧、
  停止/加载/循环、有限循环与帧间隔。最多 128 帧；像素与缓存均有配额。
- SIXEL：RGB 调色板、重复、尺寸；同锚点重绘支持客户端驱动的动画。
  SIXEL 本身不包含 Kitty 那样的独立帧计时器，连续播放由输出工具控制。
- 两类图片跟随换行、自动折行、上下滚动、插入/删除行；局部滚动区域会切片裁剪。
  主屏幕图片可在滚动历史中查看，备用屏幕图片在应用退出时清除，不影响主屏幕图片。
- 分屏、放大/还原、浮动/平铺不再清空静态图片；主屏幕锚点跟随字符网格重排，
  备用屏幕按绝对坐标裁剪。缩小窗格时不可见的备用屏幕图片可在放大后重新显示。
  局部擦除切分图片，只移除被擦除的矩形；窗口边界严格裁剪，退出备用屏幕清理图片。
- 浮动/平铺不重启 Shell；布局 JSON 不包含可执行命令。

尚未完成：视频播放器、Kitty Unicode 占位符/文件与共享内存传输/主题索引像素、
完整裁剪与负层规则/所有删除选择器/按图像编号寻址、SIXEL HLS/完整背景与 DECSDM 语义、
TUI 鼠标协议、完整终端键盘协议。这里不是“完整兼容 Kitty/SIXEL”的声明。
图片锚点所在文本被历史上限或主屏幕收缩丢弃时会删除相应放置；不是任意协议扩展的完整实现。
真实 OS 中文输入法、多显示器 DPI、不同 GPU 驱动仍需手测；Linux/macOS 未构建验证。

## 开发与验证

在项目根目录，准备与稳定版一致的固定 ConPTY：

```powershell
node platforms/windows/prepare-windows-runtime.mjs
node platforms/windows/prepare-lazy.mjs
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --release --locked --workspace
```

先打包生成独立原生运行目录（其中含原生 Neovim 插件），开发运行使用该目录：

```powershell
target/release/lumen-iced.exe --runtime-dir ../Lumen-Iced-0.9.0-dev.1-windows-x64
```

可选参数：`--cwd DIR`、`--state-file FILE`。验收参数 `--self-test NEW_DIR` 只接受一个
不存在的新目录，生成自有测试文件、真实 PTY 记录、wgpu 截图和 `result.json`。
验收使用程序内部事件和 PTY 输入，不是桌面键盘/IME 自动化。
以 `result.json` 中 `failure: null` 为成功标准；GUI 子系统的退出码不能代替该检查。
建议用等待 GUI 进程结束并校验报告的入口，例如：

```powershell
node platforms/windows/smoke.mjs ../Lumen-Iced-0.9.0-dev.1-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.9.0-dev.1-windows-x64 ../../work/iced-acceptance-new
```

打包是独立操作，拒绝覆盖已有发布目录：

```powershell
node platforms/windows/package.mjs ../Lumen-Iced-0.8.1-windows-x64 ../Lumen-Iced-0.9.0-dev.1-windows-x64
node platforms/windows/smoke.mjs ../Lumen-Iced-0.9.0-dev.1-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.9.0-dev.1-windows-x64 ../../work/iced-acceptance-final
node platforms/windows/verify.mjs ../Lumen-Iced-0.9.0-dev.1-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.9.0-dev.1-windows-x64 ../../work/iced-acceptance-final
node platforms/windows/seal.mjs ../Lumen-Iced-0.9.0-dev.1-windows-x64 ../../work/iced-acceptance-final
```

输出的 SHA-256 清单覆盖便携包文件；`Cargo.lock` 固定原生依赖；原生测试不能替代稳定版测试。
稳定 GitHub 备份的核验记录见 `docs/GITHUB_BASELINE_VERIFICATION.md`。

新增回归包括真实 Neovim 公式/编辑/浮动/滚动/退出，以及真实 ConPTY Kitty 动画与两种协议的图片回滚显示。
测试截图和结果随便携包放在 `test-evidence`，具体覆盖范围见结果 JSON。
