# Lumen Rune

Rune 是桌面主前端。参见[跨平台开发说明](../../README.md)和 [macOS 使用指南](../../platforms/macos/README.md)。

本地整合构建 `0.1.0-alpha.12.integration.1` 在主线的跨平台实现上合入 Windows 功能，未发布。下述体验包和随包证据属于历史标签 `rune-v0.1.0-alpha.12`，不代表整合构建已完成发行验证。

## Windows x64 · 0.1.0-alpha.12 历史体验包

解压整个目录，双击 **Lumen-Rune.exe** 即可进入 PowerShell。可与 Iced 和旧版 Rune 并存。请保留同目录中的运行文件。

本版为 EXE、窗口标题栏、任务栏和 Alt+Tab 切换器加入了薄荷绿提示符与金色星芒图标。图标已内嵌，无需另外安装。若任务栏上的快捷方式仍指向旧版，请取消固定旧图标，再从本目录启动并固定新版本。

## 体验新版

将压缩包解压到新目录，双击 Lumen-Rune.exe。在解压目录的 Lumen PowerShell 中可以分别打开下面的示例。

~~~powershell
nvim test-evidence/focus/fixture.md
nvim test-evidence/focus/fixture.tex
nvim test-evidence/long/long.md
nvim test-evidence/after/fixture.tex
~~~

每次打开一个文件，用 `:q` 退出。前两个样例都可以用 `4G` 跳到第 4 行，再按 `l` 向右移动。观察粗体或颜色命令如何单独展开，以及离开后如何恢复。第三份有 2,402 行，含 1,200 处公式和 240 个图片引用。按 `1803Gzt` 可检查远处的正文、积分和直方图。最后一份演示物理公式、编号、引用和表格。

- 首次排版会复用内置的 Typst 定义。默认 Windows 字体走固定路径，自选中文字体仍按实际设置加载。
- 滚动期间先定位已有预览。后台约每 80 毫秒允许为新的视口补充内容，快速经过的未缓存位置可能短暂显示源码。停止后会按最新位置重新检查排版、图像和文件版本。
- 新增常用物理公式命令及组合的支持。斜线、双线体以及多行环境按 Typst 的近似样式排版，不能保证与特定 LaTeX 宏包的字形、对齐或间距完全相同。单条公式仍限 4096 字节，支持一个顶层编号。
- `test-evidence/icons.json` 记录本版的 Windows 图标检查结果。随包的《排版验证》、排版样例和旧截图来自 alpha.11。

## Neovim 局部预览

- Markdown 和 LaTeX 默认保留 Neovim 的正文字体、间距和换行。光标移入普通文字时，只有编辑器自身的光标、当前行高亮等提示会变化。直接在正文里输入即可。
- 普通模式和插入模式遵循同一规则。光标移入起止标记或正文，只显示当前元素的源码。移出后自动恢复预览。嵌套样式优先展开光标所在的内层，标题、表格、独立公式、代码块和插图各按完整块处理。图片文件本身仍使用独立查看器。
- Markdown 支持粗体、斜体、删除线、行内代码和链接。TeX 正文支持 `\textbf`、`\textit`、`\emph`、`\underline` 和 `\sout` 等单行标记。代码示例、注释和不完整的命令保留源码。TeX 插图的图注可以独立编辑。
- 同一行有多个行内公式时，光标进入某个公式的定界符或内容，只展开这一处源码。移出后恢复预览。源码和预览宽度不同时，后面的内容会随之移动。
- Markdown 标题、`\section`、`\subsection` 等显式标题仍作为完整标题排版。行内引用 `\ref`、`\eqref`、`\pageref`、`\cite` 和 `\citep` 在有可靠编号时只显示局部编号。光标移入引用即可查看原命令。无编号或仅部分编号可用时保留原命令。
- 只读取同目录、同名、不超过 2 MiB 的常规 .aux 文件，不执行 TeX。示例中的 `Eq. (9.3)` 来自 fixture.aux。重新编译后可运行 `:LumenRefresh`。
- `:LumenProse` 对当前缓冲区切换整段排版。再次执行恢复局部预览。同一缓冲区的分屏共用此选项。
- 也可显式设置 `vim.g.lumen_prose = true`，并用 `vim.b.lumen_prose = false` 覆盖单一缓冲区。Rune 需在 `LUMEN_HOME/bin` 提供可执行的 `lumen-preview` 和 `lumen-media`，Windows 文件名带 `.exe`。只装有媒体工具的 Iced、缺少预览程序或设置了 `LUMEN_RASTER_ONLY` 时不启用矢量排版。缺少媒体工具时请恢复完整运行目录。

### 文字和公式颜色

在普通正文和公式里可以试用以下写法。第一行只给分组内的 `x` 上色。第二行用 0 到 255 的整数，第三行用 0 到 1 的小数。

~~~tex
$a+{\color{orange}x}+b$
\textcolor[RGB]{255,160,80}{彩色文字}
$\textcolor[rgb]{0.5,0.8,1}{y^2}$
\textcolor[HTML]{60CDFF}{文字和 $z^2$}
~~~

还支持 `#RGB`、`#RRGGBB` 和运行目录 `integrations/nvim/tex-colors.json` 中的颜色名。Markdown 可写 `<span style="color:#68cbff">浅蓝</span>` 或 `<font color="orange">橙色</font>`。这些写法由本地预览器解析。正文颜色只在单行内处理，建议用花括号限定范围。自定义宏、跨行颜色作用域与完整的 xcolor 混色表达式不在本次支持范围。无法解析的颜色会保留源码，公式报错可用 `:LumenErrors` 查看。

## 体验 Typst 排版

在 PowerShell 中输入 `nvim sample.md`，把光标移到空白行。也可以直接打开自己的 Markdown 或 TeX 文件。沿用 `$...$`、`\(...\)`、`$$...$$` 和常见的 LaTeX 公式环境，不需要安装 Typst，也不需要把文稿转换为 .typ。

- Neovim 在原位置显示标题、公式、图片、Markdown 表格和支持的 LaTeX tabular。用 `:LumenToggle` 切换全部预览，`:LumenErrors` 可查看预览诊断。
- 输入 `lcode`，仍在当前窗格使用 OpenCode 的输入框、命令面板与快捷键。正文、标题、常见行内和独立公式、表格在回复原位置排版。流式生成或改变宽度时先保留可见内容，再替换为已完成的排版。不要在回复中直接输入 Typst 脚本。
- 用 Ctrl + 加号、减号调整缩放，Ctrl + 0 复原。Ctrl + 逗号打开设置，选择中文字体。文件内容和终端字号设置相互独立。
- 手动开启整段排版后，编辑与预览的换行可能不同。多窗格显示同一个文件时，段落宽度按较窄的可见窗口计算。很长或过宽的段落、代码、交互链接、列表、复杂 TeX 命令可能保留原样。当前不支持任意宏包或完整的 TeX 文档编译。
- 若需临时回到旧的预览路径，可在此窗口执行 `$env:LUMEN_RASTER_ONLY='1'`，再启动新的 nvim 或 lcode。执行 `Remove-Item Env:LUMEN_RASTER_ONLY` 后再启动即可恢复。每个窗口独立，旧版程序可继续从原目录启动。

## 中文输入

alpha.6 修复了终端未接收输入法上屏文字的问题。在 PowerShell 中切换到中文输入法即可输入。在 Neovim 中先按 i 进入插入模式。拼音暂时显示在终端光标处，确认候选字后才会送入对应程序。若只想取消选词，按 Esc。打开设置、切换窗格或进入阅读模式会清除未确认的组合文字。

Windows 验证覆盖中文消息、终端回显及写入文件。测试环境中微软拼音未提供可用的输入法上下文，实际候选窗口和实体键盘选词仍待验证。

## 沿用的主要功能

- **首屏预览**　打开带公式和插图的文档时，Neovim 提前检查开头的内容，后台启动公式和图片助手。预览就绪后再显示，首屏等待时间仍受插件和文件内容影响。
- **快速折返**　反向滚动时复用近期显示过的终端行和已经解码的预览。高精度滚轮改变方向时，不再拿上一方向未满一格的余量抵消新方向的输入。
- **浮窗叠放**　Alt + F 显示浮动层，Alt + N 叠加新窗口。Alt + H 或 K 选择紧靠当前窗口的下一层，Alt + J 或 L 沿相反方向切换。点击露出的标题栏也能置顶。键盘按实际叠放顺序循环，超过五层也能选到。再按 Alt + F 收起整组，进程保留。
- **当前内容阅读**　右上角的“阅读”和 Ctrl + Shift + M 均读取当前窗格。只有显式打开示例时才会显示 sample.md。
- Neovim、Yazi 等开启鼠标上报的程序按原始滚轮刻度接收输入，自己决定滚动几行。设置里的每格行数用于终端历史和方向键回退。按住 Shift 滚动可跳过鼠标上报，在备用屏幕中会发送方向键。
- Neovim 文件树的图标使用内置的 Symbols Nerd Font Mono，无需向 Windows 安装字体。中文仍使用你选的字体。图标与公式同时出现时，会按预览位置和颜色区分两者。

## 阅读当前文件

在内置 Neovim 中打开文件，点击“阅读”或按 Ctrl + Shift + M。顶部显示当前文件名，未保存的文本也会包含在这一次快照里。按 Esc 返回编辑器。重新打开即可刷新快照。操作不会写回源文件。

- Markdown 可显示标题、表格、数学公式及当前视口已缓存的本地插图。每次最多读取 16 份图片，像素预算 64 MiB，不下载远程图片。TeX 支持部分章节命令、行内公式及独立成行的 equation 和方括号公式环境，不进行整篇 TeX 编译。其他文本文件按原文显示。
- 文字快照上限 1 MiB。长文档从光标所在页打开，用 ← / → 或顶部按钮翻页。每页约 160 行，普通代码块、表格及独立成行的双美元符号公式尽量保持完整。特别长的块仍可跨页。
- 单独打开图片或 PDF 时显示当前预览页的静态快照，动图取首帧。若页面仍在加载，请在预览完成后再次打开。Shell 或无缓冲区信息时展示当前终端屏幕的纯文本。
- 命令行传入 --document 的文件只供本次启动时阅读。返回终端后再次打开阅读模式，内容取自当前窗格。

## 设置

点击右上角的 **设置**，或按 **Ctrl + ,**。右下角的缩放百分比也能打开设置。Tab 切换两页，Esc 返回。窗口较矮时可以滚动。

- **外观与交互** 可调整终端缩放（70% 至 250%）、中文字体、强调色、每格滚动行数和状态栏。显示选项自动保存，字体列表使用本机已安装的字体。宽字符使用所选字体，等宽英文仍使用 Consolas。
- **低延迟** 默认开启，在支持的 Windows 显示设备上请求 Immediate 呈现。若快速滚动时看到画面撕裂，可以关闭它，再重启 Rune。其他显示选项即时生效。
- **窗口与布局** 可以分屏、切换浮窗、放大单个窗格、保存布局和恢复布局。浮动与平铺互转会保留 Shell 进程，至少要留一个平铺窗格。恢复布局会在新标签中启动新会话，保留当前标签，不恢复命令、工作目录或编辑器状态。最多同时打开 32 个会话，一次可保存 16 个标签的布局。

Windows 下设置和布局分别保存在 %LOCALAPPDATA%\LumenRune\display.json 和 layout.json。没有 Rune 显示设置时，会读取本机 LumenIced 的缩放与中文字体。恢复默认只改 Rune 的显示设置。

## 操作

| 操作 | 按键 |
| --- | --- |
| 打开或收起设置 | Ctrl + , |
| 左右分屏，浮动层打开时新建浮窗 | Alt + N |
| 上下分屏 | Alt + D |
| 显示或收起浮窗，保留进程 | Alt + F |
| 在当前层切换窗格 | Alt + H / L，或 Alt + K / J |
| 放大或还原当前窗格 | Alt + Z |
| 新标签 | Ctrl + Shift + T，或 Ctrl + T 后按 N |
| 切换标签 | Ctrl + T 后按 H / L，或在标签栏滚动 |
| 缩放终端，恢复原大小 | Ctrl + 加号 / 减号，Ctrl + 滚轮，Ctrl + 0 |
| 复制当前屏幕纯文本，粘贴 | Ctrl + Shift + C / V |
| 终端历史翻页 | Shift + PageUp / PageDown |
| 整页只读阅读器与终端切换 | Ctrl + Shift + M，Esc 返回 |

在 Shell 输入 exit 会结束会话。最后一个窗格退出时关闭标签，全部会话退出时关闭程序。普通启动会加载个人 PowerShell 配置。测试参数仅用于隔离的自动化用例。

要试用内置示例，请在解压目录打开 PowerShell。第一条命令启动后，在新窗口输入 nvim sample.md，移入、移出公式查看源码与预览，输入 :q 退出编辑器。第二条命令可打开本地 UTF-8 Markdown 快照，文件上限 1 MiB。要试用本次长文档，请在第一条命令打开的终端里输入 `nvim test-evidence/long/long.md`，按 `1803Gzt` 可跳到第 181 组。

~~~powershell
.\Lumen-Rune.exe --cwd "$PWD"
.\Lumen-Rune.exe --document ".\sample.md"
~~~

## 适用范围

Windows 前端沿用 Lumen 的 ConPTY、终端解析、布局模型与富媒体协议。Rune 绘制终端和界面，Rune Kit 负责只读阅读器。Neovim 和 Lcode 共用独立的 Typst 0.14.2 排版进程实现。受限的 LaTeX 转换器生成排版内容，进程输出带位置、颜色和基线的曲线路径。Rune 在当前缩放下绘制字形、公式和表格线。普通 Shell、代码和输入框仍按终端网格渲染。超出支持范围的图形会保留原文或回退到位图。

Iced 的拖动调整布局、鼠标选区复制、完整的 TUI 鼠标点击和 Lcode 双向跳转尚未移植。alpha.5 已在两块 100% 缩放的屏幕间验证滚动，另做了混合 DPI 模拟。物理混合 DPI、OpenCode 登录和复杂动画尚未完整验证。这些功能仍可使用 [Iced 兼容版](../../docs/USAGE.md)。实测数据与验证范围见随包的《性能与显示对比》。

## 源码复现

以下步骤用于源码仓库。体验包直接运行即可。Windows 的 `build.ps1` 会同时构建当前源码的 Rune、预览进程、媒体工具和平台启动器。单独执行 `npm run build` 只构建 Rune 工作区。

**复用已解压的原版 Rune alpha.12 运行文件**。以下命令在仓库根目录执行。按实际路径修改 `$base`，为每次测试选择新的 `$run`。装配脚本校验原包清单指纹、所用文件的哈希和 Lcode 适配层，重新生成许可证清单与 Lua 索引。请保留原目录和用户配置。此路径只复用当前适配层匹配的原包 Lcode。

~~~powershell
$app='apps/lumen-rune'
$base=(Resolve-Path '../Lumen-Rune-0.1.0-alpha.12-windows-x64').Path
$run=Join-Path $PWD ('work/accept-' + [guid]::NewGuid().ToString('N'))
$env:CARGO_TARGET_DIR=Join-Path $run 'target'
& "$app/build.ps1"
$dest=Join-Path $run 'runtime'
node "$app/stage.mjs" $base "$env:CARGO_TARGET_DIR/release/lumen-rune.exe" $dest "$base/opencode/opencode.exe"
if ($LASTEXITCODE) { throw 'Stage failed' }
& "$app/test-icon.ps1" -RuneDir $dest -Results "$run/icons"
& "$app/measure-ime.ps1" -RuneDir $dest -Results "$run/ime"
node "$app/test-focus.mjs" $dest "$run/focus"
$env:LUMEN_HOME=$dest
foreach ($case in 'capabilities','worker','typeset','scroll','sources') {
    & "$dest/nvim/bin/nvim.exe" -u NONE -i NONE -n --headless -l "tests/neovim/nvim_rune_$case.lua"
    if ($LASTEXITCODE) { throw "Failed $case" }
}
node "$app/typeset-smoke.mjs" $dest "$run/focus-gui" --focus
node "$app/typeset-smoke.mjs" $dest "$run/editor-gui" --editor-only
node "$app/typeset-smoke.mjs" $dest "$run/pdf-gui" --pdf
node "$app/typeset-smoke.mjs" $dest "$run/lcode-gui"
~~~

**使用 Iced dev.22 资源和另行构建的 Lcode**。以下是另一条独立装配路径和历史对照工具。若在同一 PowerShell 中设置了 `CARGO_TARGET_DIR`，请相应调整 `$exe`。

- 使用 Windows x64、MSVC C++ 工具链、Windows SDK、Rustup、Git、Node 22 或更高版本和 PowerShell 7.2 或更高版本。预先安装 Rust 1.99.1 工具链。Cargo 使用独立工作区及锁文件，Iced 的工作区与锁文件保持原样。
- `build.rs` 将 `icons/lumen-small.svg`（16–32 px）和 `icons/lumen.svg`（40–256 px）生成多尺寸图标。构建时自动查找 Windows SDK 的 `rc.exe`，也可用环境变量 `RC` 指定路径。资源仅链接到主程序。
- 在仓库根目录执行下列命令。build.ps1 通过 prepare.mjs 在仓库的 runtime/ 下准备 Rune 的干净检出，固定到 521264d37095fc50112d955e08dfcfebd3f56433。随后将其导出到单独的 lumen-rune-src-521264d-input 目录，应用 win32-wheel.patch 和 win32-ime.patch，并复制 src/win32_ime.rs。离线已有依赖可加 -Offline。已有目录与预期版本不符时不会覆盖。
- stage.mjs 需要已解压的 Iced 0.9.0-dev.22 运行包，用其 manifest.json 校验要复用的运行文件。在命令中把 $iced 和 $dest 设置为本机路径。若设置了 CARGO_TARGET_DIR，须把 $exe 指向该位置的 release 目录。请将同次编译的 lumen-preview.exe、lumen-media.exe 留在 lumen-rune.exe 旁边。不要覆盖 Iced 的目录。stage.mjs 会把随包插件的 Lua 模块另外集中写入 nvim-sources.pack，用于减少启动时的文件打开次数。个人配置及另行添加的插件不进入此文件。文件大小或修改时间不匹配时会读取原插件文件。

~~~powershell
$env:RUSTUP_TOOLCHAIN='1.99.1'
$app='apps/lumen-rune'
& "$app/build.ps1"
$iced=(Resolve-Path '../Lumen-Iced-0.9.0-dev.22-windows-x64').Path
$dest='../Rune-local'
$exe="$app/target/release/lumen-rune.exe"
# 按 integrations/opencode/BUILD.md 准备固定提交及适配层的独立源码树，使用 Bun 1.4.4
$oc=(Resolve-Path '../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114').Path
node "$app/build-lcode.mjs" $oc lumen-rune-local
$cli="$oc/packages/cli/lumen-rune-local/cli-windows-x64/bin/opencode.exe"
node "$app/stage.mjs" $iced $exe $dest $cli
& "$app/test-icon.ps1" -RuneDir $dest -Results '../rune-icon-test'
node "$app/test-focus.mjs" $dest '../rune-focus-test'
node "$app/typeset-smoke.mjs" $dest '../rune-focus-gui' --focus
node "$app/typeset-smoke.mjs" $dest '../rune-editor-gui' --editor-only
node "$app/typeset-smoke.mjs" $dest '../rune-typst-gui'
$before='../Lumen-Rune-0.1.0-alpha.8-windows-x64'
node "$app/measure-typeset.mjs" $before $dest '../rune-typeset-measurements'
node "$app/measure-typeset.mjs" $before $dest '../rune-typeset-cjk' --cjk
node "$app/measure-latex.mjs" $before '../rune-latex-before' --baseline
node "$app/measure-latex.mjs" $dest '../rune-latex-after'
& "$app/measure-residency.ps1" -Runtime $dest -Results '../rune-residency'
& "$app/measure-ime.ps1" -RuneDir $dest -Results '../rune-ime-check'
& "$app/benchmark.ps1" -RuneDir $dest -IcedDir $iced -Results '../rune-new-run' -KeepVisible
& "$app/measure-input.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-input-run'
& "$app/measure-input.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-echo-run' -Echo
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-flow-run' -Dense
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-long-run' -Dense -Passes 15 -UnderPointer
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-burst-run' -Dense -Burst -Count 96
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-rich' -Rich -UnderPointer
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-reverse' -Rich -RichIntervalUs 5000
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-unseen' -Rich -RichIntervalUs 5000 -Forward
node "$app/summarize-flow.mjs" ../rune-rich/rich.json
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-floats' -Floating -UnderPointer
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-cross' -Dense -Cross -UnderPointer
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-mixed' -Dense -MixedDpi -UnderPointer
$env:LUMEN_HOME=(Resolve-Path $dest).Path
& "$dest/nvim/bin/nvim.exe" -u NONE -i NONE -n --headless -l tests/neovim/nvim_rune_worker.lua
& "$dest/nvim/bin/nvim.exe" -u NONE -i NONE -n --headless -l tests/neovim/nvim_rune_typeset.lua
& "$dest/nvim/bin/nvim.exe" -u NONE -i NONE -n --headless -l tests/neovim/nvim_rune_scroll.lua
& "$dest/nvim/bin/nvim.exe" -u NONE -i NONE -n --headless -l tests/neovim/nvim_rune_sources.lua
cargo test --release --locked --manifest-path "$app/Cargo.toml" -- --include-ignored --nocapture
cargo test --release --locked -p lumen-core -p lumen-media --lib -- --include-ignored
~~~

测试会打开独立的 GUI 并执行隔离的 Shell 脚本，需要保持窗口可见。请使用全新的测试输出目录，benchmark.ps1 默认各跑三轮。-Echo 测试要求 PowerShell 能在一行内完整重绘输入的 40 个字符，请使用较短的测试路径。省略 -IcedDir 可仅测 Rune。measure-flow.ps1 的 -Rich 和 -Floating 会启动内置 Neovim 并生成带公式和图片的长文档，-Cross 和 -MixedDpi 需要两块显示器。后者向隔离测试窗口注入 DPI 变化消息，不改 Windows 显示设置。其余滚动用例使用最小化的测试配置。保持测试窗口可见且不要遮挡。多屏时可加 -UnderPointer 将测试窗口放在鼠标所在位置，测试过程不要移动鼠标，按 Esc 可中止测试。复测 alpha.2 时添加 -LegacyTripleWheel 检查旧版的三倍滚轮报告，再加 -NvimLines 1 可以和新版按同样距离比较。stage.mjs 只准备运行目录，发布说明、性能证据和压缩包另行生成。
