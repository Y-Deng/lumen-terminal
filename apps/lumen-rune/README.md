# Lumen Rune 0.1.0-alpha.4 · Windows x64

解压整个目录，双击 **Lumen-Rune.exe** 即可进入 PowerShell。可与 Iced 和旧版 Rune 并存。请保留同目录中的运行文件。

## 这版的变化

- **快速滚动和折返**　Neovim 保留附近图表的行高，按可视区域查找预览。用过的公式和图片可以复用，未启动的渲染助手会等快速滚动停下后再启动。首次打开图文文档仍需等待加载。
- **双屏滚轮**　使用滚轮消息自身的屏幕坐标，修正移到另一块显示器、鼠标尚未移动时的滚轮定位。
- **浮窗叠放**　按 Alt + F 显示浮动层，再按 Alt + N 就会叠加新窗口。点击后层露出的标题栏，或用 Alt + H / L 切换。最多同时露出五层，窗口较矮时自动减少。再次按 Alt + F 立即收起整组浮窗，进程继续运行。
- Neovim、Yazi 等开启鼠标上报的程序按原始滚轮刻度接收输入，自己决定滚动几行。设置里的每格行数用于终端历史和方向键回退。按住 Shift 滚动可跳过鼠标上报，在备用屏幕中会发送方向键。
- Neovim 文件树的图标使用内置的 Symbols Nerd Font Mono，无需向 Windows 安装字体。中文仍使用你选的字体。图标与公式同时出现时，会按预览位置和颜色区分两者。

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

实验前端沿用 Lumen 的 ConPTY、终端解析、布局模型、Neovim 插件与富媒体数据。Rune 绘制终端和界面，Rune Kit 负责只读阅读器。Neovim 内的公式沿用原有渲染引擎。

Iced 的拖动调整布局、鼠标选区复制、完整的 TUI 鼠标点击和 Lcode 双向跳转尚未移植。未完整验证中文输入法、OpenCode 登录、不同 DPI 的跨屏操作和复杂动画。日常工作请先保留 Iced。实测数据与验证范围见随包的《性能与显示对比》。

## 源码复现

以下步骤用于源码仓库。体验包直接运行即可。

- 使用 Windows x64、MSVC C++ 工具链、Rustup、Git、Node 22 或更高版本和 PowerShell 7.2 或更高版本。预先安装 Rust 1.99.1 工具链。Cargo 使用独立工作区及锁文件，Iced 的工作区与锁文件保持原样。
- 在仓库根目录执行下列命令。build.ps1 在仓库同级目录准备 Rune 的干净检出，固定到 521264d37095fc50112d955e08dfcfebd3f56433。随后将其导出到单独的 lumen-rune-src-521264d-wheel 目录并应用 win32-wheel.patch。离线已有依赖可加 -Offline。已有目录与预期版本不符时不会覆盖。
- stage.mjs 需要已解压的 Iced 0.9.0-dev.22 运行包，用其 manifest.json 校验要复用的运行文件。在命令中把 $iced 和 $dest 设置为本机路径。若设置了 CARGO_TARGET_DIR，须把 $exe 指向该位置的 release 目录。请将同次编译的 lumen-preview.exe 留在 lumen-rune.exe 旁边。不要覆盖 Iced 的目录。

~~~powershell
$env:RUSTUP_TOOLCHAIN='1.99.1'
$app='apps/lumen-rune'
& "$app/build.ps1"
$iced=(Resolve-Path '../Lumen-Iced-0.9.0-dev.22-windows-x64').Path
$dest='../Rune-local'
$exe="$app/target/release/lumen-rune.exe"
node "$app/stage.mjs" $iced $exe $dest
& "$app/benchmark.ps1" -RuneDir $dest -IcedDir $iced -Results '../rune-new-run' -KeepVisible
& "$app/measure-input.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-input-run'
& "$app/measure-input.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-echo-run' -Echo
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-flow-run' -Dense
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-long-run' -Dense -Passes 15 -UnderPointer
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-burst-run' -Dense -Burst -Count 96
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-rich' -Rich -UnderPointer
node "$app/summarize-flow.mjs" ../rune-rich/rich.json
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-floats' -Floating -UnderPointer
& "$app/measure-flow.ps1" -Exe "$dest/Lumen-Rune.exe" -Results '../rune-cross' -Dense -Cross -UnderPointer
$env:LUMEN_HOME=(Resolve-Path $dest).Path
& "$dest/nvim/bin/nvim.exe" -u NONE -i NONE -n --headless -l tests/neovim/nvim_rune_worker.lua
cargo test --release --locked --manifest-path "$app/Cargo.toml" -- --include-ignored --nocapture
~~~

测试会打开独立的 GUI 并执行隔离的 Shell 脚本，需要保持窗口可见。请使用全新的测试输出目录，benchmark.ps1 默认各跑三轮。-Echo 测试要求 PowerShell 能在一行内完整重绘输入的 40 个字符，请使用较短的测试路径。省略 -IcedDir 可仅测 Rune。measure-flow.ps1 的 -Rich 和 -Floating 会启动内置 Neovim 并生成带公式和图片的长文档，-Cross 需要两块显示器。其余滚动用例使用最小化的测试配置。保持测试窗口可见且不要遮挡。多屏时可加 -UnderPointer 将测试窗口放在鼠标所在位置，测试过程不要移动鼠标，按 Esc 可中止测试。复测 alpha.2 时添加 -LegacyTripleWheel 检查旧版的三倍滚轮报告，再加 -NvimLines 1 可以和新版按同样距离比较。stage.mjs 只准备运行目录，发布说明、性能证据和压缩包另行生成。
