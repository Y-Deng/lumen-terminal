# TASK — Windows 显示与操作修复

## 当前任务（2026-11-16）

分支 `fix/windows-editor-interaction`，版本 `0.9.0-dev.2`，基线 main `6f9a1e6`。
参考本机 VimCanvas 的 `src/display-settings.cjs` 和 `renderer/app.css`：紧凑工具栏、
可调显示比例、清晰标题及表格。继续使用共享 Iced/wgpu 架构。

验收：PNG/PDF/GIF 可缩放/复位/关闭且保留 Space leader；返回正文恢复行号；
Markdown 标题、竖线表格及表格公式原生显示；Ctrl +/−/0 缩放、鼠标设置栏；
鼠标点击/拖动/释放协议与 Neovim 网格一致。重跑公式普通/Zen/分屏回归和图片清理。
不修改论文及外部 Neovim 配置，不覆盖 0.8.1 包/标签，不把 Windows 结果视为 Linux/macOS 验证。
完整 HTML/CSS/Markdown 扩展兼容不在本轮验收范围。

以下为 2026-11-02 历史重构任务。

# 历史：共享核心与三平台仓库结构

日期：2026-11-02。工作分支：`refactor/shared-platform-workspace`。

## 目标与范围

以当前 Windows Iced 0.8.1 为基线，把仓库整理为可继续开发 Windows、Linux、macOS
的单一 Cargo workspace。终端、图片协议、公式、媒体和布局逻辑共用；OS API、运行时
准备与打包职责分离。保留历史 Linux 实现及来源，不把旧分支验收当作新组合的验收。

具体范围：四个 Rust 包、统一锁文件/工具链、无 GUI 依赖的终端模型、平台适配目录、
共用 Lua 集成、三平台构建 CI 定义、依赖边界检查、Windows 回归及开发交接说明。

## 非目标与约束

- 不移动稳定标签、覆盖旧包、修改论文或宿主 Neovim/Yazi 配置。
- 不把本次结构重构当成 macOS/Linux 功能完成或正式发行。
- 不实现完整 macOS PDF/后台进程管理/签名公证；明确留出实现位置与缺口。
- 不自动合并到 main，不重写 Windows/Linux/Tauri 历史分支。
- 旧 Tauri 移至 legacy/tauri，退出当前 workspace；不以删除历史实现来“清理”。

## 验收标准

1. 根 Cargo workspace 只含 desktop/core/media/platform 四个包，单一根锁文件；
   核心依赖图不含 Iced/wgpu/Tauri，活动代码不再引用旧 Tauri 源文件。
2. 三端共用同一份核心和 Neovim 集成；系统差异归于平台适配模块，工具归于 platforms。
3. Windows workspace check、单测、fmt、Clippy、release 构建通过。
4. Windows 新测试包执行实际 ConPTY/Neovim/Iced 图形回归；验证缓存解耦后
   普通/禅模式/分屏公式、图片/动画和退出清理行为。
5. 旧发行物哈希与 refs 保留。所有未验证系统、失败命令和临时环境问题如实记录。
6. README、架构说明、平台指南和四份交接文档与实际结果一致；下一位 Agent
   可从明确分支和命令继续，不需恢复聊天历史。

验收证据索引：[EVIDENCE.md](EVIDENCE.md) 的 E1/E3 对应结构和目标依赖图，
E3/E5/E7 对应 Windows 编译、图形与分离运行时，E6 对应恢复和稳定版保留。
尚缺的真实平台验证见 [STATUS.md](STATUS.md)。
