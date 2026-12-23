# HANDOFF — 后续 macOS/Linux 开发

从 `origin/main` 开始新的平台工作，先阅读 README、ARCHITECTURE、TASK、STATUS、
EVIDENCE。这是 Windows 0.8.1 之后的共享架构开发版本，不要从旧 Linux 分支复制整个核心。

## macOS 开发交接（2026-11-04）

本地分支 `feature/macos-runtime` 基于 `6f9a1e6`。开发包为 `dist/Lumen.app`。
[macOS 指南](platforms/macos/README.md) 提供构建与复验命令。首版验收见 E10。当前包包含 Finder 启动时的 UTF-8 修复，中文输入验收见 E11。E12 记录当前包内 zsh 的工具路径修复及 PDF 和 Markdown 独立冷启动验证。当前版本修复 Quartz 把正文缩在页面中央的问题；复现、参考图和窗口截图见 E13。
下一步在 Intel Mac 和旧系统上构建运行，并人工验证中文输入法、快捷键和不同缩放屏幕。面向其他用户分发时还需 Developer ID 签名及公证。

## 历史共享架构交接（2026-11-02）

### 当时的下一步顺序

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
