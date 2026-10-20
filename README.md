> **Linux Iced 0.7.7 原生预览版**：本分支为 `iced-linux`，基于 `iced-native` 0.7.6。
> Ubuntu 24.04 / WSLg x86_64 已完成构建、91 项 Rust 测试、114 项实际窗口检查及独立打包。
> 运行使用 Iced/wgpu，不需要 Tauri/WebView。请从 [Linux 使用说明](native/LINUX.md) 开始。
> OS 键盘/中文 IME、多显示器及本次修改的 Windows 实机回归尚未验收；不是全部平台的正式稳定发行。
> 状态与交接见 [TASK](TASK.md)、[STATUS](STATUS.md)、[EVIDENCE](EVIDENCE.md)、[HANDOFF](HANDOFF.md)。

# Lumen Iced — 原生富媒体终端

**`main` 现为 Iced 原生主线**，以已验收的 Windows Iced **0.7.6** 为基线。
界面使用 Rust + Iced/wgpu，不依赖 WebView；真实 PTY 运行 Shell、Neovim 与 Yazi。
支持公式/图片预览、Kitty/SIXEL 已实现的协议路径、平铺分屏、浮动窗格与工作区标签。
本分支在 `iced-native` 基线上提供 Linux 0.7.7 预览版，并保留主线分支政策。

## 使用当前 Iced 版本

Linux：完整解压 `Lumen-Iced-0.7.7-linux-x64.tar.gz`，进入目录运行 `./lumen-iced`。
环境、依赖及快捷键见 [Linux 使用说明](native/LINUX.md)。
Windows 基线：完整解压 `Lumen-Iced-0.7.6-windows-x64.zip`，运行 `Lumen-Iced.exe`，不要只复制 EXE。
包内提供 Neovim 与 Yazi；在终端输入 `nvim 文件.tex` 或 `yazi 文件夹`。
快捷键、公式与媒体预览、构建及测试方法见 [原生版使用说明](native/README.md)。
已有验收范围和包哈希见 [0.7.6 发布记录](docs/ICED_0.7.6_RELEASE.md)，
其中测试是 Windows 历史结果；Linux 本轮结果见 [验收证据 E13](EVIDENCE.md#e13--linux-077-预览版实机验收)。
OS 键盘/IME、macOS 和本次代码的 Windows 实机回归仍未完成。

## 分支与版本

| 分支/标签 | 用途 |
| --- | --- |
| `main` | 当前默认开发主线，Windows Iced 0.7.6 代码及后续维护 |
| `iced-native` / `iced-v0.7.6` | 保留原 Iced 0.7.6 基线；新开发以 `main` 为准 |
| `iced-linux` | Linux 0.7.7 预览版；Ubuntu 24.04 / WSLg x86_64 已构建、验收和打包 |
| `deprecated-tauri` | 弃用的 Tauri 0.10.0 归档分支，只保留历史与恢复用途 |
| `v0.10.0` | 原始 Tauri 0.10.0 不可变标签 |

Linux 的四份任务/状态/证据/交接文件保留在
[`iced-linux` 分支](https://github.com/Y-Deng/lumen-terminal/tree/iced-linux)，
[PR #1](https://github.com/Y-Deng/lumen-terminal/pull/1) 保持草稿；Windows 回归等剩余门槛见 STATUS。
版本与备份规则见 [VERSION_CONTROL](docs/VERSION_CONTROL.md)，
本次迁移边界见 [主分支调整记录](docs/ICED_MAIN_PROMOTION.md)。

## 历史 Tauri 文档（弃用）

以下保留旧 Tauri 版本的操作、构建和测试说明，**不适用于当前 Iced 程序**。
`src/`、`src-tauri/`、根目录 npm/Tauri 工具仍作为遗留源码保留，不作为默认开发入口；
当前开发入口是 `native/`。旧 ZIP/EXE 和标签不删除、不覆盖。

### Lumen Terminal 0.10.0（Tauri 历史归档）

真实终端，加上与内容位置对齐的 Web 富媒体层。技术栈：**Tauri 2 + Rust + React / TypeScript + xterm.js**。独立实现，未复制 Wave Terminal 代码。

开发方向是 **Lumen 自身实现 Zellij 式窗口管理**，不是运行或兼容 Zellij。本版增加任意树状平铺分屏、工作区标签页、本机布局保存，保留浮窗的拖动、八方向缩放、最大化/还原、焦点与叠放顺序、整组隐藏/显示。每个窗口持有自己的真实 PTY，布局操作不会重启 Shell/TUI。Kitty、SIXEL 和 Neovim 原位公式继续在窗口内渲染。

0.8 默认便携包不捆绑 Zellij，也不需要它。既有 0.6 包、兼容补丁和历史测试留在工作区，不修改系统 Zellij。当前只验收 Windows；WSL、Linux、macOS 暂缓。这是原生窗口管理的阶段性版本，不是 Zellij 全功能复刻。

## 立即体验

解压完整的 `Lumen-0.10.0-windows-x64.zip`，双击 `Lumen.exe`。不要只复制 exe；保留 `bin/`、`conpty/`、`integrations/`、`examples/`、`nvim/` 和 `yazi/`。

### 0.10：内置 Yazi，直接浏览照片

在新建的 PowerShell 或 CMD 中输入 `yazi`，浏览当前目录；输入 `yazi "C:/照片目录"` 可直接打开指定目录。↑/↓ 或 j/k 选文件，←/→ 或 h/l 进出文件夹，q 退出回到原 Shell。图片选中即预览，不必按 Enter；Enter 可能按 Yazi 默认打开规则调用系统应用。使用 Ctrl P 等 Yazi 自己的组合键前，可用 Ctrl G 切换 Lumen 按键透传。

随包固定官方 [Yazi 26.9.1](https://github.com/sxyazi/yazi/releases/tag/v26.9.1) 和 [mime-ext 扩展名识别插件](https://github.com/yazi-rs/plugins/tree/9558da93a257225536c5b2e230152efbe1efbbcf/mime-ext.yazi)。PNG/JPEG/WebP 自动预览已实测，不需要另外安装 Git 或配置 file.exe。文件类型按扩展名识别，不是内容嗅探。HEIC、SVG、PDF、视频缩略图等需要的 ImageMagick/resvg/Poppler/FFmpeg 未随包提供，不承诺开箱预览所有格式。

`bin/yazi.exe` 是原生启动器，保留参数、当前目录及退出码，加载 `yazi/yazi.exe`。临时配置只复制随包设置/插件，临时图片缓存与系统 Yazi 配置隔离，正常退出删除；强制终止可能留下临时目录。Yazi 自身的系统状态/日志仍遵循上游行为，这不是文件访问沙箱。既有用户配置不读取或改写，系统 PATH 不修改；便携文件缺失时报错，不回退系统 Yazi。Yazi 内的文本编辑规则调用随包 nvim；q 退出不会自动改变父 Shell 目录。

### 0.9.1：退出后自动关闭窗格

Shell 输入 `exit` 正常退出（退出码 0）后，自动关闭对应平铺/浮动窗格，合并空出的分屏，释放图片和公式层。其他窗格及工作区的进程不重启；后台窗格退出不会切走当前工作区。最后一个窗格退出后保留空工作区，可用 Alt N 新建，不退出整个程序。Shell 内运行的 `nvim` / Yazi 退出仅返回 Shell，不关闭窗格；直接启动的 Neovim 示例会随编辑器结束而关闭。启动失败、连接错误、非零/未知退出码保留诊断窗格，可用 Ctrl P → x 手动关闭。

### 0.9：终端优先、键盘优先

默认隐藏侧栏、顶部导航、介绍区、重复工具栏和页脚；工作区占满客户区，只保留 27px 标签栏和 24px 快捷键状态行。平铺窗格不显示标题栏，浮窗保留 19px 拖动条。Windows 系统标题栏仍保留。Ctrl Shift H 可随时恢复完整界面，偏好只存本机；不改变进程或布局。

键位对齐 [Zellij 默认配置的窗口管理部分](https://github.com/zellij-org/zellij/blob/v0.43.1/zellij-utils/assets/config/default.kdl)。箭头表示先按前缀并松开，再按后面的键，不是同时按三个键。

| 操作                     | 快捷键                                               |
| ------------------------ | ---------------------------------------------------- |
| 右分屏 / 下分屏          | Ctrl P → r / d                                       |
| 新窗格                   | Alt N，或 Ctrl P → n；浮窗组可见时新增浮窗，否则平铺 |
| 浮窗显隐                 | Alt F，或 Ctrl P → w；没有浮窗时创建第一个           |
| 当前窗格浮动 / 平铺      | Ctrl P → e                                           |
| 最大化 / 还原            | Ctrl P → f                                           |
| 关闭窗格                 | Ctrl P → x，Enter 确认，Esc 取消                     |
| 切换焦点                 | Ctrl P → hjkl / 方向键；或 Alt hjkl / 方向键         |
| 调整大小                 | Ctrl N → hjkl 向该边扩大；Shift hjkl 缩小；+/- 缩放  |
| 移动窗格                 | Ctrl H → hjkl / 方向键；平铺交换位置，浮窗移动 24px  |
| 新建标签（带默认 Shell） | Ctrl T → n                                           |
| 切换标签                 | Ctrl T → h/l 或 1–8；Tab 切上次标签                  |
| 重命名 / 关闭标签        | Ctrl T → r / x；关闭需要确认                         |
| 标签排序                 | Alt i / o                                            |
| 退出操作模式             | Esc 或 Enter；也可再按相同前缀                       |
| 按键透传                 | Ctrl G 开关；锁定时只有 Ctrl G 被应用拦截            |
| 显示 / 隐藏平铺标题      | Ctrl P → z                                           |
| 保存布局 / 完整界面      | Ctrl Shift S / Ctrl Shift H                          |
| 操作面板 / 预览          | Ctrl Shift P / Ctrl Shift B                          |

在 Neovim 中要使用 Ctrl P、Ctrl N、Ctrl H 等原快捷键，先按 Ctrl G 进入透传模式。状态行显示当前模式；锁定期间应用旧快捷键同样透传。应用内输入框、搜索框和确认对话框不受窗口模式键影响。关闭确认支持键盘 Tab、Enter、Esc。

这是窗口控制子集，不是全部 Zellij：没有堆叠布局、同步输入、会话 detach/attach 或插件管理，Ctrl O 仍为打开文件。大小调整受最小尺寸与可用空间约束。旧 Ctrl Alt 系列快捷键仍保留；以下鼠标操作需要先切到完整界面。隐藏的工具入口可通过状态行「操作」访问。

便携包内含官方 Neovim v0.12.6、Microsoft ConPTY 1.25.260930003。不需要安装 Node.js、Rust 或另行配置 nvim。系统需要 Microsoft Edge WebView2 Runtime。这是未签名的 Windows x64 开发版，不是安装器。

### 浮动终端

点击左侧「新建浮动终端」，或把任何现有终端切换成浮窗。这是应用内窗口，不是独立的 Windows 系统窗口。

| 操作                | 方法                               |
| ------------------- | ---------------------------------- |
| 新建默认 Shell 浮窗 | Ctrl Alt N / 左侧按钮              |
| 当前会话浮动 / 停靠 | Ctrl Alt F / 标题栏按钮            |
| 移动、缩放          | 拖动标题栏；拖动四边或四角         |
| 最大化 / 还原       | 双击标题栏，或最大化按钮           |
| 隐藏 / 显示所有浮窗 | Ctrl Alt H；隐藏后进程继续运行     |
| 切换可见终端        | Ctrl Alt ← / →；侧栏也可选中并置顶 |
| 关闭一个窗口        | 点击 ×，确认后结束该会话及其进程   |

例如后台运行 OpenCode，浮窗运行 Yazi，另一个浮窗编辑 Neovim。最多共 8 个会话；Yazi 与 Neovim 已内置，OpenCode 需自行安装。要浮动 CMD/Neovim 等非默认配置，先从「新建终端」或「原位编辑示例」创建，再按 Ctrl Alt F。浏览器模式只演示布局，明确标注未运行 Shell。

### 平铺分屏、工作区与布局保存

选中任意平铺窗格，用「左右分屏」或「上下分屏」继续嵌套，不局限于固定网格。分屏使用当前窗格的 Shell 配置；其他配置可从左侧「新建终端」选择。拖动分隔条调整比例，也可聚焦后用方向键调整。双击窗格标题栏最大化/还原；关闭窗格自动合并空分支。

| 操作                       | 方法                               |
| -------------------------- | ---------------------------------- |
| 左右 / 上下分屏            | Ctrl Alt V / Ctrl Alt S            |
| 新建工作区标签页           | Ctrl Alt T / 标签栏 +              |
| 切换、重命名               | 点击标签；双击名称或使用重命名按钮 |
| 跨工作区移动当前终端       | 顶部「移动当前终端到工作区」下拉框 |
| 保存 / 恢复 / 清除布局记录 | 标签栏保存、恢复、垃圾桶按钮       |
| 关闭整个工作区             | 标签 ×；确认后只结束该工作区的会话 |

浮动/平铺切换、标签切换、跨标签移动均保持同一个 PTY 和 xterm 实例。重新停靠会尝试恢复原来的方向、比例和相邻子树；相邻区域已改变时回退到可用位置。切换标签或隐藏浮窗不会停止进程；关闭窗口或工作区才会清理对应进程和图片。

最多 **8 个工作区、全应用共 8 个会话**。任意分屏指可自由嵌套左右/上下布局，不代表无限窗格。小窗口会缩小最小尺寸；很窄的窗格建议通过侧栏选择并最大化。

「保存布局」显式保存所有标签名称、树结构、比例、浮窗几何、可见性和 Shell 类型到本机 WebView 存储。下次启动自动恢复这些结构，**启动新进程**，不保存或重放命令，不恢复工作目录、终端输出、未保存文件或运行中的程序。关闭应用仍会结束全部会话；这不是 detach/attach。

同次运行中「恢复布局」复用匹配的现有会话，缺失会话重新创建，多余会话保留为浮窗，不会静默结束进程。合并后超过 8 个会话或配置不可用时，整次恢复被拒绝。已有但退出的会话不会因此自动重启。垃圾桶只清除恢复记录，当前窗口和进程不变。当前只有一个本机布局槽位，没有多套命名布局或导入/导出。

尚无 detach/attach、进程跨重启恢复、插件系统或跨系统窗口拖出。当前优先 Windows。

### Neovim 原位公式与图片

0.8.1 修复了普通终端找不到 `nvim` 的问题。在 Lumen 新建的 **PowerShell 或 CMD** 中直接输入：

```text
nvim
nvim notes.md
nvim "C:/工作目录/带空格的笔记.md"
```

不带文件名时打开空缓冲区；指定文件时在当前 Shell 工作目录中打开它。两种方式都会启动随包 Neovim 并自动加载公式/图片插件，不需要手动配置。退出编辑器返回原来的 Shell；`:w` 保存，`:q` 退出。分屏和浮窗中同样可用。

实现是随包原生 `bin/nvim.exe` 启动器，只对 Lumen 子终端添加 PATH，不修改系统环境或 PowerShell 配置。启动器直接转发参数，支持中文、空格、多文件和退出码。默认使用 `--clean -n -i NONE`，不读取用户 init.lua，不保存 ShaDa 或交换文件；公式预览仍只适用于支持的 Markdown/TeX 块。随包程序、runtime 或插件缺失时明确报错，不静默使用系统 Neovim。

更新后请启动 **新版本 Lumen.exe 并新建终端**；旧版本窗口和旧 Shell 的 PATH 不会自动改变。已有手动定义的 PowerShell `nvim` 函数/别名优先于 PATH，需在该会话中自行移除，或直接新建一个未定义该函数的终端。WSL 不会注入 Windows 启动器。

也可以继续点击示例按钮：

1. 点击左侧 **原位编辑示例**，打开真实 Neovim。
2. 公式已在文档原位置显示。输入 `:9` 并回车，按 `cc` 改写公式源码；按 `Esc` 显示修改后的公式，按 `u` 撤销。
3. 输入 `:18` 并回车，然后按 `zt`，看到图片直接显示在文档里。
4. 使用 `j/k`、`Ctrl-D`、`Ctrl-U` 滚动；`:vsplit` 可验证编辑器分屏。
5. 用 `:e C:/path/to/notes.md` 打开自己的文档；正常 nvim 操作保存。`:q!` 放弃未保存修改并关闭当前编辑器窗口。

示例按钮与命令行共用同一启动器及插件初始化，均不加载或修改现有 nvim 配置。示例按钮另附带 `examples/inline.md` 文件参数。

## 原位渲染范围

| 内容                                     | 当前行为                     |
| ---------------------------------------- | ---------------------------- |
| 独立 `$$ ... $$`，包括多行块             | Normal 模式原位 KaTeX 渲染   |
| 独立多行 `\[ ... \]`                     | 同上；不是完整 TeX 文档编译  |
| 独立 Markdown 图片行 `![描述](plot.png)` | 本地 PNG/JPEG/GIF/WebP/SVG   |
| 段落里的 `$x$`                           | 保留源码，暂不原位替换       |
| Markdown 反引号/波浪线代码围栏           | 不渲染里面的公式和图片       |
| Insert、Visual、命令行和 Neovim 内部浮窗 | 显示源码，避免遮住输入和选择 |
| 部分滚出屏幕的块                         | 回退源码，完整可见时恢复渲染 |
| 视频                                     | 目前仅侧栏预览，尚无原位播放 |

插件用 nvim 虚拟行预留空间，不转换或改写文件内容。默认公式区域 5 行、图片 12 行；超长公式目前可能裁切，可增加行数或关闭预览。渲染层不接管鼠标/键盘，复制得到的是源码。

`:LumenToggle` 开关原位显示；`:LumenRefresh` 在外部修改图片后刷新。图片上限 512 KiB，不读取 URL 或网络共享。文件超过 20,000 行或 2 MiB 时关闭自动扫描。每个快照最多 24 块，超额内容保留源码。

### 接入已有 Neovim 配置（可选，手动）

在自己的 `init.lua` 中添加以下代码并替换实际安装目录。仅在 Lumen 内 `TERM_PROGRAM=Lumen` 时激活。我们没有自动改动你的配置。

```lua
dofile([[C:/path/to/Lumen/integrations/nvim/lumen.lua]]).setup({
  math_rows = 5,
  image_rows = 12,
  debounce = 45,
})
```

验收的是干净配置 Neovim v0.12.6，不代表已验证 LazyVim 全部插件、折叠、复杂 conceal、diff 模式和所有鼠标行为。

## 普通命令行直接看图

便携包的 `lumen-cli.exe` 可选择三种协议，不启动本地网络服务。在 Lumen 的 PowerShell 中：

```powershell
& "$env:LUMEN_HOME/lumen-cli.exe" image "C:/path/to/plot.png" --width 64
& "$env:LUMEN_HOME/lumen-cli.exe" image "C:/path/to/plot.png" --protocol kitty --width 64
& "$env:LUMEN_HOME/lumen-cli.exe" image "C:/path/to/plot.png" --protocol sixel --width 64
```

CLI 默认 IIP，支持 PNG/JPEG/GIF/WebP；Kitty/SIXEL CLI 输入为 PNG，文件最多 4 MiB，宽度 1–160 列。SIXEL CLI 是便于验证的 64 色编码器，按 8 像素/列缩小、最多 4 百万像素；其他应用可输出更高色数的 SIXEL，解码器不受此 64 色限制。Kitty CLI 使用标准 4096 字符分块。

### 新功能演示

在 Lumen 的 PowerShell 中执行（仅当前子进程允许运行此自带脚本，不修改系统执行策略）：

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$env:LUMEN_HOME/examples/kitty-showcase.ps1"
```

演示标准 Kitty 控制序列，不依赖 Lumen 私有绘图 API。上方两块分别展示“图片在文字下面”和“图片在非默认单元格背景下面”。按 `T` 改调色板，`P` 暂停动画，`R` 继续，`Q` 清理并退出。使用备用屏幕并在正常退出时恢复演示修改的第 1 号调色板项；强制杀进程可能无法运行清理。

## 图像协议兼容范围

实现参照 [Kitty 图像协议](https://sw.kovidgoyal.net/kitty/graphics-protocol/) 和 [xterm.js ImageAddon](https://github.com/xtermjs/xterm.js/tree/master/addons/addon-image)。Kitty 的缓存、placement 和渲染由 Lumen 实现；SIXEL/IIP 使用上游解码器，上游实验性 Kitty handler 被显式关闭。

| 项目                                                                | 0.6 状态 / 证据                                                                                                                       |
| ------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| Kitty `a=q` 能力查询、安静响应、设备/像素尺寸报告                   | 浏览器测试；真实 Yazi 探测到 `kgp: true, sixel: true`                                                                                 |
| `f=24/32/100`、直接分块、zlib                                       | RGB/RGBA/PNG 像素测试；真实 ConPTY 超过 1 MiB 传输                                                                                    |
| `t=f/t` 本地文件/临时文件、`S/O`                                    | Rust 限制测试；真实桌面 `t=f` PNG 验证                                                                                                |
| `t=s` 共享内存                                                      | Windows 实现及真实内存映射单元测试；Yazi 此测试环境回退直接传输，不能算端到端 SHM 验收                                                |
| 图像 ID/number、多个 placement、缓存复用、大小/裁剪/像素偏移、`C=1` | 已实现，有浏览器像素/光标/响应测试                                                                                                    |
| 显式软删除/硬删除、清屏、备用缓冲区、历史滚动、重置                 | 已实现；特殊删除选择器仍需扩大交叉实现测试                                                                                            |
| Unicode placeholders、RGB/256 色 ID、underline placement ID         | 已实现；全部 297 个组合字符有宽度回归，Yazi 实机覆盖大于 34 列图片                                                                    |
| 正 z-index、透明叠加                                                | 像素测试通过                                                                                                                          |
| 负 z-index：`z<0` 在字形下；`z<-1073741824` 在非默认背景下          | WebGL 实际 framebuffer、DOM 回退截图、2x DPI 及 WebView2 实机截图像素检查通过                                                         |
| 主题索引 `f=8/16`、ANSI / 特殊颜色、zlib、动态调色板                | 像素测试、OSC 4 和主题切换测试通过；16 位格式是索引+alpha，不是 RGB565                                                                |
| 相对 placement、循环检测、父子清理                                  | 补齐虚拟父节点历史锚点、坐标删除、子树重挂接 32 层限制回归；跨局部滚动区域组合仍待扩大验证                                            |
| 动画帧上传/局部编辑/合成、客户端切帧、终端驱动播放                  | 加载等待/追加恢复、gapless 跳过、有限/无限循环、暂停/恢复、删除/重编号、alpha/覆盖、自拷贝和 256 帧边界已实现并测试；桌面实机动画通过 |
| 局部滚动区、RI、SU/SD、IL/DL、备用屏幕和历史滚动                    | 跨边界图片固定，区域内图片移动并永久裁剪；上下边界、裁后反向移动、历史恢复有像素测试                                                  |
| SIXEL 调色板/RGB、repeat、raster、透明背景、滚动开关                | 自动像素测试和真实 Yazi 预览验证                                                                                                      |
| 真实 Yazi 26.9.1                                                    | 直连两种驱动；Zellij 默认 SIXEL，显式禁用 SIXEL 后真实 KgpOld 路径；验证分屏、缩放、目录滚动和退出；见下述配置                        |

仍未达到“完全兼容”的具体差距：

- 索引格式依据 2026-10-17 获取的 [Kitty 当前协议源文档](https://github.com/kovidgoyal/kitty/blob/master/docs/graphics-protocol.rst)，不能假定所有现有客户端已支持。索引图按规范不允许动画/帧合成，返回 `ENOTSUP`；xterm 没有单独的 URL 悬停文字颜色，索引 254 使用默认前景色。
- 动画核心命令和状态已实现，但未与 Kitty 原生程序逐帧差分验证全部组合，也没有“完整兼容认证”。受控限额下返回 `ENOSPC`，不是 Kitty 的磁盘缓存/资源淘汰策略复刻。
- 文本 reflow 后的图像横向锚定、父子 placement 跨滚动边界、选择高亮与负层级组合仍需扩大验证。负层级和局部滚动使用固定版本 xterm 私有适配接口，升级依赖必须重新验收。
- SIXEL 沿用上游的 VT340 风格光标、共享调色板语义；不支持自定义像素纵横比、调色板动画等全部历史变体。
- Windows Zellij 0.45.1 官方版在历史测试中内层 PTY 丢字节；0.6 随包修补版的历史验收见下文，0.7 不再捆绑。tmux、SSH/WSL、所有 nvim 图像插件、Linux/macOS 尚未实机验收。协议支持不等于任意工具的所有工作流都通过。

Kitty 每张图限制 32 MiB 传输/解压数据、16,777,216 像素、最长边 16384，分块最多 16384 条；缓存 128 MiB，最多每缓冲区 256 张图/2048 个 placement。SIXEL/IIP 另有 128 MiB 缓存和 32 MiB 输入限制。超额资源会拒绝或淘汰旧图。多个终端会话的上限独立，不是全应用内存上限。

### 历史记录：0.6 的 Windows Zellij 兼容工作

以下仅为 0.6 历史结果，其中「随包」「便携版」指 0.6 包；不是 0.7 的依赖或验收目标。0.7 不包含 zellij/ 和 compat/，相关源码及证据保留在开发工作区。

官方 Windows no-web **Zellij 0.45.1**（下载包 SHA256 `e4684687ebabdaf5fba416df3db818f359c05b7121e949b62f9bf04984798919`）仍在本机失败。单纯升级版本或修改前端画布不能解决。已通过独立 Rust 最小程序定位：Windows 26100.8875 的系统 ConPTY 会过滤 Kitty APC 和 SIXEL DCS；Zellij 直接调用系统 `CreatePseudoConsole`，因此图片字节在到达 Zellij 解析器之前就消失。外层 Kitty 能力查询成功不能证明内层数据能通过。

对照程序绕过 Zellij 和画布，分别测试 flags 0/1/2/4/7/8：系统路径六组都丢失两种协议；显式加载 Microsoft ConPTY **1.25.260930003** 后六组都保留完整协议包。之前 Lumen 直连偶然成功，是 portable-pty 按 DLL 名从本机 PATH 找到了 WezTerm 的运行时。现在 Lumen 和随包 Zellij 都使用绝对路径加载配套 `conpty.dll` + `OpenConsole.exe`，不再依赖 PATH，也不修改 Windows 系统文件；缺失/冲突时报错，不静默回退。

另修复 Zellij 的 SIXEL 完全覆盖判定：相对交集坐标误与绝对屏幕坐标比较，使非左上角旧图未被回收。0.6 又修复共享图片存储用缓存数量分配 ID 导致的碰撞：删除旧图后，新图可能覆盖其他 pane 的活图或被待回收 ID 误删。现在使用存储级单调 ID。实际 SIXEL 模块五项回归通过；原始 0.45.1 的非零坐标替换、连续替换和跨 pane ID 回收三项失败。

Kitty 方面，Yazi 的 KgpOld 会把同一源图按单元格分块裁剪，原版 Zellij 仅按目标格数缓存，导致不同裁剪块混用。回移 [上游 PR #5623](https://github.com/zellij-org/zellij/pull/5623) 的裁剪键修复（提交 `03a8570c237b7f4e56fd4c213e9fd68ca42bdd3b`），并增加实际缩放像素尺寸、切换 host image ID 时删除旧 placement。12 项实际存储模块测试通过，原版在裁剪/像素尺寸隔离两项新增测试中失败。原生 Yazi 验收要求红绿蓝三个区域均存在，不以“画布有像素”替代图片正确性。

还捕获并修复间歇性输出污染：Zellij 的 Windows 尺寸轮询调用 Console API 时，ConPTY 可能发出光标查询/恢复，插入尚未完成的 Kitty APC 数据包。修补版让尺寸查询与完整、已 flush 的 stdout 帧持同一把锁，避免轮询插入帧中。保留修复前包含包内 `CSI 6n` 的失败字节记录；新增 12 次清图/重绘及按 Tauri 通道序号还原后的 APC 完整性检查。此处是 Zellij 本地规避，不宣称已修复任意 Windows 程序内部的并发输出。

| 实机检查（本地修补版 Zellij 0.45.1）         | Kitty           | SIXEL  |
| -------------------------------------------- | --------------- | ------ |
| 同一真实图片发送进程直连与分屏内显示         | 通过            | 通过   |
| 相邻 pane 不被图片覆盖                       | 通过            | 通过   |
| 改变 pane 宽度、全屏放大/恢复、字体缩放/恢复 | 通过            | 通过   |
| 内容滚动、Zellij 历史滚动与恢复位置          | 通过            | 通过   |
| 显式清图、重绘、关闭 pane                    | 无残留          | 无残留 |
| 带可见图片退出 Zellij，回到 Shell            | 无残留          | 无残留 |
| Yazi 26.9.1 分屏预览、切图、退出             | KgpOld 路径通过 | 通过   |
| Yazi pane/字体缩放、45 文件目录到底再返回    | 通过            | 通过   |

便携版的 Lumen 终端中执行 `zellij --version` 应为 **0.45.1**，再执行 `zellij` 即可使用。只给 Lumen 新建的子 Shell 添加随包路径；系统已安装的 0.44.1 和用户配置均保留。若你的 Zellij 配置显式关闭 Kitty，请自行开启 `support_kitty_graphics_protocol true`。这是 **Lumen 本地兼容修补版，不是 Zellij 官方二进制**，不包含 web server。源码补丁、版本、哈希、许可证位于 `compat/` 与 `zellij/`。

复现：`npm run test:conpty`、`npm run test:zellij`。默认图像能力套件共 25 项，`LUMEN_DISABLE_SIXEL=1` 的 Kitty-only 套件另有 15 项（含重复的 CLI 基础检查），失败会非零退出，保存截图、PTY 字节日志及探测报告。使用隔离配置/临时目录，仅清理自己创建的唯一会话，不运行 `kill-all-sessions`。保留官方版及本轮修复前失败基线。重建说明见 [compat/README.md](compat/README.md)。Zellij 官方兼容性说明见 [兼容性文档](https://zellij.dev/documentation/compatibility.html)。

### Yazi 使用

0.10 起直接输入 `yazi` 启动内置版本即可，常见照片的扩展名识别插件也已内置。默认保持 `TERM=xterm-256color`、`TERM_PROGRAM=Lumen`，让 Yazi 根据真实能力报告协商协议，不伪装终端。若绕过启动器运行自己安装的 Yazi，其依赖和配置仍由用户自行管理。

Kitty 驱动实机测试只在测试进程临时设置 `TERM=xterm-kitty`、`TERM_PROGRAM=kitty`、`KITTY_WINDOW_ID=1` 来选择该路径；**Lumen 不全局冒充 Kitty**，也没有安装 `xterm-kitty` terminfo。无需给普通使用场景照抄这组测试变量。

上述环境选择针对直连 Lumen。Yazi 26.9.1 识别到 Zellij 且两种协议均可用时优先选择 SIXEL，改 `TERM` 不会改变这一选择。0.6 新增显式启动开关 `LUMEN_DISABLE_SIXEL=1`，关闭 SIXEL 解码器及其 DA1 能力报告，Yazi 才会在 Zellij 内实际选择 `KgpOld`。探测报告确认驱动后再验收，不把 SIXEL 误记为 Kitty。普通使用保持默认即可；高级诊断可在启动 Lumen 的外部 PowerShell 中临时设置该变量，退出测试后移除变量，不修改系统环境。

本次隔离环境禁止 MSYS 命名对象目录，Git `file.exe` 无法启动。因此 Yazi 验收使用官方 MIT `mime-ext` 插件 `4848aac40731a852a5c39661037aec0d41eb7391`，不是伪造图像输出；实际图片解码和协议发送仍由 Yazi 完成。Yazi 下载包为官方 26.9.1，SHA256 `7c033e5f2de6355fd03d865319053fc97db780275974ed17653c057f5d0f8d21`。测试配置、缓存均在项目内，不修改用户配置。

## 其他功能

- PowerShell、CMD、WSL 入口；最多 8 个真实 PTY 会话、UTF-8/ANSI 真彩色、搜索、缩放和尺寸同步。
- `Ctrl Shift B` 切换侧栏；`Ctrl O` 打开文档、图片或视频。Markdown/TeX 文件每 2 秒检查保存变化。
- 侧栏支持 Markdown/GFM、行内/块级公式，以及 WebView 能解码的 MP4/WebM/Ogg。
- `Ctrl Shift T` 新建终端，`Ctrl Shift F` 搜索，`Ctrl Shift P` 快捷操作。
- 浏览器模式只验证界面和预览，不启动 Shell。

## 协议与代码

```text
真实 Shell / Neovim → ConPTY → Rust 字节通道 → xterm
                                            ├─ 字符/ANSI：终端网格
                                            ├─ OSC 1337：行内图片
                                            ├─ DCS SIXEL：调色板光栅图片
                                            ├─ APC G：Kitty 图片/placement/占位符
                                            └─ OSC 777：nvim 网格锚定的富媒体
```

插件发出 `ESC ] 777 ; lumen ; BASE64(UTF8(JSON)) BEL`。JSON 是完整替换快照：

```json
{
  "v": 1,
  "owner": "nvim",
  "cols": 100,
  "rows": 30,
  "background": "#14181b",
  "foreground": "#d6dedc",
  "items": [
    {
      "id": "window:buffer:line",
      "kind": "math",
      "row": 5,
      "col": 4,
      "width": 90,
      "height": 5,
      "source": "E=mc^2"
    }
  ]
}
```

位置从 0 开始，以终端字符为单位。图片项使用 `kind:image`、`mime`、base64 `data`。空 `items` 清除内容；网格尺寸不匹配时隐藏旧快照；切换终端缓冲区和会话结束时清除。OSC 777 不读取文件、不执行 HTML、不下载 URL。这是实验协议，不是跨工具标准；Kitty 文件传输的安全边界另见下文。

```text
src/TerminalPane.tsx             xterm、PTY 通道、输入队列
src/TerminalWindow.tsx           稳定挂载的浮动/停靠窗、拖动和八方向缩放
src/pane-layout.ts              窗口边界、叠放和焦点的纯状态机
src/split-tree.ts               任意二叉切分、尺寸约束、停靠位置恢复
src/layout-storage.ts          有界布局验证与保留现有进程的布局合并
src/WorkspaceControls.tsx       标签、重命名、布局操作和分隔条
src/RichAddon.ts                 网格锚定的富媒体层
src/KittyAddon.ts                Kitty 图片/placement/占位符/动画
src/KittyUnderlay.ts             xterm 背景/字形之间的合成适配、DOM 回退
src/kitty-animation.ts           独立动画状态机和定时器生命周期
src/kitty-protocol.ts            头部校验、限额、组合字符表
src/graphics.ts                  统一装配图像协议与 Unicode 11
src/rich-protocol.ts             协议与大小/位置校验
src/PreviewPane.tsx              可选文件预览
integrations/nvim/lumen.lua      nvim 扫描、虚拟行、screenpos 同步
src-tauri/src/terminal.rs        PTY、进程回收、背压
src-tauri/src/conpty_runtime.rs  Windows app-local ConPTY 固定加载
src-tauri/src/graphics.rs        受限文件和共享内存传输
src-tauri/src/bin/lumen-cli.rs   Kitty/SIXEL/IIP 图片输出命令
src-tauri/src/bin/nvim.rs        随包原生 nvim 启动器，保留参数、工作目录和退出码
src-tauri/src/nvim_launcher.rs   便携路径、运行时验证、子进程 PATH 与隔离参数
integrations/nvim/bootstrap.lua 示例和命令行共用的原位渲染初始化
tests/                          浏览器、协议和 Lua 测试
scripts/                        实机测试与便携版打包
compat/                         Zellij 0.45.1 修补和实际 SIXEL/Kitty 存储回归
```

终端原始输出渲染后 ACK，最多 256 KiB 未确认数据；输入按码点分块、串行写入。输出读取和进程等待分别在线程中处理，Windows 关闭伪控制台时仍排空管道，避免退出死锁。SIXEL 的 WASM 解码器初始化完成后才启动 PTY，避免冷启动丢首包；初始化失败报错而非静默丢图。Shell EOF 会在已排队输出处理完后清理 Kitty/SIXEL 和富媒体层。

## 开发与验证

验证环境：Windows x64、Node 24、Rust 1.91.1 MSVC、Visual Studio C++/Windows SDK、WebView2、Neovim v0.12.6。前后端依赖均有锁文件。为使用 APC parser，xterm 固定为 `6.1.0-beta.315`，图像组件 `0.10.0-beta.310`，其他插件也固定确切版本；这增加上游实验 API 风险。私有 buffer/marker/尺寸接口集中在 KittyAddon 的 CoreTerminal 适配层，不应盲目升级依赖。

```powershell
npm ci
npm run prepare:windows  # Windows x64：校验哈希并下载固定 ConPTY
npm run prepare:yazi     # 校验固定 Yazi 和 MIME 插件，不全局安装
npm run desktop
```

源码开发的 `desktop` / `desktop:build` 会先构建启动器。运行源码构建的应用时，需显式设置 `LUMEN_NVIM` 指向完整 Neovim 目录中的 `bin/nvim.exe`，或在源码根目录放置 `nvim/`。仅开发目录接受该覆盖；便携包始终使用随包 Neovim。普通便携用户无需设置环境变量。

```powershell
npm test
npm run test:ui
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
npm run desktop:build
cargo build --release --manifest-path src-tauri/Cargo.toml --bin lumen-cli
npm run test:native
$env:LUMEN_NVIM = 'C:/path/to/nvim.exe'
npm run test:rich
npm run test:graphics
npm run test:advanced
npm run test:floating  # 独立 PTY、PID 连续性和浮窗富媒体
npm run test:layout    # 嵌套分屏、标签、布局重启恢复、富媒体与进程清理
npm run test:nvim-command # PowerShell/CMD 直接输入 nvim、插件、文件参数及退出清理
npm run test:compact # 默认精简界面、Zellij 模式键、真实 Neovim 按键透传及进程清理
npm run test:exit # Shell 正常退出自动关闭，嵌套合并、浮窗、后台及末窗格
npm run test:yazi-command # PowerShell/CMD 裸命令、独立配置、PNG/JPEG/WebP、目录导航及清理
npm run test:conpty
& $env:LUMEN_NVIM --headless --clean -l tests/nvim-spec.lua
```

浏览器测试使用本机 Chrome，可通过 `PLAYWRIGHT_CHANNEL` 更改。`test:rich` 使用 `LUMEN_NVIM` 或本工作区下载的 nvim。测试便携包时设置 `LUMEN_APP` 指向 `Lumen.exe` 并取消 `LUMEN_NVIM`，以检查内置运行时。

原生测试应串行运行，避免桌面焦点竞争。使用进程专用的本地 WebView 调试端口；发布配置不启用调试端口，也不启动 HTTP 服务。测试证据在 `native-test-results/`。

`npm run package:portable` 只在验收通过后创建新版本目录，不覆盖已有版本，并核对浮窗和布局测试的 exe 哈希，防止使用旧结果。随后 `node scripts/verify-portable.mjs` 从不含 Zellij 的便携目录运行实机套件，证据保存在 `test-evidence/portable/`。历史 Zellij 测试入口保留供研究，不再是发布门槛。

0.8.1 验收套件：52 项前端单元、57 项浏览器、24 项 Rust 测试；桌面 7 项真实终端、9 项 Neovim/原位渲染、10 项图像协议（含真实 Yazi 与 Shell EOF 清理）、4 项高级 Kitty、12 项原生浮窗、14 项原生工作区/布局、11 项直接 nvim 命令检查。浮窗检查覆盖独立 PID、真实 ConPTY 列数、隐藏后运行、停靠/最大化不重挂载、Kitty/SIXEL 分窗隔离、叠放命中、关闭确认/进程回收、Neovim 公式滚动与退出清理。工作区套件验证嵌套分隔条的真实 ConPTY 行列数、跨标签移动及隐藏运行、同次恢复保留多余进程、Neovim 公式/图片切换和滚动、关闭标签的进程隔离、退出并重启 exe 后恢复布局但使用新 PID，以及恢复后图像重绘与清理。最终通过状态以随包记录为准，不是全面兼容认证。

0.9.0 套件增加至 62 项前端单元、63 项浏览器和 79 项桌面检查（原有 67 项加默认精简界面 12 项），Rust 24 项、Lua 11 项不变。新增检查使用真实 ConPTY 行列数、Shell/Neovim PID、图片像素和 Neovim 按键映射证据，验证 Ctrl G 透传、快捷键分屏/浮动/标签/关闭及清理。补测修复了 Esc 取消重命名时失焦误提交，以及退出通知先于尾部输出到达时的残图：每个退出后完成的输出包都重新清理图片和公式层，不丢弃尾部文本。旧鼠标流程显式切到完整界面回归，新套件不切换默认界面进行主要验收。最终结果以随包 test-evidence/portable/result.json 为准。

0.9.1 套件增加至 68 项前端单元和 87 项桌面检查，浏览器 63 项、Rust 24 项、Lua 11 项不变。新增 8 项实机检查覆盖用户三分屏场景、Shell/PID 与 xterm 身份保持、浮窗自动关闭、后台退出不抢焦点、无关会话退出不打断关闭确认、非零退出保留诊断，以及末窗格退出后的空工作区与新建。既有 Kitty/SIXEL、直接启动的 Neovim 与布局退出测试改为核实正常退出自动移除；非零退出仍核实尾部图像清理。

0.10.0 增加 4 项 Rust 启动器测试与 10 项内置 Yazi 实机检查：共 68 项前端单元、63 项浏览器、28 项 Rust、11 项 Lua、97 项桌面检查。Yazi 检查包括裸命令、路径转移、宿主配置隔离、缺失组件明确失败、PNG/JPEG/WebP 像素、中文路径、目录进出、文本选择清图、分屏/浮窗/缩放、CMD 和 q/关闭后的清理。便携包验收核对应用、启动器和内置 Yazi 二进制哈希。

测试包含前端协议单元、Rust 文件/共享内存/真实 ConPTY、Lua 插件、浏览器像素验证和原生桌面流程。历史 `test:graphics` 仍使用工作区的 Yazi 和固定版本 mime-ext，支持 `LUMEN_YAZI` 指定 Yazi 路径；新 `test:yazi-command` 必须使用随包启动器及运行时，不从工作区借用已安装 Yazi。图像测试证据在 `native-test-results/graphics` 与 `native-test-results/yazi-command`。这不是完整安全审计或兼容认证。

## 安全边界与未完成项

- Shell 和插件拥有当前用户权限，不是沙箱。插件会读取文档引用的本地图片，不应当作不可信文件隔离器。
- 无账户、遥测、文件上传；用户运行的命令仍可自行联网。
- KaTeX 禁用可信命令并限制展开；SVG 只在隔离的 `img` 中显示；不执行原始 HTML。CSP 增加 `wasm-unsafe-eval` 供图片解码器运行，仍不允许 JavaScript `eval`。
- 侧栏仅凭原生文件选择器授予的 ID 读取文件，文本上限 2 MiB、媒体 64 MiB；尚无视频流式读取。
- Kitty 文件传输与侧栏不同：标准 `t=f/t` 允许终端输出指定本机绝对路径，Rust 仅读取有界普通文件，拒绝 UNC、设备、管道、NTFS ADS 和敏感伪文件系统；错误统一为 EBADF，不返回路径/系统错误详情。`t=t` 只删除 OS 临时目录中名称包含 `tty-graphics-protocol` 的文件。共享内存只读、有界映射。SSH/不可信程序也能发这些控制序列，这不是文件访问隔离机制；不要运行不可信输出源。
- 暂无原位段落行内公式、原位视频、SSH 管理、持久会话、崩溃恢复或关闭窗口前的统一保存提示。关闭应用会结束会话，请先保存。
- 当前优先完成 Windows，WSL/Linux/macOS 按要求暂缓；保留既有入口不代表跨平台支持已完成。Zellij 当前实测限制见上文；OpenCode、SSH/多路复用器传递 OSC、中文 IME、长时间压力和非 Windows 平台未系统验证。
- 既有 TUI 不会自动获得富媒体语义；需要插件或显式输出协议，不能宣称任意终端工具都能自动把公式文本变成原位公式。
- 公开发布前还需完整依赖许可证核查、签名安装器及更多兼容与安全测试。
