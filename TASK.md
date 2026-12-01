# TASK — 源码备份与 macOS 开发交接

2026-12-01，Asia/Shanghai。分支 `feature/macos-dev`；代码起点 `d7fc35ca87bcfe12d4445338216461c242a6febd`，Windows 功能版本 `0.9.0-dev.15`。

## 目标与范围

将最新 Lumen 源码、提交历史、版本标签上传至私有仓库 Y-Deng/lumen-terminal，建立另一台 Mac 可克隆的明确开发起点。补齐文档、全引用 Git bundle 和源码 ZIP，并核验本地恢复及远端内容。

## 约束与非目标

- 保留 Windows iced-v0.8.1、dev.15 和全部旧发行物；不覆盖标签、不强推、不修改用户配置。
- 本次只上传源码，运行包保留本地；不上传账号、模型配置、个人论文或临时工作目录。
- 不修改应用实现，不执行上一轮提出的架构重构，不将 Windows 测试结果当作 Mac/Linux 验证。
- main 保持原状。最新开发起点使用 feature/macos-dev，固定检查点标签计划为 macos-dev-base-2026-12-01；平台后续改动仍复用同一工作区，不复制三份核心。

## 验收标准

1. 本地当前源码已提交，工作区干净；未提交/未跟踪文件在 STATUS 中明确。
2. 当前开发分支、原 Windows 修复分支及缺失的 dev.12–15 标签上传；远端重新克隆后提交、源码树和标签与本地相同。
3. 本地全引用 bundle 独立恢复后 git fsck --full --strict 通过，备份 ZIP/bundle 有 SHA256。
4. Windows 0.8.1 与 dev.15 EXE、dev.15 ZIP 的已记录哈希核对通过；稳定标签不移动。
5. README、四份交接文件和 macOS 入口说明区分历史测试、本次核验、尚未实现和未验证项，提供可直接使用的 Mac 开发提示词。

上传状态以 STATUS/EVIDENCE 为准。之前 Alt+N 任务的测试记录保留在 EVIDENCE 的 K 系列及 Git 历史。
