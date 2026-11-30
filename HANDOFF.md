# HANDOFF — 标题公式、字体选择与 OpenCode 富文本预览

## 当前交接（2026-11-30）

下一位 Agent 可直接使用：

> 在 `C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal` 继续
> Windows Iced，分支 `feature/rich-preview-fonts`，版本 `0.9.0-dev.3`，基线 `ffa2d04`。
> 先检查 Git 和 TASK/STATUS/EVIDENCE 当前段落。用户选择保留 OpenCode TUI，增加
> 同步富文本回复栏，不能替换其输入/审批流程。标题公式及中文字体选择也在本轮范围。
> 新入口：platform/fonts.rs、platform/opencode.rs、media/document.rs、desktop/display.rs、
> desktop/preview.rs（均位于 crates 或 apps 各自 src 下）；Neovim 字体通知走私有媒体目录。
> OpenCode 通过 CLI 的只读 v2 API 获取所选会话最新 text。回复内容不做屏幕猜测、不执行。
> `../../work/rich-preview-*` 保存本轮日志；r1 包无效，r2 截图等待不充分，不得作为最终交付。
> 最终包是 `../Lumen-Iced-0.9.0-dev.3-windows-x64-r5/`，已通过 136 项窗口和 104 项 Rust
> 检查、Clippy、Lua/LazyVim、真实只读 API；最终证据目录 `../../work/rich-preview-gui-6`。
> 使用 EVIDENCE R1 环境构建；运行包必须新目录，smoke/verify 必须新证据目录。
> live_v2_read_only_preview 是显式忽略测试，仅在独立 OpenCode 服务准备好样例后运行，
> 不允许用真实会话做写入测试。测试服务需本机网络权限；临时认证信息不得抄入文档。
> 保留 0.8.1 稳定标签/包与 0.9.0-dev.2。不要修改用户论文或外部配置。
> 物理键鼠、IME、真实模型流式、OpenCode v1/远程、Linux/macOS 尚需独立验证。
> 图形自测窗口需要保持展开；可以被其他窗口遮挡，最小化会产生零尺寸截图。
> 依据实际产物更新四文档，区分本地提交、推送和发行物备份，不自动合并 main。

本轮功能、回归、封包已结束。代码提交 `1f20edf`，本地源码备份已从 bundle 恢复并严格 fsck；
最终文档提交的全量备份记录见 `../../work/rich-preview-backup-final-verification.json`。
交付收尾会提交本次文档；继续前用 `git status --short` 核对是否出现新的用户改动。
运行包、截图、日志、恢复目录和缓存位于仓库外或忽略目录，不在源码 ZIP 中，也未上传 GitHub。

下一步优先：用户物理键鼠/IME 验收；真实模型流式长回复、表格横滚与会话切换；
再按反馈扩展 Markdown。完整 Markdown 及跨平台不属于本轮已完成范围。
批量启动丢首字符已用后台 ConPTY 握手修复，复现、上游机制及压力回归见 EVIDENCE R3；
不要恢复为依赖 UI Tick 的初始握手，也不要把后续应用的光标查询固定回复为 1;1。

以下为历史交接，不代表当前工作分支。

# 历史：Windows 显示与操作修复

## 当前交接（2026-11-16）

先阅读 TASK/STATUS/EVIDENCE 的当前段落。最新分支为 `fix/windows-editor-interaction`，
不要把下方历史 macOS/Linux 计划当作当前任务。旧 0.8.1 包/标签保持原样。
代码已提交 `051dde4`，本轮未推送远端；先用 `git status --short` 核对已有文件。新增文件是
`integrations/nvim/display.lua`、`markdown.lua` 和 `tests/neovim/nvim_display.lua`。

直接启动提示词：

> 在 `C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal` 继续 Windows
> Iced 0.9.0-dev.2 工作。先核查 Git 和 TASK/STATUS/EVIDENCE/HANDOFF 当前段落。
> 这轮修复 PNG/GIF/PDF 预览关闭与 leader、行号、Markdown 表格/标题、字号缩放、鼠标和设置栏。
> 最终包是 `../Lumen-Iced-0.9.0-dev.2-windows-x64-r4/`，证据目录是
> `../../work/editor-interaction-gui-4/`。参考 EVIDENCE W1 设置 stable、CARGO_TARGET_DIR、TEMP/TMP。
> 核对最终 smoke/verify/seal 的退出码与哈希，不能混用 r2/r3 与 r4 的验收。
> 使用新证据目录复跑，不覆盖 0.8.1、既有包、用户论文或宿主配置。物理键鼠/IME 尚需人工验收，
> 本轮 Linux/macOS 未验证。更新四文档时写实际结果，并明确本地提交、推送与产物备份范围。

当前最终包已通过 133 项窗口检查、100 项 Rust 测试、Clippy 和完整 Lua/LazyVim。
ZIP 内 8682 个清单文件已逐个核验；代码 bundle 已恢复并通过严格 fsck，路径和哈希见 EVIDENCE W4。
五份根文档随独立文档提交保存；代码 bundle 的恢复范围截止 `051dde4`，勿把它当作文档备份。
本轮没有未提交的源码；本地包、日志、截图和缓存位于仓库外或忽略目录，未上传远端。
下一步优先级：用户物理鼠标/键盘/IME 验收；按需扩展 Markdown 嵌套语法；再推进 Linux/macOS。
再次开发前保留本次运行包。命令使用 EVIDENCE W1 环境，smoke 必须选择新证据目录。

以下为历史跨平台交接。

# 历史：后续 macOS/Linux 开发

从 `origin/main` 开始新的平台工作，先阅读 README、ARCHITECTURE、TASK、STATUS、
EVIDENCE。这是 Windows 0.8.1 之后的共享架构开发版本，不要从旧 Linux 分支复制整个核心。

## 下一步顺序

1. 查看本分支最终验证记录与 Git 状态；运行结构检查和共享单测。
2. 在实际 Linux 环境构建新 workspace，迁移最新 GUI 自测的 shell 交互，验收
   Neovim 高行号/行内增高、图片/PDF/Yazi、进程清理，保留旧 Linux 包。
   `cargo test -p lumen-platform --locked` 有真实 Linux PTY 测试；
   `cargo test -p lumen-media --test media --locked` 包含 Poppler 分页和旋转测试。
3. 在 Mac 主机完成 workspace 编译，再补 PDF 与后台进程所有权，准备各架构工具包。
4. 最后处理 `.app` 布局、系统快捷键/IME/Retina、签名/公证和发行验证。
5. 三端应合入同一核心主线。用短期 feature 分支；不再维护三份互相漂移的终端核心。

## 启动与恢复

初始架构提交为 `afb8032c49aff750c247509ded43227f8ad86141`；
含新克隆运行时修复的代码在 GitHub 提交 `e3504c451528834ce8f69e450057b9791f14d88d`。
在干净克隆中用 `git fetch origin`，再执行
`git switch -c feature/linux-runtime origin/main`
（Mac 任务可改为 `feature/macos-runtime`）。不要从旧 Linux 0.7.7 或 Windows 稳定标签
重新做一次相同的拆分。之后的证据文档提交不改变这个代码检查点。

```sh
cargo build --workspace --locked
cargo test --workspace --locked
node tools/check-architecture.mjs
cargo run -p lumen-iced -- --runtime-dir /absolute/matching-runtime
```

Windows runtime/GUI 命令见 `platforms/windows/README.md`。本机 stable 的实际版本是
1.91.1，可设 RUSTUP_TOOLCHAIN=stable；不要把本机 native/target 缓存路径写进项目配置。
完整源码可从 Git 检查点或源码 bundle 恢复；运行时资源需从独立旧包/运行时锁文件准备。
初始备份见 EVIDENCE E6；含 ConPTY 修复和最终文档的最新备份按 E8 的记录定位。
需要原有全部引用时，用
`git clone --mirror /absolute/path/to/lumen-terminal.bundle recovered.git`；
只需开发代码时，用 `git clone -b refactor/shared-platform-workspace /absolute/path/to/lumen-terminal.bundle recovered`。
交付物分布：源码、测试和四文档进 Git；运行包、GUI 图像、完整日志和备份保存在仓库外的
work/backups 目录。没有待交接的未提交或未跟踪源码，忽略的本机编译缓存不属于恢复素材。

## 可直接交给下一位 Agent 的提示词

> 在 lumen-terminal 仓库从 origin/main 新建短期功能分支，继续跨平台开发。
> 先检查实际 Git 状态并阅读 TASK.md、STATUS.md、EVIDENCE.md、HANDOFF.md 和
> docs/ARCHITECTURE.md。根 Cargo workspace 中，apps/lumen-desktop 是三端共用 UI，
> crates/lumen-core 是不依赖 GUI 的终端/图像协议/布局模型，lumen-media 管理公式和媒体，
> lumen-platform 管理系统 API、PTY 和工具启动器。三端共享 integrations/nvim 和 yazi。
> Windows 稳定版 iced-v0.8.1 与旧发行物必须保留，不能改用户论文或宿主编辑器配置。
> Linux OS 代码来自 commit 94e28369c5f63d67c2d2d75aa54665433ac21538，历史 WSL 测试
> 不等于新 workspace 通过。macOS PDF、后台进程清理与发行包尚缺。先在目标系统完成
> 实际编译/单测，修复平台边界问题，再迁移 GUI 验收；不要跑 Windows PowerShell 测试
> 冒充 Linux/macOS 通过。当前本机 WSL 返回 E_ACCESSDENIED，需要可用 Linux 环境。
> 每项通过注明实际对象和范围，保留失败日志。新测试和包用新目录；结束时按四文档标准
> 更新状态，区分代码完成、编译通过、GUI通过、源码推送和程序资产备份。
