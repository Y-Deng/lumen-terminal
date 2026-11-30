# HANDOFF — Lcode 清晰度与公式兼容性

## 当前任务与遗留项

本轮 `0.9.0-dev.6`，已交付包 r5（与 GUI 实测 r4 载荷逐项相同）。准确完成状态以 STATUS/EVIDENCE Q 系列和实际 JSON 为准。
当前已通过 118 项 Rust、134 项既有 GUI、36 组 worker 语料、70 次组件测试、18 项 Lcode 窗口检查；封包/ZIP 与源码恢复核验已通过（Q6）。
最终文档提交、标签和备份索引见 ../../work/lcode-quality-final-identity.json。旧 dev.5 的 L 系列在标签中保留，不替代本轮验证。

后续优先级：

1. 开工先核对最终 identity、Git 工作区与运行包版本；本轮 GUI/verify、ZIP 9464 文件及代码 bundle 恢复已通过，无需从中间候选重新开发。
2. 真实模型账户、物理快捷键/中文 IME、不同 DPI/多屏需要独立验收；本轮只用隔离假模型。
3. 扩展 `array` 列格式、更多颜色模型与宏语法时添加语料和截图，不把“成功生成 PNG”当作数学语义等价证明。
4. 继续解决上游正常 UI 结束后的 finalizer 等待；保留 owned Job 的作用范围，不能超时杀掉仍打开的 TUI。
5. 嵌套 Markdown、行内/附件图片、GIF、文字选择和干净机器依赖安装仍有缺口。
6. Linux/macOS 要单独构建、封包和桌面测试，不能拿 Windows 结果替代。

## 关键实现与回归陷阱

- `crates/lumen-media/src/latex.typ` / `math.rs`：共享 MiTeX→Typst 兼容层；Neovim 也经过这里。
  输入不能导入资源或执行宏；只允许转换器生成的几个文字节点。`mathscr` 暂映射为 `mathcal`。
- `rich.rs`：按逻辑 9×20 格子排版，最高 3 倍像素密度重新栅格化并补齐整行背景；像素预算仍有限。
- `integrations/opencode/lumen-markdown.ts`：监听字体设置，缓存键含字体，已有块更新；每进程一个文件监听，销毁后取消。
  字号/布局用逻辑 9×20，不能再用高清像素尺寸直接当逻辑字号。
- `core.rs`：Lcode 应用作用域向上游报告 27×60 的 backing 像素格；退出恢复普通终端 9×20。
  只提高 PNG 分辨率不够，OpenTUI 会按协商尺寸缩小；要检查真正传输到 Core 的像素。
- `graphics.rs` / `widget.rs`：保留 Kitty `x/y/w/h` 源矩形，按裁剪区域计算缩放，移动共享纹理并裁剪。
  不能把完整纹理压进剩余行数；不得在每次滚动为每个 placement 复制像素。动画刷新保留 source crop。

## 下一位 Agent 可直接使用的启动提示词

> 在 C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal 继续工作。
> 先读 TASK.md、STATUS.md、EVIDENCE.md、HANDOFF.md 并检查 git status、分支、标签。
> 分支 feature/pane-opencode-tui，本轮 0.9.0-dev.6，起点 iced-v0.9.0-dev.5 / 4f73cbdbe36e79409daee1f14dd9afcbc9ba48d9。
> 用户要 Lumen 初始仍是终端；输入 lcode 在当前平铺/浮动 PTY 运行保留界面与键位的 OpenCode，
> 公式/表格/图片在回复原处显示，退出返回同一个 Shell。不要恢复额外回复侧栏或顶层聊天模式。
> 本轮修复高清字体、已有回复字体更新、36 组公式兼容和裁剪后表格缩小。本轮交付已完成，继续开发前核对 Q6 与 final-identity.json，不把新的改动视为已经通过这些测试。
> 当前运行目录 ../Lumen-Iced-0.9.0-dev.6-windows-x64-r5；保留旧 0.8.1 和 dev.5 r2，绝不覆盖用户论文、配置或运行包。
> PowerShell 设置 RUSTUP_TOOLCHAIN=stable、CARGO_NET_OFFLINE=true、CARGO_TARGET_DIR=(Resolve-Path native/target).Path，
> TEMP/TMP=(Resolve-Path ../../work/workspace-test-temp).Path，CARGO_INCREMENTAL=0。
> OpenCode 源固定 2.4.3 commit 4e517ca4987fd57daffef1b47dd16c31c165b114；源目录 ../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114。
> Bun 1.4.4 在 ../../work/bun144/bun-windows-x64，必须放 PATH 第一位；先读 integrations/opencode/BUILD.md。
> 所有上游测试用隔离 XDG/loopback fixture，禁止碰个人 OpenCode 配置或真实会话。
> 验证入口 platforms/windows/smoke.mjs、lcode-smoke.mjs、verify.mjs、tools/test-opencode.mjs、tools/test-rich-quality.mjs。
> 本轮 GUI 证据 ../../work/lcode-quality-gui-r4、既有回归 ../../work/lcode-quality-regression-r4，
> 组件 ../../work/lcode-quality-adapter-final、worker 语料 ../../work/lcode-quality-corpus-final。
> 跑 verify 时设置 LUMEN_LCODE_EVIDENCE、LUMEN_LCODE_ADAPTER_EVIDENCE、LUMEN_RICH_EVIDENCE 为上述绝对目录。
> 只有最终 hash 绑定的检查通过后，使用 platforms/windows/seal.mjs，并用 ../../work/verify-editor-archive.ps1 核验 ZIP。
> 源码 Git bundle 不含运行包；本轮没有新增 GitHub 推送要求。最终本地提交、标签、哈希与恢复报告见 Q6。
> 新改动需要保持四份总结一致，准确标记未实现、未验证和失败，不能把 Windows 结果扩展到 Linux/macOS。

## 仓库外文件

../../work 保留上游源、依赖、Bun、日志、隔离测试输入和源码恢复仓库，均不属于 Git 源文件。
../Lumen-Iced-0.9.0-dev.6-windows-x64（无后缀）、r2、r3、r4 是本轮中间候选，不是最终交付。
本轮实现与文档修改均纳入本地提交，最终 Git 干净状态记录于 final-identity.json。
若接手时出现新增改动，先审阅来源，不执行 reset/clean。源码 bundle 不含上述可执行包，ZIP 是独立运行资产备份。
