# Rune 主线交接

新功能从 `origin/main` 创建短期分支，优先修改 `apps/lumen-rune`。终端模型、媒体处理、平台接口和 Neovim 集成在两个前端之间共享。Iced 兼容代码位于 `apps/lumen-desktop`。

## 复现

1. 按 [贡献指南](CONTRIBUTING.md) 准备 Node、Git 和两套 Rust 工具链。运行 `npm run build`、`npm run check` 和 `npm test`。
2. 用 `cargo test --workspace --locked` 检查完整根工作区，包括 Iced。每次修改共享依赖都检查两个 Cargo.lock。
3. 在 macOS 上按 [打包及验收步骤](platforms/macos/README.md) 使用新的输出目录，避免覆盖现有应用和验收记录。
4. Windows 的打包流程见 [Rune 指南](apps/lumen-rune/README.md)。[STATUS](STATUS.md) 记录还需要实机验证的项目。

## 可追溯版本

- 合并前的默认分支为 `6f9a1e6`。两个来源分别为 [Rune alpha.8](https://github.com/Y-Deng/lumen-terminal/tree/d757bd67b79487a1f8e0d032fe7f95e38a04cd44) 和 [macOS 运行包](https://github.com/Y-Deng/lumen-terminal/tree/2bb54d9c8b1a6d7ed2b14e85005c91ff0f8211a2)。
- 旧的 Iced dev.22 资源基线为 `c477d9a`。切换主线保留历史分支与标签。构建目录、运行包和本地验收截图不在 Git 中。
