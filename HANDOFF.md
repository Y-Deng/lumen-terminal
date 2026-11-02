# HANDOFF — 后续 macOS/Linux 开发

从 `refactor/shared-platform-workspace` 继续，先阅读 README、ARCHITECTURE、TASK、STATUS、
EVIDENCE。这是 Windows 0.8.1 之后的共享架构开发版本，不要从旧 Linux 分支复制整个核心。

## 下一步顺序

1. 查看本分支最终验证记录与 Git 状态；运行结构检查和共享单测。
2. 在实际 Linux 环境构建新 workspace，迁移最新 GUI 自测的 shell 交互，验收
   Neovim 高行号/行内增高、图片/PDF/Yazi、进程清理，保留旧 Linux 包。
3. 在 Mac 主机完成 workspace 编译，再补 PDF 与后台进程所有权，准备各架构工具包。
4. 最后处理 `.app` 布局、系统快捷键/IME/Retina、签名/公证和发行验证。
5. 三端应合入同一核心主线。用短期 feature 分支；不再维护三份互相漂移的终端核心。

## 启动与恢复

```sh
cargo build --workspace --locked
cargo test --workspace --locked
node tools/check-architecture.mjs
cargo run -p lumen-iced -- --runtime-dir /absolute/matching-runtime
```

Windows runtime/GUI 命令见 `platforms/windows/README.md`。本机 stable 的实际版本是
1.91.1，可设 RUSTUP_TOOLCHAIN=stable；不要把本机 native/target 缓存路径写进项目配置。
完整源码可从 Git 检查点或源码 bundle 恢复；运行时资源需从独立旧包/运行时锁文件准备。

## 可直接交给下一位 Agent 的提示词

> 在 lumen-terminal 仓库的 refactor/shared-platform-workspace 分支继续跨平台开发。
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
