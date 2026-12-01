# STATUS — 源码备份与 macOS 开发交接

2026-12-01，Asia/Shanghai；feature/macos-dev，基于 Windows 0.9.0-dev.15。M 系列为本次交接核验，K/I 等为历史实现验证。

## 已完成并验证

- GitHub 私有仓库可访问，SSH 读取及 fetch 成功；远端 main 仍为 6f9a1e6。最新 Windows 分支比远端 fix/display-clarity 多 9 个提交（M1）。
- 起点源码 d7fc35c 已生成全引用 bundle 和源码 ZIP；独立恢复、严格 fsck 和哈希核对通过（M2）。
- Windows 0.8.1/dev.15 EXE 和 dev.15 ZIP 哈希保持一致；没有重新打包或覆盖旧版（M2）。
- 本次架构检查和 OpenCode 补丁失败路径测试 2/2 通过；未重跑完整 Windows GUI、编译及跨平台测试（M3）。
- 已整理 Mac 开发入口、运行时目录约定和下一位 Agent 启动提示词。

## 上传与交接结果

检查点 24b2024d8d78d863e072dca97b723b2b817737c9、feature/macos-dev、fix/lcode-alt-n 及 dev.12–15/固定起点标签已上传；从 GitHub 独立克隆后提交、源码树、标签和严格 fsck 均通过（M4）。检查点本地 bundle/ZIP 已独立恢复核验。无剩余开发任务；随后补记证据的纯文档提交及补充备份以最终身份记录为准。

## 历史结果与平台状态

- Windows dev.15：历史完整验证为 131 项 Rust、138 项 GUI、Lcode 自有/共享服务各 34 项、行内排版 20 项；详见 K2–K4。本次只核对记录和产物身份，未重跑这些测试。
- Linux/macOS：2026-11-02 的早期共享工作区有 CI 记录；不能证明当前 dev.15 可构建或运行。当前版本两端均待重新验证。
- macOS 已有系统路径、默认 shell、基础 PTY 接口和 .app 资源路径识别；PDF 后端明确未实现，后台进程树清理、原生运行时组装、签名公证和桌面验收未完成。
- 上一轮建议的输入路由、会话/媒体职责拆分仅为架构审查建议，未实施。

## 阻塞、未验证与文件状态

当前没有需要用户处理的上传阻塞。新机器上的依赖下载、macOS 编译、Metal/Retina、中文 IME/剪贴板、Neovim/Yazi/Lcode 端到端行为未验证；完整 Mac 包不能仅靠 cargo build 自动生成。检查点提交后工作区干净，无未跟踪源码。本段证据补记为纯文档修改，最终提交状态见 M4；本机 work/ 和旧运行资产位于仓库外，不属于未提交源码。

## 版本与资产

- Mac 开发分支：feature/macos-dev；固定起点：macos-dev-base-2026-12-01 → 24b2024d8d78d863e072dca97b723b2b817737c9（已核验）。
- Windows 功能标签：iced-v0.9.0-dev.15 → 4648c8ed09e884c6d2b83687802543c51f23669a。
- 稳定标签：iced-v0.8.1 → a0b15efe5b1ae86e584fa762beb252d87bb86067。
- 运行包保留在本机 ../Lumen-Iced-0.9.0-dev.15-windows-x64-r2 及同名 ZIP；本次 GitHub 上传不包含二进制附件。
