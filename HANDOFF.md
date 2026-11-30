# HANDOFF — Yazi 预览残留修复

2026-11-30，feature/pane-opencode-tui，Windows 0.9.0-dev.9。
起点 dev.8 / 3283ad1ab088696fe85a2a568859eea0dcde24af；具体结果以 Y 系列证据为准。

## 实现与遗留

- crates/lumen-core/src/tracking.rs：字符实际写入网格后清除对应 SIXEL 像素，处理宽字符右边界和延迟换行。
- crates/lumen-core/src/graphics.rs：复用矩形相减，保留未覆盖像素；文字输出不删除 Kitty 图片。
- anchors.rs 缩小 alternate screen 时裁剪屏幕外 SIXEL，保留 Kitty；真实 resize 探针已通过。
- core.rs 新增四项回归；acceptance/yazi_probe.rs 可捕获隔离真实 Yazi 的 PTY 输出。
- Windows GUI 新增图片→文本/目录、浮窗、缩放快速切换的图层与截图检查；退出前恢复图片，以保留退出清理验证。
- 仍有完整 LaTeX 宏包、嵌套 Markdown、图片文本拖选、上游退出 finalizer 和跨平台/物理输入等历史缺口。
- 本轮未修改用户论文、全局配置或 Yazi 偏好；无需清空用户缓存。

## 当前进度与下一步

最终 release、124 项 Rust、138 项 GUI、两条 Lcode 各 22 项、6 项配置共享、70 次 OpenTUI 组件、36 组公式和完整 verify 通过。
Windows 修复和交付已完成；ZIP 的 9509 个载荷哈希验证通过。下一步按新的用户反馈迭代。
最终提交/标签、完整源码备份恢复和清洁工作树核验见 ../../work/yazi-clear-final-identity.json，不重做已完成任务。
旧 dev.8 EXE/ZIP 和 0.8.1 EXE/标签核验未变；见 ../../work/yazi-clear-preservation.json。

## 下一位 Agent 可直接使用的启动提示词

> 在 C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal 继续。先读四份根文档、git status、分支和标签，核对 Y 系列实际结果。
> 用户报告 Yazi 切换文件后旧图片覆盖文本。已真实捕获：SIXEL 预览由定位+空格擦除，原核心未同步擦图片。不要用按键事件清空所有图层，也不要修改论文。
> 实现见 tracking.rs/graphics.rs 和四项 core 测试；GUI 清理新增阶段 232..244，避免与已有复合 match 分支重号。
> 保留所有旧发行物和用户改动，不做 reset/clean。本轮交付 ../Lumen-Iced-0.9.0-dev.9-windows-x64；初次组装候选保留在 ../../work/yazi-clear-package-initial。
> PowerShell 设置 RUSTUP_TOOLCHAIN=stable、CARGO_NET_OFFLINE=true、CARGO_TARGET_DIR=(Resolve-Path native/target).Path、TEMP/TMP=(Resolve-Path ../../work/workspace-test-temp).Path、CARGO_INCREMENTAL=0。
> 上游 ../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114；Bun 1.4.4 在 ../../work/bun144/bun-windows-x64；已编译 OpenCode 2.4.3-lumen.3 通道 latest，使用 ../../work/shared-ui-notices。不要重装依赖或访问真实账号。
> 先核对 ../../work/yazi-clear-regression-final/result.json、yazi-clear-lcode-final/result.json、yazi-clear-shared-final/result.json 的通过范围，不把启动命令当完成。
> verify 设置 LUMEN_LCODE_EVIDENCE、LUMEN_LCODE_SHARED_EVIDENCE、LUMEN_LCODE_ADAPTER_EVIDENCE、LUMEN_RICH_EVIDENCE 为上述实际成功目录和 yazi-clear-adapter、yazi-clear-corpus 的绝对路径。
> 源指纹或二进制变化必须重新核验。最终通过才 seal，并用 ../../work/verify-editor-archive.ps1 逐项验证 ZIP。
> 更新四文档，记录 commit/tag、源码 bundle 独立恢复和运行 ZIP。最终身份应记录在 ../../work/yazi-clear-final-identity.json，实际存在并核对通过才可宣称完成。无 GitHub 推送任务。
> 物理键鼠/IME、用户原始文档、任意自定义 Yazi 插件和 Linux/macOS 本轮未验证；不要扩大结论。

## 仓库外资产

../../work 为测试与日志；../ 为各版本运行包；../backups 为源码历史备份。
源码 bundle 不包含运行二进制。最终工作树以 git status 和身份索引为准，不删除来源不明的新改动。
