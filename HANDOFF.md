# HANDOFF — Linux Iced 0.7.7

更新日期：2026-10-20（Asia/Shanghai）。先读 [STATUS](STATUS.md)、[EVIDENCE E13](EVIDENCE.md#e13--linux-077-预览版实机验收) 与 [Linux 使用说明](native/LINUX.md)。

## 工作区与版本

当前 Linux 工作区：`/home/dengyj/Desktop/LumenDevelopment/lumen-terminal`，分支 `iced-linux`。
基线 `iced-native` / `iced-v0.7.6` 为 `c184f22461a493236f8b27b1042d9df60e5bf192`。
实现提交 `773bce2`，合并远端文档更新 `b908f4e` 的提交为 `e975a37`。
`main` 已按另一次授权改为 Iced 主线，`deprecated-tauri` 保留 Tauri；不重置这些引用或旧标签。

## 已完成

Linux release、91 项 Rust 测试、Clippy、Lua/LazyVim 与 114 项真实 PTY/窗口验收通过。
运行包是同级 `Lumen-Iced-0.7.7-linux-x64.tar.gz`，完整解压后运行 `./lumen-iced`。
WSLg 环境未传递 DISPLAY 时可用 `DISPLAY=:0 WINIT_UNIX_BACKEND=x11 ./lumen-iced`。
本机 Poppler 已可用，没有安装 Tauri/GTK/WebKit 开发依赖。

原始 release 验收目录：`/home/dengyj/Desktop/LumenDevelopment/linux-release-acceptance-01`。
完整包带 `test-evidence/`；主要证据已归档到 `docs/evidence/linux-0.7.7/`。
源码指纹覆盖整个 `native/`（排除 target），因此即使只改 native 文档也要同步 manifest 与 verifier。
本轮合并仅修改 native README；已按相同二进制/运行时哈希复用 GUI 证据并重新执行 verifier、封包与重定位核验。

## 后续工作

1. 在 Windows 对当前共享代码运行构建、单测、GUI 回归；旧 Windows 0.7.6 验收不能代替本轮。
2. 人工验证 OS 键盘、中文 IME、系统剪贴板、不同 DPI；目前截图由内部事件驱动。
3. 在原生 Wayland 和其他目标发行版/GPU 上扩展验证。当前实际验收仅 Ubuntu 24.04.4 / WSLg X11，glibc 2.39。
4. 复核 PR #1 后再决定合入主线；本轮保持 draft，不发布 GitHub Release，不移动旧标签。

需要修改功能时使用新的运行包和验收目录，不覆盖已封包证据。
运行时准备脚本固定 Neovim/Yazi/字体 SHA-256；34 个插件沿用原锁文件。
保持宿主编辑器配置不变；状态位于 XDG state 路径，用户已有修改不覆盖。
后台进程清理只覆盖 PTY session；主动 setsid 脱离的进程不属于该边界。

历史 Windows WIP、Git bundle 恢复与主线迁移记录见 E11/E12 和
[版本策略](docs/VERSION_CONTROL.md)。它们是历史快照，不包含本轮新的 Linux 可执行包。
