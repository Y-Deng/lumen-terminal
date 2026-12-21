# Lumen Rune 0.1.0-alpha.7 · Windows 矢量排版对比

2026-12-21 在 Windows x64、NVIDIA GeForce RTX 5060 Ti、wgpu DX12 下复测。旧版为 alpha.6，新版为 alpha.7。结论限于本机和随包样例。

## 新版看起来有什么不同

- Neovim 和 Lcode 把支持的正文、行内公式、独立公式及表格交给同一套 Typst 0.14.2 排版代码。旧版也使用 Typst 生成部分公式的位图。新版在辅助进程中提取字形轮廓、曲线和表格线，按窗口实际缩放绘制，保留 LaTeX 输入。高分式可以增加行高。
- 对照 `test-evidence/before/` 与 `test-evidence/after/` 中的同名截图。preview.png 为 Markdown，editing.png 为移回混排行，large.png 为 150% 缩放，latex.png 为含编号公式和 tabular 的 TeX 文件。lcode.png 和 lcode-large.png 分别显示 100% 和 140% 的 Lcode 回复。menu.png 和 returned.png 记录命令面板和返回 Shell 的状态。
- 两组对照截图用同一带测试指令的新版 Rune 宿主分别加载旧、新运行目录。旧版运行目录使用原来的位图助手、原来的 Neovim 插件和 OpenCode 2.4.3-lumen.8，不接收新版字体同步。性能测试则分别使用两个版本各自的可执行程序。
- 新版在 Markdown、TeX、Lcode 三个画面分别记录到 6、3、5 个矢量显示区域。原来的 Markdown 和 TeX 测试文件逐字节一致。Lcode 测试使用本机 OpenCode TUI 与独立的本地流式回复服务，没有测试线上账号、真实模型和网络延迟。命令面板打开时，背景中的矢量内容可能暂时隐去。
- 在截图中可以看到中文和英文混排的字距变化、表头加粗及更大的分式。普通终端与编辑时仍使用网格字体。长文本会重新折行，视觉偏好和清晰度请按实际屏幕判断。

## 排版耗时和缓存

每批包含一个行内分式、一个带编号积分、一张有公式的表格和一个标题。按 A/B、B/A 交替运行四轮。每轮每个版本有 24 批变化内容和 24 批相同内容。测量从写入请求到收到排版和文件发布结果的时间，不含界面绘制。记录见 `test-evidence/typesetting.json`。

| 指标 | alpha.6 | alpha.7 |
| --- | ---: | ---: |
| 重复内容中位耗时 | 10.948 ms | 9.165 ms |
| 重复内容 P95 | 18.646 ms | 16.393 ms |
| 变化内容中位耗时 | 13.777 ms | 16.241 ms |
| 变化内容 P95 | 19.468 ms | 24.685 ms |
| 固定样例每批缓存 | 157,746 B | 21,642 B |

该样例的缓存减少约 86.3%。重复内容受益于进程内缓存，变化内容的排版和轮廓提取开销增加了约 17.9%。缓存占用变化不等于整机内存或显存变化。未测量任意字体、宏包和所有文档。

## 实际操作

| Windows 测试 | alpha.6 | alpha.7 |
| --- | ---: | ---: |
| PowerShell 回显中位耗时，37 次 | 1.804 ms | 1.756 ms |
| PowerShell 回显 P95 | 2.698 ms | 3.782 ms |
| 终端滚动间隔中位数，112 次 | 5.612 ms | 5.650 ms |
| Neovim 图文长文档可见更新间隔 P95 | 27.676 ms | 28.141 ms |
| 反向滚动前后更新间隔中位数 | 17.977 ms | 15.370 ms |
| 连续滚动最长更新间隔 | 134.844 ms | 78.476 ms |
| 首次发出图文混排数据的估计时间 | 1.267–1.286 s | 1.290–1.307 s |

每个版本各选一次完整的桌面测试。终端回显来自宿主观测到的 PTY 输出，长文档使用 WinScrolled 颜色变化记录可见更新间隔。首批图文数据的估算范围从 Neovim 启动计时，不代表 GPU 首帧。屏幕采样受桌面负载影响，无法据此断言所有场景提速。

- 两版均在 2,402 行含图片和公式的真实 Neovim 文档收到 168 次向上、204 次向下滚轮报告。新版在当前视图和跳转至第 1,803 行后分别记录到 15、12 个矢量引用，预览诊断 0，退出后存活的测试预览进程 0。原始数据和计算结果见 `test-evidence/scroll/`。
- 31 项 Rune Rust 测试、6 组内置 Neovim 脚本及 Windows GUI 回归通过。GUI 回归包含终端、分屏、浮窗、字体设置、中文输入回调、Kitty、SIXEL 和退出清理。物理输入法候选选择、剪贴板读写及其他平台均不在本次验收范围。
- 初次旧版回归的 SIXEL 绿色区域只有 768 个像素，旧版完整复测与新版均为 4,608 个，清除后均为 0。初期还遇到测试窗口没有生成截图、字体刷新时重复发送排版请求、旧测试按行内锚点统计整段预览等问题。现已调整排版队列和验证逻辑。旧版偶发色块缺失的根因尚未确定。
- 在受限测试环境中，Neovim 切换文件时曾出现 win32yank 剪贴板访问错误 5。公式、正文和表格仍完成绘制。测试没有修改系统剪贴板配置。

---

## 历史记录 · Lumen Rune 0.1.0-alpha.6 中文输入验证

2026-12-21，在 Windows x64 10.0.26300 上使用 PowerShell 会话与内置 Neovim 测试。图形后端为 wgpu DX12。沿用原有显示和输入法设置。

## 修复内容

alpha.5 在终端网格提供了输入法定位信息，却只注册普通按键回调。alpha.6 接入 Rune 的输入法事件。组合期间在光标位置显示带下划线的暂存文字，只有确认后的 UTF-8 文本会传给对应的 ConPTY 会话。终端程序临时隐藏光标时仍保留输入法定位。切换窗格、进入阅读模式和失焦时清除未确认文字。

测试时还复现了两个问题。

- 在获得焦点的窗口里，组合期间直接提交的 WM_IME_CHAR 会被转为普通字符消息并被过滤。现在单独处理这条路径，将 UTF-16 代理对还原为完整字符，并在已收到整串 GCS_RESULTSTR 时阻止相同组合的逐字结果重复上屏。
- 在模拟逐字输入“中文”的回归测试中，若“中”上屏后立刻切换窗格，“文”曾进入新窗格。现在每次组合的接收窗格和取消状态都保留到组合结束。

## 验证结果

下列历史证据保存在 alpha.6 运行包的 test-evidence 目录。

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
