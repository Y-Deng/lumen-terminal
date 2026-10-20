# Lumen Iced 0.7.6 — Windows 原生预览版

Linux Iced 0.7.7 预览版的构建、运行和验收说明见 [LINUX.md](LINUX.md)。
以下保留 Windows 0.7.6 基线说明，历史 Windows 结果不代替新版本回归。

当前默认主线为 `main`，以已验收的 Windows Iced 0.7.6 为基线；
`iced-native` / `iced-v0.7.6` 保留迁移前的原生版本引用。
旧 Tauri 程序已转为 `deprecated-tauri` 弃用归档，原始标签 `v0.10.0` 不变。
两种程序的包和配置仍可并存，不自动覆盖旧安装。这不是完成 Kitty 全兼容的声明。

## 运行

完整解压 `Lumen-Iced-0.7.6-windows-x64.zip`，双击 `Lumen-Iced.exe`。
不要只复制 EXE。需要 Windows x64、可用的 wgpu 图形后端；目前仅在开发机验收。
在 PowerShell 中直接输入 `nvim 文件名` 或 `yazi 文件夹`。
Yazi 用 `j/k` 或方向键选择图片，`q` 退出；本版通过实际终端协商使用 SIXEL 预览。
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
| 显示 / 隐藏浮窗组 | `Alt F`，或 `Ctrl P` 后 `w`；尚无浮窗时创建一个 |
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
最多 8 个终端、8 个工作区。与 Zellij 的默认键位尽量相近，但不是完整复刻。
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
也不再将高公式压缩到指定行数。极高公式超出 8 行时保留源码并提示。
演示：`nvim "$env:LUMEN_HOME\examples\readable.md"`。预留空间只影响显示，不写入文件。
光标移入行内公式会露出源码，移开后恢复预览。占位随 Neovim 的折行、横向滚动和分屏移动。
0.7.4 使用排版引擎的真实数学基线对齐正文，不再在预留区域内垂直居中。
按实际字形分别预留上下空间；增加空行不会让公式下沉，括号和下标也不改变基线。
换行导致占位断裂或高公式与正文冲突时，原位置显示 `[math]`，
完整图片自动放到紧邻该段的独立预览行。扩宽窗口后重试行内排版，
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
失败时保留源码，并在 Neovim 行尾标记“公式预览失败”。输入 `:LumenErrors` 查看行号和详细原因，
修正后提示自动清除；`:LumenRefresh` 可手动重试。超出 256 项或行内宽度限制时也会提示。
演示 `nvim "$env:LUMEN_HOME\examples\dense.md"` 包含 96 个不同的行内公式、编号和一个故意写错的公式。
Neovim 原文件和撤销历史不变；关闭预览恢复窗口原先的 conceal 选项。

## TeX 原文件预览（0.7.0）

`nvim 文件.tex` 自动识别 `$...$`、`\(...\)`、`$$...$$`、`\[...\]`，
以及 `equation`、`align`、`gather`、`multline`、`displaymath`、`eqnarray` 和相应星号环境。
`\label` 仅在渲染副本中略过，源文件不变；显式 `\tag` 仍显示，不进行全文自动编号或引用解析。
光标进入环境起止行之间会显示整个环境源码，其他环境保持预览。

`\includegraphics{images/photo}` 支持省略扩展名、`\graphicspath` 及 PDF 的 `page=N`。
显示本地 PNG/JPEG/WebP/GIF/PDF；路径须留在文档目录内。图像在预览区域等比显示，
不模拟 LaTeX 的浮动体布局及所有长度/裁切参数。进入 `figure` 环境可编辑图像源码。
基础 `tabular` 的 `l/c/r` 列、文字和 `$...$` 单元格公式可渲染为简化表格；
最多 12 列、40 行，不复刻 booktabs 的精确样式。

这是原生局部预览，不是完整 TeX 编译器。自定义宏、TikZ、EPS、合并单元格及复杂宏包排版
尚不支持；不执行外部命令或安装宏包。识别到的失败项保留源码并显示诊断，`:LumenErrors` 查看原因。
注释与 verbatim/lstlisting/minted 内的内容不渲染。不会修改论文原文、撤销记录或系统 Neovim 配置。

## Neovim 中看图片

在 Lumen 终端输入 `nvim 'C:\图片\photo.png'`；已在 Neovim 内可以使用 `:edit 路径.png`
或 `:LumenImage 路径.png`。图片缓冲区只读，避免把二进制照片误写成文本；`:q` 关闭。
支持 PNG、JPEG、WebP 静态图、GIF 动画及多页 PDF（Windows 自带 PDF 渲染组件）。
`nvim 'C:\文件\动画.gif'` 或 `nvim 'C:\文件\文档.pdf'` 即可直接打开，不需要浏览器或外部转换器。

查看器键位：`+` / `-` 放大缩小，`0` 适应窗口；图片用 `h/j/k/l`、方向键和滚轮平移；
空格暂停/恢复 GIF，`q` 关闭查看窗口。

PDF：`n` / `PageDown` 下一页，`p` / `PageUp` / `b` 上一页，
`gg` 首页、`G` 末页、`数字G` 指定页，`gp` 输入页码；也保留 `[` / `]` 和 `Ctrl B/F`。
适应窗口时 `j/k`、上下方向键和滚轮翻页；放大后先平移，到页边界再翻页。
翻页键无需等待组合键超时。快速连续翻页取消过期请求，以最后一次请求为准；
解码期间保留上一页并标明正在加载及当前显示页码。视口内有页码、缩放和按键提示。
0.7.1 取消 PDF 缓冲区的空格映射，保留空格作为 Neovim 的 leader 键；
例如 `<Space>|` 分屏照常使用。GIF 的空格暂停/恢复保持不变。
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
每个终端私有磁盘缓存最多 256 MiB，Neovim 最多缓存 8 个资源页，单视口最多 8 个资源，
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
node scripts/prepare-windows-runtime.mjs
node native/scripts/prepare-lazy.mjs
cargo test --locked --manifest-path native/Cargo.toml
cargo clippy --locked --manifest-path native/Cargo.toml --all-targets -- -D warnings
cargo build --release --locked --manifest-path native/Cargo.toml
```

先打包生成独立原生运行目录（其中含原生 Neovim 插件），开发运行使用该目录：

```powershell
native/target/release/lumen-iced.exe --runtime-dir ../Lumen-Iced-0.7.6-windows-x64
```

可选参数：`--cwd DIR`、`--state-file FILE`。验收参数 `--self-test NEW_DIR` 只接受一个
不存在的新目录，生成自有测试文件、真实 PTY 记录、wgpu 截图和 `result.json`。
验收使用程序内部事件和 PTY 输入，不是桌面键盘/IME 自动化。
以 `result.json` 中 `failure: null` 为成功标准；GUI 子系统的退出码不能代替该检查。
建议用等待 GUI 进程结束并校验报告的入口，例如：

```powershell
node native/scripts/smoke.mjs ../Lumen-Iced-0.7.6-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.7.6-windows-x64 ../../work/iced-acceptance-new
```

打包是独立操作，拒绝覆盖已有发布目录：

```powershell
node native/scripts/package.mjs ../Lumen-0.10.0-windows-x64 ../Lumen-Iced-0.7.6-windows-x64
node native/scripts/smoke.mjs ../Lumen-Iced-0.7.6-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.7.6-windows-x64 ../../work/iced-acceptance-final
node native/scripts/verify.mjs ../Lumen-Iced-0.7.6-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.7.6-windows-x64 ../../work/iced-acceptance-final
node native/scripts/seal.mjs ../Lumen-Iced-0.7.6-windows-x64 ../../work/iced-acceptance-final
```

输出的 SHA-256 清单覆盖便携包文件；`Cargo.lock` 固定原生依赖；原生测试不能替代稳定版测试。
稳定 GitHub 备份的核验记录见 `docs/GITHUB_BASELINE_VERIFICATION.md`。

新增回归包括真实 Neovim 公式/编辑/浮动/滚动/退出，以及真实 ConPTY Kitty 动画与两种协议的图片回滚显示。
测试截图和结果随便携包放在 `test-evidence`，具体覆盖范围见结果 JSON。
