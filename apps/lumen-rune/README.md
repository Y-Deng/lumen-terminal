# Lumen / Rune · Windows x64 体验版

**解压整个目录，再打开 Lumen-Rune.exe。** 不需要用管理员权限启动，也不用替换原先的 Lumen。入口是 Windows PowerShell。若要在终端中直接打开随包的示例，可在解压目录打开 PowerShell 后执行下列命令。

~~~powershell
.\Lumen-Rune.exe --cwd "$PWD"
# 在新开的终端输入 nvim sample.md
~~~

## 建议先试

1. 按 Ctrl + Shift + M 进入 Rune 的整页阅读器，观察行内分式、积分和表格。按 Esc 返回原会话。阅读器也可用下方命令打开本地 UTF-8 Markdown，文件最大 1 MiB。阅读模式是只读快照。
2. 在终端输入 nvim sample.md，把光标移入、移出行内公式，比较在 Neovim 里编辑和在阅读器里阅读的差别。退出编辑器使用 :q。
3. 用 Alt + N 并排开一个 PowerShell。用 Alt + F 显示浮窗，再按 Alt + N 建立第二个浮窗。Alt + H / L 可切换当前层的会话，Alt + F 再次隐藏浮窗。输入 exit 可真正结束当前会话。

~~~powershell
.\Lumen-Rune.exe --document ".\sample.md"
~~~

| 操作 | 按键 |
| --- | --- |
| 阅读页与终端切换 | Ctrl + Shift + M |
| 并排分屏，浮窗打开时新建浮窗 | Alt + N |
| 切换浮动层 | Alt + F |
| 上一或下一窗格 | Alt + H / L，或 Alt + K / J |
| 新标签 | Ctrl + Shift + T，或 Ctrl + T 后按 N |
| 前后标签 | Ctrl + T 后按 H / L |
| 缩放终端，恢复原大小 | Ctrl + 加号 / 减号，Ctrl + 0 |
| 复制当前屏幕纯文本，粘贴 | Ctrl + Shift + C / V |
| 终端历史翻页 | Shift + PageUp / PageDown |

## 适用范围

这是独立实验前端，最多 32 个会话。沿用 Lumen 的 ConPTY、终端解析、Neovim 插件和富媒体数据。Rune 负责显示网格、图像和界面，Rune Kit 负责整页 Markdown 阅读。编辑器内的公式仍使用 Lumen 原有引擎。终端默认启动系统的 powershell.exe，会沿用正常的 Shell 个人配置。请勿把测试参数用于日常启动。

当前实现了等宽左右分屏、居中浮动层和标签页，未移植 Iced 的任意平铺、拖动调整布局、设置页、鼠标选区复制、完整的 TUI 鼠标点击和 Lcode 双向跳转。终端内附带原来的命令启动器，未验证 OpenCode 登录、Lcode、Yazi、PDF、复杂图像动画、超长文档和系统中文输入法。界面用 Segoe UI，英文终端用 Consolas，宽字符优先用 Microsoft YaHei UI。暂不读取 Iced 的字体设置。正式工作建议保留 Iced。

## 源码复现

以下步骤用于源码仓库。体验包直接运行即可。

- 使用 Windows x64、MSVC C++ 工具链、Rustup、Git、Node 22 或更高版本和 PowerShell 7.2 或更高版本。预先安装 Rust 1.99.1 工具链。Cargo 使用独立工作区及锁文件，Iced 的工作区与锁文件保持原样。
- 在仓库根目录执行下列命令。build.ps1 在仓库同级目录准备 Rune 的干净检出，固定到 521264d37095fc50112d955e08dfcfebd3f56433。离线已有依赖可加 -Offline。已有目录与预期版本不符时不会覆盖。
- stage.mjs 需要已解压的 Iced 0.9.0-dev.22 运行包，用其 manifest.json 校验要复用的运行文件。在命令中把 $iced 和 $dest 设置为本机路径。若设置了 CARGO_TARGET_DIR，须把 $exe 指向该位置的 release 目录。不要覆盖 Iced 的目录。

~~~powershell
$env:RUSTUP_TOOLCHAIN='1.99.1'
$app='apps/lumen-rune'
& "$app/build.ps1"
$iced=(Resolve-Path '../Lumen-Iced-0.9.0-dev.22-windows-x64').Path
$dest='../Rune-local'
$exe="$app/target/release/lumen-rune.exe"
node "$app/stage.mjs" $iced $exe $dest
& "$app/benchmark.ps1" -RuneDir $dest -IcedDir $iced -Results '../rune-new-run'
~~~

测试会打开独立的 GUI 并执行隔离的 Shell 脚本，需要保持窗口可见。请使用全新的测试输出目录，默认各跑三轮。省略 -IcedDir 可仅测 Rune。stage.mjs 只准备运行目录，发布说明、性能证据和压缩包另行生成。
