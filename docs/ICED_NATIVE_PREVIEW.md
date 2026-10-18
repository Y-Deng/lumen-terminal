# Iced 迁移首个可运行里程碑 — 2026-10-18

## 版本隔离

`main` / `v0.10.0` 保留 Tauri 稳定版，基线提交
`92188fb7cfb1375719366f198404fbf2f6e0dfdf`。
新增代码仅在 `iced-native` 的 `native/`，以及本核验记录。
没有修改稳定版的 React、Tauri、Neovim/Yazi 插件、发行包或用户配置。
原生版直接复用固定 ConPTY 加载器源码，以及便携包中的隔离工具启动器。

## 已交付范围

Iced/wgpu 原生窗口、自定义终端 Widget、alacritty_terminal 字符内核、真实 ConPTY；
嵌套平铺、浮窗、标签、同一进程浮动/平铺、保存及恢复独立布局；基本选择/复制/粘贴；
Yazi 的 SIXEL PNG/JPEG 预览；Kitty inline 静态 RGB/RGBA/PNG 的基本解析与显示。
窗口关闭确认绑定原始目标；成功退出自动移除窗格；Windows Job Object 管理子进程树。

这是迁移首版，不是完整 Kitty/SIXEL 兼容版本。协议与交互缺口见
[`native/README.md`](../native/README.md)。原生公式排版尚未实现，源文本不会被隐藏。

## 验证证据

- `cargo test --locked --manifest-path native/Cargo.toml`：20/20 单元测试。
- `cargo fmt --manifest-path native/Cargo.toml -- --check`：通过。
- `cargo clippy --locked --manifest-path native/Cargo.toml --all-targets -- -D warnings`：通过。
  构建环境有增量缓存 hard-link 回退为 copy 的提示，不是源代码诊断。
- `cargo build --release --locked --manifest-path native/Cargo.toml`：通过。
- 独立便携包实际 EXE 的程序内验收：19/19，`failure: null`，退出码 0。
- 验收 EXE SHA-256：`9ff15ba3ce039f686e57a31074a35e3ea6379743e04259a25fd282e887ba596c`。
- 便携包测试目录：本地 workspace 的 `work/iced-native-portable-01/`。
- 该目录包含 `result.json`、七张实际 wgpu 截图，以及测试专用 PTY 原始输出。
  Yazi 实际图像数据走 SIXEL；另有独立 Kitty RGB 发送/删除验收。

验收覆盖 Shell、内置命令、Neovim 进入/退出、Yazi 红色 PNG → 绿色 JPEG、
图像实际像素、分屏/浮动时 PID 不变、退出图像清理、关闭取消与确认、自动收起退出窗格、
独立标签、关闭窗格的后台子进程清理、布局重载创建新进程、静态 Kitty、终端文本历史滚动。
截图检查不把“缓存里有图片”当成“屏幕上显示了图片”。

程序内验收向真实 PTY 发送测试命令，并驱动应用内部事件。不是实际 OS 键盘、鼠标、IME
端到端测试。`computer-use` 技能禁止自动操作终端类应用，因此未用桌面自动化操纵本程序。
不能据此声称真实输入法、多显示器 DPI、不同 GPU 或长期高负载已经验证。
启动 Shell 后测试会等待初始化完成；早期脚本过早发送命令曾出现首字符丢失，调整为等待
2 秒后通过。高速启动输入是否存在更普遍竞态仍需专项测试，不把等待当作协议层修复。

终端图片复杂滚动、负层级/前景的精确合成、多 placement、动画等仍需专项实现和回归。
本次只验证普通文本历史滚动，不宣称图片滚动兼容完成。未开展 Linux/macOS 验收。

## 复现

构建、运行、测试与独立打包命令见 [`native/README.md`](../native/README.md)。
`native/scripts/package.mjs` 拒绝覆盖既有目录，保留工具许可证并收集原生 Cargo 依赖通知。
`native/scripts/smoke.mjs` 等待 GUI 进程并核对结果，记录被测 EXE 哈希。
`native/scripts/seal.mjs` 核对验收哈希，封存截图/报告，生成文件清单、ZIP 和 SHA-256。

稳定版 ZIP 再核验仍为
`c21aa58bded80b1dc73795349fdfcc317856cb5a3712a8015ee26301aa74a32e`。
GitHub 基线详细备份核验见 [`GITHUB_BASELINE_VERIFICATION.md`](GITHUB_BASELINE_VERIFICATION.md)。
