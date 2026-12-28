# Lumen Iced · 已弃用

此目录仅保留历史源码与手动回归。新功能、平台适配和界面修复统一在 [Rune](../lumen-rune/) 开发。共享库可独立演进，无需为 Iced 保留旧接口或同时实现新功能。

Iced 的 Cargo 工作区和锁文件独立于根目录。需要对照旧行为时，在仓库根目录运行以下命令。

~~~sh
npm run test:iced
cargo +1.91.1 test --locked --manifest-path apps/lumen-desktop/Cargo.toml --bin lumen-iced widget::grid_text::tests::ascii_runs_retain_each_glyph_at_fractional_zoom -- --exact --nocapture
~~~

[手动工作流](../../.github/workflows/iced-manual.yml) 只接受 `workflow_dispatch`。历史 Ubuntu 字形测试在缩放 1.0 处失败，尚待复验。手动测试的结果单独记录，不作为 Rune 合并条件。

此目录仍引用当前的共享库。精确重现旧版请在独立目录检出相应历史提交或标签。保留已有程序、个人配置与旧状态目录。参阅 [旧版使用说明](../../docs/USAGE.md)。
