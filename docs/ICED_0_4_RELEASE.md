# Iced 0.4.0 Windows 原生预览版验收 — 2026-10-18

仅更新 `iced-native`；基线提交为 `97f634a7af74bc9c4f60e313109ffb0a265aae89`。
稳定版 `main` 仍为 `92188fb7cfb1375719366f198404fbf2f6e0dfdf`，
`v0.10.0` 标签对象仍为 `6e1c6d997beafb6bd5dc3ee53542addc382d207c`。
GitHub 仓库仍为私有，默认分支仍为 main。稳定版和旧 Iced 包均保留。

## 本次实现

- `nvim photo.png`、`:edit photo.jpg`、`:LumenImage path.webp` 可直接显示本地图片；
  图片缓冲区只读，不把二进制图片作为可写文本。PNG/JPEG/WebP 解码在 Rust 后台线程完成。
- Markdown 独占一行的本地图片链接可预览，支持带空格/中文文件名。
  自动读取限制在文档目录及子目录；不请求 HTTP、不读 UNC、不调用 ImageMagick。
- 每文件 2 MiB、4096 边长、8M 像素；每帧资源/字节/解码内存都有上限。
  同一图片在多个窗口共享传输资源和解码句柄。关闭会话释放后台缓存。
- 分式、积分、求和等行内公式默认使用 4 行的显示空间和展示式数学排版；
  同一源码行只预留一次虚拟行，不写入文本，不覆盖下一行。
  `:LumenInlineRows 1..8` 可调整，1 为旧的紧凑样式。普通公式仍保持一行。
- 包含后续换行正文的复杂行内公式保守回退为源码，避免遮住折行文字。
- 新隔离配置目录 `LumenIced/nvim-0.4`；原 Desktop 配置、0.3 用户副本和稳定版不覆盖。

## 发现并修复的实际输出问题

初次实测发现 JPEG OSC 帧混入 TUI ANSI 重绘，且预留行没有及时反映到屏幕。
插件不再直接 `io.stdout:write`，改用 Neovim 0.12 的 `nvim_ui_send`，
将预览数据交给 TUI 自身串行输出；放置虚拟行后强制重绘，再读取屏幕几何。
使用方式依据 [Neovim 官方 API](https://neovim.io/doc/user/api/#nvim_ui_send())。
最终 PTY 记录的 32 个富媒体帧和解压副本的 34 个帧均可完整解码，未混入控制字节。

## 验证结果

- `cargo test --locked`：50 项通过（主程序 48、启动器 2）。
- `cargo clippy --all-targets -- -D warnings`：通过。
- Lua：公式/图片扫描、复杂操作符行高、路径限制、实际 PNG/JPEG 读取、越界目录拒绝、
  图片只读和原文件未变化检查通过；隔离 LazyVim 配置与个人键位检查通过。
- 最终便携运行目录：53 项真实 ConPTY + Iced/wgpu 验收通过。
- ZIP 解压后：全部 8,583 个清单文件哈希一致，再运行 53 项验收全部通过。
- 包内截图包括直接 PNG/JPEG、Markdown 图片、Neovim 内部分屏、嵌套外部分屏、
  浮窗，以及同一行的分式和积分。人工查看确认分母/积分上下限和下方正文完整。
- 保留 Kitty/SIXEL 动画、滚动、重排、删除、退出清理回归。
- 最终原始包验收结束时，各终端 graphicsErrors/richFrameErrors 均为 0，覆盖层均为空。

测试目录为工作区 `work/iced04-portable-01` 与 `work/iced04-unpacked-acceptance`；
便携包内 `test-evidence` 包含首轮最终验收结果、验证日志和截图。
这些是程序内部事件、真实 PTY 与 GPU 截图验收，**不是 OS 键盘/中文输入法验证**。

## 产物校验

文件：`Lumen-Iced-0.4.0-windows-x64.zip`，65,229,898 字节。

| 项目 | SHA-256 |
| --- | --- |
| ZIP | `3ad819952d72417fea16120372b660b014966de48fdf7ab513bb8e3ebcc6e58a` |
| Lumen-Iced.exe | `e18fa732f229ce0fdef5e5649055499c782825bb6d18615b00f6a1ee1625dbf0` |
| bin/nvim.exe | `daa324135cf0c03dbe0517d9792e3364059b6220db5ab64e35bd65196ad77769` |
| native 源码指纹 | `7bd723a6d80941df7f0d5000162a12932944ada57c0c9778fce8aa29a34b7758` |
| 未变的稳定版 ZIP | `c21aa58bded80b1dc73795349fdfcc317856cb5a3712a8015ee26301aa74a32e` |
| 未变的 Iced 0.3 ZIP | `35b3310e3fa116a2e09da3797bd2717bf8774b5a1c681eb3b88e07ec194ed6c2` |

## 边界

Neovim 内图片为静态预览，不支持 GIF/PDF/SVG/远程图片或内嵌视频；不等于完整 image.nvim。
公式仍受源码水平宽度限制，极宽或复杂嵌套公式应改用独立展示块。
图片锚点滚出窗口顶部时暂不保留局部残片；外部文件变动用 `:LumenRefresh` 重读。
Kitty/SIXEL 尚存的完整协议差距见 native/README.md。Linux/macOS、不同 GPU/DPI 未验证。
源码在 GitHub 的独立分支版本控制；本 ZIP 是本地交付，不宣称上传了 GitHub Release 二进制。
