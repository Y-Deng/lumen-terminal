# Iced 0.7.4 Windows 原生预览版

发布分支：`iced-native`。版本标签：`iced-v0.7.4`。
本次将 0.5.0 之后已在本地交付、验证的原生版本改动归档到版本控制。
旧快照不伪装成独立历史提交；已有本地版本包和源码备份继续保留。

## 主要改进

- Neovim 负责公式请求、占位和预览布局；原生层接收私有资源和几何信息。
- 统一公式基础字号，按 Typst 实际数学基线对齐正文，分别预留上下空间。
- 禅模式、侧栏、分屏、缩放和滚动后重新定位、裁剪并清理图片。
  行内空间不足时显示 `[math]` 引用，将完整公式放在段后的独立预览行；
  窗口仍过窄时保留源码并提示，不显示残缺公式。
- 支持显式公式编号、同屏大量公式和逐公式失败提示；保留展示公式居中。
- 仅在光标进入对应源码范围时露出源码，关闭竞争的 TeX Unicode 公式替换。
- PDF 翻页和查看器操控改进，保留 Space 作为 Neovim leader。
- 明显的光标样式及正常 `exit` 快速关闭窗格；图片、GIF、PDF 和原有
  Kitty/SIXEL 功能继续参加回归测试。

## 验证记录

- 83 项 Rust 单元/集成测试通过；Clippy all-targets `-D warnings` 通过。
- 105 项真实 ConPTY + Iced/wgpu 运行检查通过，包含实际截图。
- Lua/隔离 LazyVim 验证覆盖 256 公式、布局、原文不变、PDF leader、
  图片、原生 TeX、统一字号和基线数据。
- 三种 Shell 退出延迟：分屏 60.29 ms、浮窗 43.59 ms、最后窗格 48.75 ms。
- ZIP 内 8,648 个文件逐一通过 SHA-256 清单校验（含清单自身）。
- 验收由内部事件驱动真实 PTY 和 GUI；没有声称验证 OS 键盘/中文输入法。
- 此次发布归档仅增加根目录版本说明、忽略本地探针及发布记录，
  不改变已经验收的 `native/` 源码或便携包。

## 产物

便携包：`Lumen-Iced-0.7.4-windows-x64.zip`，93,371,154 字节。
完整解压后运行 `Lumen-Iced.exe`，不要单独移动 EXE。

| 对象 | SHA-256 |
| --- | --- |
| 便携 ZIP | `ca01712ed1778645ef58459cb23c573335c246c105aac4976cf8d2916e4617a1` |
| GUI EXE | `883e5a8cfc01bc3f3145d5a889165ca58ae92280d458700d0f03e71e72ea5363` |
| 已验证 native 源码指纹 | `56b0fa78c4abf536de09e335fc413bcbfced15487595abbd4b830e583aa7c47e` |
| 保留的 0.7.3 ZIP | `311ccbfb68543116c4a8c01fe769f3f157ee36c136c0bc5bb91ce9c27720fdd9` |
| 保留的 Tauri 0.10.0 ZIP | `c21aa58bded80b1dc73795349fdfcc317856cb5a3712a8015ee26301aa74a32e` |

原始验收报告、日志和截图随便携包的 `test-evidence/` 一起保存。
构建和复验入口见 `native/README.md`。

## 版本控制与恢复约定

- `main` 固定保留稳定提交 `92188fb7cfb1375719366f198404fbf2f6e0dfdf`，
  `v0.10.0` 标签对象固定为 `6e1c6d997beafb6bd5dc3ee53542addc382d207c`。
- 原生开发提交进入 `iced-native`；原生版本标签使用 `iced-vX.Y.Z`，
  不复用稳定版编号，不移动或覆盖已发布的标签和附件。
- 发布前校验源码指纹与测试证据；安装包不进入 Git 历史，
  使用私有仓库的 Release 附件保存。
- 每次发布另存完整 Git bundle、标签源码 ZIP、已验收便携 ZIP、
  SHA-256 和备份清单；从 bundle 克隆并执行 `git fsck --full` 验证恢复。
- 恢复示例：`git clone --branch iced-native lumen-terminal.bundle lumen-restored`，
  然后 `git switch --detach iced-v0.7.4`。稳定版本可切换到 `v0.10.0`。

本版仍为 Windows x64 未签名预览版；不宣称完整 Kitty/SIXEL 兼容、
Linux/macOS 支持、全 GPU/DPI 兼容或 OS 输入法验证。
