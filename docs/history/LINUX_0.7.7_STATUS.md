# STATUS — 当前状态与边界

核对日期：2026-10-20（Asia/Shanghai）。范围与门槛见 [TASK](TASK.md)，本轮证据见 [EVIDENCE E13](EVIDENCE.md#e13--linux-077-预览版实机验收)。

## 当前结论

`iced-linux` 已实现并验证 Linux Iced 0.7.7 预览版，基于 `iced-native` 的 Windows Iced 0.7.6。
在 Ubuntu 24.04.4 / WSL2 x86_64、WSLg X11 上完成 release 构建、91 项 Rust 测试、
114 项真实窗口自动验收、Clippy、Lua/LazyVim 检查和独立打包。
Linux 使用入口为 [native/LINUX.md](native/LINUX.md)。运行不依赖 Tauri/WebView。

这是一份限定环境的 Linux 预览版。操作系统键盘/中文 IME、系统剪贴板人工流程、
Wayland 会话、多显示器 DPI 和本次共用改动的 Windows 实机回归尚未完成。
因此 A2 的人工部分、A9 的 Windows 部分仍开放；PR #1 保持草稿。

## 验收门槛

| 门槛 | 结果 | 证据与边界 |
| --- | --- | --- |
| A0 保留基线 | 保留源码与标签 | `iced-native` / `iced-v0.7.6` 仍为 `c184f22`；Tauri 原始标签保留。未写入原 Windows 包；本机未重算远端 Windows 包哈希 |
| A1 Linux 构建 | 通过 | Rust 1.97.1；91 项测试；Clippy `-D warnings`；release 日志 |
| A2 图形 Shell | 自动部分通过 | WSLg X11、Iced/wgpu、65 张窗口截图；内部事件触发，不是 OS 键盘/IME 人工验收；具体 GPU 适配器未记录 |
| A3 隔离工具 | 通过 | 包内 Neovim/Yazi；Unicode/引号参数、缺资源拒绝回退、用户配置保留、宿主配置未改写 |
| A4 公式布局 | 通过现有门槛 | 行内/编号/密集 256 公式、分屏/禅模式/菜单/光标重排；保留原文哈希 |
| A5 媒体 | 通过现有门槛 | PNG/JPEG/GIF/PDF；分页、缩放、Space leader；旋转 PDF 和源尺寸回归 |
| A6 协议与生命周期 | 通过已实现路径 | 真实 PTY Kitty/SIXEL、滚动/浮窗/动画；不表示完整 Kitty 扩展或 TUI 鼠标协议支持 |
| A7 进程和退出 | 通过 | 三类 Shell 退出均远低于 750 ms；GUI 两项各 20 ms；后台作业与私有缓存清理，保留非零退出诊断 |
| A8 独立运行包 | 通过 | 新目录封包；锁定运行时、插件、字体及许可证；8061 个文件哈希；中文路径重新解压和启动器复验 |
| A9 Windows 回归 | 部分完成 | 保留 Windows 分支和条件编译路径；没有本次代码的 Windows 编译/GUI 结果，不以历史 87/114 项结果替代 |

## 已修复的审阅问题

- Yazi 未展开的缓存模板、Windows 专用 opener、缺失 MIME 插件及非原子配置初始化。
- Linux 仅处理一个进程组、遗漏后台作业的清理：改为保留 session leader 到清理完成，以 pidfd 发送信号；覆盖正常和强制关闭。
- PDF 取消后的 Poppler 子进程/临时文件风险：父进程死亡信号、有限管道传输，不落地 PDF 临时文件；源尺寸按 96 DPI 及旋转处理。
- Windows 专用验收/封包脚本及硬编码字体：Linux 实际 PTY/窗口检查、tar.gz、随包 Noto CJK 和 Nerd Symbols。

## 版本与交付

- 实现提交 `773bce2`；随后合并远端 `b908f4e` 的主线政策，合并提交 `e975a37`。没有重写或覆盖远端历史。
- `main` 当前为 Iced 主线；`deprecated-tauri` 为旧 Tauri 归档。本任务仅更新 `iced-linux`，不将 Linux 自动合入主线。
- 完整运行目录：`../Lumen-Iced-0.7.7-linux-x64/`；压缩包和 `.sha256` 在相邻目录。
- 包内包含 65 张 GUI 截图和测试记录；仓库 [docs/evidence/linux-0.7.7](docs/evidence/linux-0.7.7) 保存主要报告、日志与代表截图。
- Linux 压缩包为本地交付，尚未上传为 GitHub Release 资产。源码远端同步以最终 `remote-refs.txt` 和 Git 状态核验为准。

历史 Windows 环境的 WSL/SSH 权限阻塞已不适用于本轮 Linux 工作区；历史失败原样保留于 E01–E12。
Linux session 清理不负责主动 `setsid` 脱离的守护进程，不是安全沙箱；本包要求 glibc 2.39（Ubuntu 24.04 基线）。
