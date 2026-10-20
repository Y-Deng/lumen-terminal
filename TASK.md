# TASK — Lumen 富媒体终端

更新日期：2026-10-20（Asia/Shanghai）。
项目根目录：`C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\outputs\lumen-terminal`。
本文描述目标与验收要求，不代表所有目标已经完成。当前事实见 [STATUS.md](STATUS.md)，证据见 [EVIDENCE.md](EVIDENCE.md)，接手入口见 [HANDOFF.md](HANDOFF.md)。

## 1. 项目目标

开发保持终端操作方式、同时可原生呈现公式和富媒体的桌面终端：

- 运行真实 Shell、Neovim、Yazi 等 TUI，不以模拟编辑器替代真实程序。
- Neovim 插件负责源码识别、预览占位、展开/收起和窗口位置；原生终端负责图片显示、裁剪和协议传输，不改写用户论文原文。
- 支持行内/展示公式、编号、失败提示，以及图片、GIF 和多页 PDF。
- 提供类似 Zellij 的平铺分屏、浮动窗格、工作区标签、布局保存及相近快捷键；浮动/平铺切换不重启进程。
- 兼容已实现和验证的 Kitty/SIXEL 路径；“完整兼容所有工具/协议”是长期方向，不是当前完成结论。

## 2. 版本与架构边界

| 路线 | 代码入口 | 定位 |
| --- | --- | --- |
| Windows Tauri 0.10.0 | `src/`、`src-tauri/`；React/xterm.js + Rust/ConPTY | 弃用归档 `deprecated-tauri`；原始标签 `v0.10.0` 不变 |
| Windows Iced 0.7.6 | `native/`；Iced/wgpu + alacritty_terminal + portable-pty；MiTeX/Typst 公式图片 | 当前 `main` 主线；已有本机验收，保留 `iced-native` / `iced-v0.7.6` |
| Linux Iced 移植 | `iced-linux` 分支中的 `native/` 改动 | 当前开发任务；没有可交付 Linux 包 |

原生模块：`backend.rs` 管理 PTY，`core.rs` 管理终端状态，`graphics.rs` / `animation.rs` 处理图片，`formula.rs` / `anchors.rs` / `tracking.rs` 管理富媒体定位，`widget.rs` 绘制，`layout.rs` / `app.rs` 管理工作区。Neovim 集成位于 `native/integrations/nvim/`。

## 3. 当前任务范围

以 Windows Iced 0.7.6 为基线开发 Linux x86_64 预览版，允许使用用户的 WSL2 环境测试。

范围内：

1. Linux PTY、交互式 Shell、退出通知、子进程与缓存清理。
2. Linux/XDG 路径、内置 Neovim/Yazi 启动器和隔离配置。
3. 复用公式、Kitty/SIXEL、图片与 GIF 渲染；补齐 Linux PDF 解码。
4. WSLg 下的实际窗口、Neovim/Yazi、分屏/浮动/滚动/缩放验证。
5. Linux 依赖准备、独立打包、许可证、校验和及版本化证据。
6. 对共用代码做 Windows 回归，避免破坏可用版本。

范围外：本轮不开发 macOS、不以运行外部 Zellij 作为主要验收目标、不承诺所有 Linux 发行版或 GPU 均兼容、不静默安装/覆盖用户系统 Neovim 配置。任意视频播放不作为当前原生 Linux 版本已实现功能。

本次归档交付：用户已进一步授权将四份总结和现有 Linux 草稿提交到 GitHub，
建立 WIP 快照和可恢复备份；不继续实现功能、不发布已验证 Linux 版本。
用户随后授权把 Iced 设为 `main`、Tauri 转为弃用分支；Linux PR 目标同步为 `main`，
不将未验证 Linux 代码并入主线。调整记录见 EVIDENCE E12。

## 4. 验收标准

下表是后续开发必须达到的门槛；是否达到以 STATUS/EVIDENCE 为准。

| 编号 | 标准 | 必需证据 |
| --- | --- | --- |
| A0 | 保留 Windows 两条基线，不移动原标签、不覆盖旧程序 | 提交/标签值、原 ZIP/EXE SHA-256 |
| A1 | 在真实 Linux 目标完成构建、测试与 Clippy | WSL 发行版、内核、架构、Rust 版本；`cargo test --locked`、`cargo clippy --locked --all-targets -- -D warnings`、release 构建日志及退出码 |
| A2 | Linux 图形窗口可启动并运行交互式 Shell | WSLg/X11/Wayland 与渲染后端信息；实际窗口截图；键盘、粘贴、中文/IME 分别标明自动或人工验证 |
| A3 | `nvim` / `yazi` 直接使用包内工具，缺失包资源明确失败 | 解析到的可执行路径、隔离配置测试、缺资源负例、无宿主配置污染证据 |
| A4 | 公式布局延续 Windows 行为 | 行内/编号/密集公式、分式积分、基线、源码展开收起、菜单/侧栏/禅模式/分屏截图与断言；输入文件前后哈希一致 |
| A5 | 图片、GIF、PDF 可正常预览与操作 | Yazi 选图；Neovim 图片与 GIF；多页 PDF 翻页、缩放；Space 不抢占 leader；无效页/文件诊断 |
| A6 | Kitty/SIXEL 与窗口生命周期正确 | 真实 PTY 协议测试、截图；滚动/缩放/分屏/浮窗定位，动画播放，退出清理；记录未覆盖协议项 |
| A7 | 浮动/平铺/标签切换保留进程；正常退出响应及时 | PID 不变、Alt N 当前层新建、浮窗轮换；分屏/浮窗/最后窗格正常 `exit` 各小于现有 750 ms 测试门槛；非零退出保留诊断；后台子进程和缓存清理 |
| A8 | Linux 包可在独立目录使用、可复现追溯 | 新目录运行验收；锁定运行时版本与依赖；许可证清单；包/源码/二进制哈希；测试绑定同一构建 |
| A9 | 共用改动不破坏 Windows，版本记录真实 | 新 Windows 回归证据；明确提交/未提交、推送/未推送；只有实际发布并核验后才标记远端备份完成 |

任何“代码已添加”“Windows 检查通过”“WSL 可连接”均不能单独替代 Linux 运行验收。
