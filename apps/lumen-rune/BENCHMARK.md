# Lumen Rune 0.1.0-alpha.6 · 中文输入验证

2026-12-21，在 Windows x64 10.0.26300 上使用 PowerShell 会话与内置 Neovim 测试。图形后端为 wgpu DX12。沿用原有显示和输入法设置。

## 修复内容

alpha.5 在终端网格提供了输入法定位信息，却只注册普通按键回调。alpha.6 接入 Rune 的输入法事件。组合期间在光标位置显示带下划线的暂存文字，只有确认后的 UTF-8 文本会传给对应的 ConPTY 会话。终端程序临时隐藏光标时仍保留输入法定位。切换窗格、进入阅读模式和失焦时清除未确认文字。

测试时还复现了两个问题。

- 在获得焦点的窗口里，组合期间直接提交的 WM_IME_CHAR 会被转为普通字符消息并被过滤。现在单独处理这条路径，将 UTF-16 代理对还原为完整字符，并在已收到整串 GCS_RESULTSTR 时阻止相同组合的逐字结果重复上屏。
- 在模拟逐字输入“中文”的回归测试中，若“中”上屏后立刻切换窗格，“文”曾进入新窗格。现在每次组合的接收窗格和取消状态都保留到组合结束。

## 验证结果

下列证据保存在运行包的 test-evidence 目录。

- 27 项 Rust release 测试通过。输入法用例覆盖空预编辑后提交、取消、目标切换、中文标点、混合字符、补充平面字符以及 Rune 处理选词时的回车。临时隐藏终端光标时仍能得到输入法定位区域。见 tests.txt。
- 真实 Rune 窗口中的 PowerShell 与 Neovim 分别通过应用回调模拟拼音更新和确认。两个程序都将“中文输入，测试！”准确写到隔离目录的测试文件，未使用剪贴板。检查全部测试窗格的输入记录，中文结果恰好各写入一次，取消与切换浮窗后没有额外提交。见 ime-result.json、ime-ps.txt、ime-nvim.txt 及 ime-preedit.png、ime-shell.png、ime-nvim.png。
- 另向 Windows 前台测试窗口发送普通按键、WM_CHAR、WM_IME_STARTCOMPOSITION、WM_IME_CHAR 和 WM_IME_ENDCOMPOSITION，读取终端实际收到的 UTF-8 字节。实际结果与预期“a b中文测试人人𠀋c d”逐字相同。见 ime-messages.json。
- 通过分屏、三浮窗轮换、终端退出、阅读模式、Neovim 预览清理、Kitty/SIXEL 图像清理、设置与布局恢复回归。alpha.5 的长文档及混合 DPI 对比属于历史结果，本次未重新测量。

## 验证边界

测试窗口获得焦点后，Windows 开始与结束组合消息分别触发了 Rune 的 Enabled 和 Disabled，见 ime-route.json。隔离环境中的原生 EDIT 控件和应用都没有取得可用的 Windows 输入法上下文。开发期间模拟键入 nihao 只得到字母。整段选词确认通过 Rune 回调模拟，逐字提交通过 Windows 消息测试。尚未实测微软拼音实体键盘选词、候选框位置和第三方输入法。

## 复现

在源码根目录运行以下命令，设置 $dest 为解压后的运行目录，使用新的结果目录。

~~~powershell
$env:RUSTUP_TOOLCHAIN='1.99.1'
$app='apps/lumen-rune'
& "$app/build.ps1" -Offline
cargo test --release --locked --offline --manifest-path "$app/Cargo.toml" -- --include-ignored
& "$app/measure-ime.ps1" -RuneDir $dest -Results '../rune-ime-check'
& "$app/benchmark.ps1" -RuneDir $dest -RuntimeDir $dest -Rounds 1 -Results '../rune-ime-run' -KeepVisible
~~~

图形脚本只在隔离测试目录中运行。手动复核时可在 PowerShell 提示符输入中文，按 Ctrl + C 清空，再打开 nvim，在插入模式下用拼音输入中文并切换候选字。
