# Lumen · Rune 单前端状态 · 2026-12-28

**三端共同开发基线为 `main`**。Rune 是唯一维护的前端，Iced 开发版已弃用。`refactor/rune-only-20261228` 从 `443b352` 分出，代码提交 `f56aa4a`，沿用 `0.1.0-alpha.12.integration.1`。下列结果记录合并前的本地验证。远程检查以对应 PR 和 Actions 为准，运行包保留在本地。

## 已验证

- Windows x64 无 Iced 目录构建、检查和测试通过，Rune 与共享库合计 152 项通过、5 项忽略。手动 Iced 另有 40 项通过、6 项忽略，目标字形测试单独复核 1 项。见 [RO1–RO2](EVIDENCE.md)。
- 从 Rune alpha.12 资源装配，五组 Neovim 脚本、154 项 LazyVim 检查以及真实 Windows 窗口的 Neovim 和本地 Lcode 测试通过。见 RO3。
- 两份 CI 配置已在本地解析，检出规则实测排除了历史前端。未运行远程 Actions。见 RO2。

## 遗留与未验证

- 当前无运行中的任务。Linux 只做了模拟装配，Bash 启动受阻。macOS 只检查了脚本语法与模拟构建命令。原生构建、签名、运行及桌面验收均待补。历史 Ubuntu Iced 字形问题仍未解决，仅供手动对照。见 RO4。
- 本轮未迁移拖动布局、鼠标选区复制、完整 TUI 点击或 Lcode 双向跳转等历史差异。未重测实体输入法、在线模型、全套 Iced GUI，也未重新编译 OpenCode。Windows 完整装配仍需要原版 Rune alpha.12 运行资源。

---

# 历史状态 · 整合候选 443b352，以下结论仅适用于上轮

**仅本地候选，可进入代码审查，远程主线尚未更新。** 分支 `feature/rune-integration-20261228` 的双亲合并提交为 `d6d2537f886affee93c71b178e77358d7277a2a1`。开发标识 `0.1.0-alpha.12.integration.1`，无新发行标签。交接提交只改根目录四份文档。最终 HEAD 以 `git rev-parse HEAD` 和本机交付记录为准。

## 已完成

| 对象 | 本轮结果 | 证据 |
| --- | --- | --- |
| 历史 | 核对 M/R 与共同祖先，处理 3 个冲突和 7 个自动合并文件。主线第一父链保留，无 Iced 绘制改动 | RI1、RI2 |
| 预览 | 根据两个辅助程序的可执行性启用矢量功能，整段排版独立选择。纯栅格、缺少预览程序、媒体工具单独存在及缺少媒体工具的路径均有测试 | RI2、RI4 |
| Windows 构建 | npm 四项、Rune 和完整根工作区检查通过。Rune 32 通过 / 1 忽略，根工作区 160 通过 / 10 忽略。Yazi 被忽略的目录切换测试另行通过。第三方 Rune 构建仍有警告 | RI3、RI4 |
| Windows 桌面 | 独立装配并启动，图标、定向中文输入、真实 LazyVim 局部预览与 Zen、PDF 翻页和退出、离线 Lcode 验收通过 | RI4 |
| 平台装配 | 修复 Windows 根路径并重建启动器。Unix 复制色表，macOS 写入完整构建号并扩展验证入口。后两项只做了代码检查和 Python 语法解析 | RI2、RI5 |

## 待办、阻塞与已知限制

- **Ubuntu 24.04 待复现**。历史 CI 在 scale 1 失败。Windows 原始 M 和候选均实际运行并通过目标测试。没有证据认定 Linux 已修复。WSL 访问被拒、现有 SSH 超时、Docker 引擎不可用。Linux Rune 编译、Iced 回归、Unix 非可执行权限用例与桌面均未实测。
- **macOS 未验证**。无可用测试入口。当前源码尚未做原生装配、签名、Metal、中文、公式、PDF、Yazi 或退出检查。下方旧包数据不适用于当前候选。
- **Windows 验证边界**。输入消息进入 PTY 已验证，真实中文输入法候选选择未验证。Lcode 使用本地样例服务。复用了哈希核验的原版 alpha.12 工具资源，未重编第三方 OpenCode，未重做 dev.22 独立装配路径，未生成新 ZIP 或安装程序。Iced 覆盖工作区与媒体回退，未跑完整 Iced 桌面验收。
- **等待下一步**。没有正在进行的合并或远程工作。下一步按 [HANDOFF](HANDOFF.md) 补齐两端测试，并在获得明确授权后考虑 PR。未触发 GitHub Actions，未清理任何分支。

---

# 历史开发状态 · 主线 M，以下“本次”均指此前记录

`main` 的桌面开发入口为 [apps/lumen-rune](apps/lumen-rune/)，基于 Rune 0.1.0-alpha.8。Iced 0.9.0-dev.22 作为兼容前端。版本号沿用各自的源码基线。

| 范围 | 本次验证 |
| --- | --- |
| Apple Silicon | Rune release 构建、本地签名、启动器隔离、LazyVim、中文、两页 PDF、Markdown 矢量公式、Yazi 分屏与退出清理通过 |
| Rust | Rune 30 项通过、1 项忽略，根工作区 160 项通过、3 项忽略 |
| Windows | 保留 Rune 打包工具及之前的 [Windows 验证记录](apps/lumen-rune/BENCHMARK.md)。打包仍需 dev.22 的运行资源和 Lcode。合并版本待 Windows 真机复验 |
| Linux | 配置 Rune 构建和测试任务。桌面、输入法和完整运行包待验收 |
| Iced | 根工作区测试覆盖兼容版。既有 macOS 窗口测试见 [E10–E13](EVIDENCE.md#e10--macos-apple-silicon) |

macOS 包未附带 Windows 的 Lcode。Intel、物理键盘与中文输入法、多屏缩放、Developer ID 签名和公证待验证。GitHub Actions 的执行状态以对应提交的运行记录为准。

[开发指南](CONTRIBUTING.md) · [macOS 指南](platforms/macos/README.md) · [测试记录](EVIDENCE.md)
