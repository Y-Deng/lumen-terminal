# STATUS — OpenCode 配置共享与深色界面

2026-11-30，Windows 0.9.0-dev.8；本轮 S 系列，A/Q 为历史结果。

## 已完成和已验证

- 启动器去除强制 --standalone，构建通道改为 latest，共用数据库、服务与 TUI 状态路径。
- 配置共享 6 项验证通过：真实官方服务复用、双方会话可读、退出后服务存活、配置未改写（S2）。
- 无服务/已有服务两条路径各 22 项实际 ConPTY/wgpu/TUI 检查通过，包括 service.env、Alt+F、设置几何与 Esc（S2）。
- 已实现低饱和深色、紧凑标签、浮窗边框与标题、居中设置/关闭面板；已查看最终设置和浮窗截图。
- 最终候选 release 构建、70 次适配器组件测试、36 组公式通过（S1/S2）。

## 进行中

最终候选 Windows 全量 GUI、Rust/Clippy、ZIP 核验、源码提交与备份恢复尚在进行。

## 失败、阻塞和未验证

无待用户解除的阻塞。首次固定行数裁剪测试、版本字符串/API 包装断言及编译/封包环境问题已修正，记录 S3。
上游整仓 bun run check 仍因缺失工作区依赖失败，不能称为全上游检查通过。
物理键鼠/IME、真实模型账户、任意未来 OpenCode 服务版本、Linux/macOS 本轮未验证。
旧 opencode-lumen.db / lumen/tui 不自动合并；既有 LaTeX/嵌套 Markdown/上游退出 finalizer 限制不变。
当前改动尚未提交，未进行 GitHub 推送。
