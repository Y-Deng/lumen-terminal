# STATUS — OpenCode 配置共享与深色界面

2026-11-30，Windows 0.9.0-dev.8；本轮 S 系列，A/Q 为历史结果。

## 已完成和已验证

- 启动器去除强制 --standalone，构建通道改为 latest，共用数据库、服务与 TUI 状态路径。
- 配置共享 6 项验证通过：真实官方服务复用、双方会话可读、退出后服务存活、配置未改写（S2）。
- 无服务/已有服务两条路径各 22 项实际 ConPTY/wgpu/TUI 检查通过，包括 service.env、Alt+F、设置几何与 Esc（S2）。
- 已实现低饱和深色、紧凑标签、浮窗边框与标题、居中设置/关闭面板；已查看最终设置和浮窗截图。
- 最终候选 release 构建、70 次适配器组件测试、36 组公式通过（S1/S2）。
- 最终二进制的 134 项 Windows GUI 回归通过；两个窗格退出采样 46/63 ms（S2）。

## 交付与版本

- 120 项 Rust、Clippy、60 次启动压力、Lua/LazyVim 和退出延迟核验通过（S2）。
- 新程序 ../Lumen-Iced-0.9.0-dev.8-windows-x64/Lumen-Iced.exe；同名 ZIP 的 9505 个载荷逐项哈希校验通过（S4）。
- Windows 0.8.1 与 dev.7 程序、ZIP、标签保留。当前任务范围内无剩余实现或封包工作。
- 实现已本地提交并完成源码备份恢复；最终文档 checkpoint、标签和完整备份索引见 ../../work/shared-ui-final-identity.json（S5）。

## 失败、阻塞和未验证

无待用户解除的阻塞。首次固定行数裁剪测试、版本字符串/API 包装断言及编译/封包环境问题已修正，记录 S3。
上游整仓 bun run check 仍因缺失工作区依赖失败，不能称为全上游检查通过。
物理键鼠/IME、真实模型账户、任意未来 OpenCode 服务版本、Linux/macOS 本轮未验证。
旧 opencode-lumen.db / lumen/tui 不自动合并；既有 LaTeX/嵌套 Markdown/上游退出 finalizer 限制不变。
实现提交 c15c5f7f29bf63e7b93463edec788ab126a36788；本轮未推送 GitHub。
