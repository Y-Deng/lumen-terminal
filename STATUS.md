# STATUS — 当前状态与边界

核对日期：2026-10-20（Asia/Shanghai）。
证据编号对应 [EVIDENCE.md](EVIDENCE.md)。范围与验收标准见 [TASK.md](TASK.md)。

## 1. 结论

Windows Iced 0.7.6 有已保存的本机验收证据和完整运行包，用户已反馈达到可用状态。
Linux 处于“已添加适配代码，但未在 Linux 编译或运行验证”的阶段，不能交付为可用 Linux 版本。
本次按用户要求归档现有 Linux 草稿和项目总结，没有继续修复 Linux 遗留问题。

## 2. 版本控制现状

- 当前分支：`iced-linux`；开发基线：`c184f22461a493236f8b27b1042d9df60e5bf192`。
- `iced-native` 与 `iced-v0.7.6` 解引用后仍指向该 Windows 提交。
- `main` 已按用户授权快进为 Windows Iced 主线，文档提交 `877eb08`；
  `deprecated-tauri` 以 `92188fb7cfb1375719366f198404fbf2f6e0dfdf` 为基线，
  加入弃用说明提交 `9a3a172`。原始 `v0.10.0` 标签仍指向旧 Tauri 提交。（E12）
- 原 13 个源文件修改、3 个新增源文件、四份总结及证据快照已纳入代码提交
  `e85e46034bc0554e1dac8cfcc61f0246db002de2`，推送至 `origin/iced-linux` 并查询确认一致。
- E11 归档时核验 Windows 引用不变；这是主线调整前的历史记录。
  原 WIP 标识 `iced-linux-wip-20261020-r1` 不移动，随后仅同步主线文档与备份检查。
  当前 HEAD 应以 Git 实时查询为准，不再等同于原 WIP 标签。
- Linux 草稿 PR #1 的新目标为 `main`，不执行合并，Linux 验证状态不变。（E12）
- Cargo 包版本仍为 `0.7.6`，这是尚未调整的开发版本字段，不表示 Linux 0.7.6 已发布。（E01、E06）

## 3. 已完成且有证据

| 项目 | 事实与边界 | 证据 |
| --- | --- | --- |
| Windows 原生发行 | 0.7.6 包及 EXE 存在；本次重算哈希与发行记录一致 | E02 |
| Windows 验收基线 | 已保存记录：114 项 PTY/内部交互/wgpu 截图检查；87 项 Rust 测试；Clippy 和 Lua/LazyVim 检查成功 | E03；本次读取记录，未重跑整套 GUI |
| 公式/浮窗修复基线 | 普通、禅模式、双分屏重排报告存在；菜单报告清空/强制重绘均为 0；浮窗轮换和进程保留在验收项目中 | E03 |
| Windows 退出速度 | 旧版测试记录分屏 43.9848 ms、浮窗 43.5788 ms、最后窗格 27.0999 ms | E03；不是 Linux 测量 |
| 本地历史备份 | 源码 ZIP、Git bundle 存在且重算哈希一致；bundle 校验通过并包含完整历史 | E04；只覆盖已归档版本 |
| Linux 分支建立 | 从 Windows 0.7.6 提交创建 `iced-linux`，原标签未移动 | E01 |
| 当前代码有限检查 | `cargo fmt --check`、`git diff --check` 成功；中断前启动的 Windows `cargo check --all-targets` 已取回成功结果 | E07；不是 Linux 编译/单元测试/GUI 验收 |

## 4. 进行中：代码存在，功能尚未验收

| 适配 | 实际文件 | 尚欠证据 |
| --- | --- | --- |
| X11/Wayland 与 Unix 依赖 | `native/Cargo.toml`、`native/Cargo.lock` | Linux 目标依赖解析、链接、实际渲染 |
| 平台路径与隔离状态 | 新增 `native/src/platform.rs`，调整 `main.rs` | Linux XDG/HOME 实机行为和异常路径 |
| Linux Shell | `backend.rs` 的 Unix 分支、`app.rs` 默认 Shell 入口 | PTY 交互、窗口尺寸、控制信号、正常/异常退出 |
| Neovim 启动器 | `bin/lumen-nvim.rs`、Lua helper 后缀、剪贴板配置 | Linux 包内工具、宿主隔离、中文/剪贴板 |
| Yazi 启动器草稿 | 新增 `bin/lumen-yazi.rs` | 包布局与配置修正后才可验收 |
| PDF 与资源限制 | 新增 `pdf_unix.rs`、`media.rs`、`bin/lumen-media.rs`、`tests/media.rs` | Poppler、PDF 页面/尺寸、失败/超时与子进程清理 |

完整文件清单及当前源码指纹见 E06。Windows `cfg` 检查不会检查大部分 Unix 分支，不能据此给上表打“完成”。

## 5. 阻塞项

1. **WSL 入口不可用**：本次 `wsl.exe --list --quiet` 仍返回 `Wsl/E_ACCESSDENIED`；`wsl-codex`（127.0.0.1:22022）SSH 超时，退出 255。无法据此判断 WSL 未安装；也未确认发行版、WSLg、GPU 或 Linux 工具链状态。（E08）
2. **离线依赖缓存不全**：本次 Windows `cargo check --locked --offline --all-targets` 退出 101，缺少 `clipboard_x11` 索引/包记录；此前离线尝试也遇到 `clipboard_wayland`。先前联网检查成功与现在离线失败并不矛盾。（E07）
3. 已向用户请求在自己的 PowerShell 启动 `wsl -d ubuntu-hep` 并在 WSL 内启动 SSH；截至本快照尚未取得启动成功的确认。`ubuntu-hep` 仅为历史记录中的候选名称，须重新核实。

## 6. 已识别但未修复的缺口

- **Yazi 配置未闭合**：新启动器直接复制 `integrations/yazi/yazi.toml`，模板的 `@CACHE_DIR@` 未替换；该模板编辑器规则仅 `for = "windows"`；`init.lua` 还依赖 `mime-ext.local`，Linux 打包尚未提供它。（静态代码确认，未执行 Yazi）
- **验收脚本仍是 Windows 版本**：`smoke.rs` 依赖 PowerShell 命令、`PS ` 提示符，非 Windows 的 `process_running` 返回 false；`verify.mjs`、`smoke.mjs`、`seal.mjs` 仍使用 `.exe`；真实退出测试限定 Windows。
- **没有 Linux 包装流程或工具包**：`package.mjs` 明确只允许 Windows x64；没有本任务生成的 Linux 运行包、Linux 测试截图或 release 构建证据。
- **进程树清理未适配**：Windows 有 Job Object；Linux 仍依赖 portable-pty 的 killer，没有新增完整会话/后台子进程清理实现或测试。不能宣称与 Windows 同等可靠。
- **PDF 防护须进一步核实**：Poppler 固定路径 `/usr/bin/pdfinfo`、`/usr/bin/pdftoppm` 未检测；helper 的 watchdog/资源限制不能证明外部 Poppler 子进程在超时或取消后已清理；当前 PDF `source_width/height` 使用栅格尺寸，应核对与 Windows 的语义。
- **Linux 字体与图形质量未验收**：`widget.rs` 指定 `Cascadia Mono`，Linux 字体可用性、中文回退、固定单元格/基线及 DPI 需要实测。
- **配置持久化要考虑升级**：Neovim profile 只复制缺失文件；修改默认配置不会自动覆盖旧隔离 profile。Linux 首包可使用新状态目录，但不应静默覆盖用户修改。
- Windows 0.7.6 的原始报告明确 `osKeyboardAndImeTested=false`；Linux 更没有这类证据。完整 Kitty/SIXEL 兼容、macOS 支持均不可标为完成。

## 7. 验收状态

A0 已核对保留；A1–A9 的 Linux/新版本部分尚未完成。Windows 历史结果只作回归基线。
本次已提交并推送源码与文档，不是 Linux 正式发布；没有新的 Linux 可执行发行物。
源码归档、WIP 标签与独立备份的核验入口见 E11。Linux 验证状态没有因提交而改变。
初次备份的 ZIP 校验脚本未兼容 PowerShell 5.1 的数组/UTF-8 读取及 `.ps1` 导出换行；
已修正校验并对原 ZIP 的 280 个源码条目复核通过。初始标签不移动，
使用 `-r1` 标记仅修复归档流程的快照，首次不完整备份目录保留并标注。

## 8. 跨项目总结要求

四文件、证据驱动的总结规范已写入本机 `C:\Users\DengYongjie\.codex\AGENTS.md`；
当前会话已收到该文件的指令注入，并已回读核对。另按用户明确要求保存了通用偏好的记忆更新说明。
该文件作为本机默认 Codex 配置的跨项目约定，不表示远程主机/其他 CODEX_HOME 已同步。（E10）
