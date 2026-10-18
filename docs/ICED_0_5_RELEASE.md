# Iced 0.5.0 Windows 原生富媒体预览版

仅更新 `iced-native`，基线提交 `05c78e05515d4f04d79eb7ab9c103fe027da67df`。
稳定版 main 保持 `92188fb7cfb1375719366f198404fbf2f6e0dfdf`，
v0.10.0 标签对象保持 `6e1c6d997beafb6bd5dc3ee53542addc382d207c`。
GitHub 仓库 Y-Deng/lumen-terminal 仍为私有，默认分支 main。旧稳定包和 Iced 0.4 包不变。

## 实现

- `nvim photo.png` / `nvim animation.gif` / `nvim document.pdf` 或 `:LumenImage 路径`。
  图片/PDF 以只读缓冲区打开，不向原始二进制文件写入文本。
- 图片源文件上限由 2 MiB 提升到 32 MiB，16384 边长、64M 像素；PDF 上限 64 MiB。
  静态预览最长边 2048，GIF 最长边 1024、最多 120 帧、总帧数据 64 MiB。
  超限拒绝，不静默截短动画。高倍率缩放目前放大现有预览，不重新获取原图细节。
- GIF 按帧延时播放、有限或无限循环，空格暂停/恢复。无循环扩展的 GIF 只播放一次。
  GIF 帧合成及 disposal 由 image 解码器处理；循环扩展单独解析，避免把“无扩展”误判为无限循环。
- PDF 使用 Windows.Data.Pdf 后台逐页渲染，无浏览器、无额外转换器；`[` / `]` 翻页。
  页面是光栅预览，不包含文本选取/搜索、链接、表单或加密文件密码输入。
- 查看器 `+/-` 缩放、`0` 适应窗口、`h/j/k/l` 或方向键平移；活动查看器的滚轮映射为上下平移。
  命令为 `LumenZoom 200`、`LumenPan 0 20`、`LumenPage 2`、`LumenPause`。
  Markdown 的 LumenZoom 调整预留行高，而不是遮盖相邻正文。
- Markdown 的本地 GIF、图片及 PDF 首页预览保留目录约束；部分滚出顶部的图片按虚拟行裁剪，
  不跳回完整小图。分屏、浮动、缩放使用各自视口边界。插入模式仍显示源码。
- 隔离配置升级到 `LumenIced/nvim-0.5`，原 Desktop/nvim、系统 Neovim、旧用户副本均不覆盖。

## 进程和缓存

每个 PTY 拥有独立临时目录，通过环境变量交给其子进程。Neovim 用显式 argv 调用随包
`bin/lumen-media.exe`，最多一个后台请求，取消时有代际检查；不用 shell 拼接命令。
解码器具有 20 秒看门狗、Windows Job Object 768 MiB 进程内存上限；它不是安全沙箱。
终端 OSC v2 只传不可变资源 ID 和几何，不重复传输大文件。GUI 只接受所属目录中的受限 ID，
校验缓存文件类型、签名、尺寸、帧数、字节数和尾部数据，不从 OSC 打开任意路径或 URL。
兼容保留旧 v1 小图帧。磁盘缓存每终端 256 MiB，Neovim 缓存 8 个资源页，工作线程缓存 128 MiB。
正常退出 Neovim 删除其资源；关闭 Shell/窗格释放整个私有目录和子进程树。
进程被外部强杀或系统崩溃后的全局临时目录回收不在本次验收范围。

## 验证

56 项 Rust 测试通过（GUI 49、启动器 2、媒体集成 5），Clippy all-targets -D warnings 通过。
Lua 验证真实大图/GIF/PDF 解码、取消后重试、目录约束、只读、原文件未变与缓存清理；
独立 LazyVim 验证保留。最终便携目录的 66 项真实 ConPTY + wgpu 验收通过。
ZIP 解压副本全部 8,613 个文件哈希匹配，再运行 66 项验收全部通过。
证据目录为工作区 `work/iced05-portable-01` 和 `work/iced05-unpacked-acceptance`，
最终便携包中的 `test-evidence` 含首轮验收报告、单元/Lua/LazyVim 日志和实际渲染截图。
包括原有 Neovim 公式、Kitty/SIXEL、Yazi、分屏/浮动/滚动/退出，以及新增大图 400% 缩放、
左右平移、GIF 帧切换/暂停/恢复、PDF 两页切换/放大/垂直平移/内部分屏、部分滚出图片和退出清理。

PDF 夹具以 ReportLab 生成并将 Base64 固定到测试源码；用 Poppler 独立渲染两页并查看，
再查看最终程序的实际 wgpu 页面截图。PDF 页面文字完整，放大平移时按窗口裁剪。
验收使用程序内部事件和真实 PTY 输入，不是 OS 键盘/中文输入法验证。
开发期修正了 PDF 截图早于异步完成、PowerShell 输入早于就绪两处验收时序问题。

## 产物校验

便携包 `Lumen-Iced-0.5.0-windows-x64.zip`，72,255,202 字节，含 8,613 个清单文件。

| 项目 | SHA-256 |
| --- | --- |
| ZIP | `83295bce4e82dbb38eb250389c82a3e6912b8660287a051d8d0bd58195b7b10c` |
| GUI | `8b0c4cbd9831576ff164008b20d3635c9d1475693ffbaaef63b338b4e1b86e33` |
| 媒体解码器 | `706962b50e6e19dac303d8f6e5dcdaea772ec579f63a4a4858d52a273c9b3d3b` |
| Neovim 启动器 | `7d8a5b0ac8521b02e951a0ea1390b844b8eeaef7de21bfca0d26f0a82395a6e6` |
| native 源码指纹 | `9c57b78a47d68f6c2cd8b01874162399d4576815836d2768376613e59789ce44` |
| 保留的稳定版 ZIP | `c21aa58bded80b1dc73795349fdfcc317856cb5a3712a8015ee26301aa74a32e` |
| 保留的 Iced 0.4 ZIP | `3ad819952d72417fea16120372b660b014966de48fdf7ab513bb8e3ebcc6e58a` |

## 支持边界

本次交付仅 Windows x64；Linux/macOS、不同 GPU、多显示器 DPI 未验证。
视频、SVG/远程图片、完整 Kitty/SIXEL 协议兼容仍未完成，详见 native/README.md。
GitHub 提交的是源码；便携 ZIP 在本地交付，不宣称上传 GitHub Release 二进制。
