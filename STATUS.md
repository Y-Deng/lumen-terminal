# Lumen Rune 开发状态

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
