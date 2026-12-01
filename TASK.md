# TASK — Lcode 标签切换与浮窗选区联动修复

2026-12-01，Asia/Shanghai；fix/lcode-tabs-and-discovery；起点 26dab026ca9428deddfccddc30c65b59726dc94e；目标 Windows 0.9.0-dev.13。

## 目标与范围

修复 Lcode 捕获按键时 Ctrl+T、h/l 无法切换 Lumen 工作区；修复主窗格 Neovim 和同目录浮窗 Lcode 联动提示“当前目录没有可用的 lcode”。保留选区路径、行列、未保存快照和原草稿，用户继续输入并主动发送。

## 约束与非目标

不自动提交或保存论文，不修改用户的真实 OpenCode 服务、数据库及配置。沿用现有 Iced、OpenCode TUI 和 nonce inbox 协议。保留 0.8.1、dev.11、dev.12 和旧标签/运行包。本轮只验证 Windows，不包含远程编辑器、Neovim UI/RPC 迁移或 GitHub 推送；本地版本控制与备份不等于远端上传。

## 验收标准

1. 应用捕获按键/锁定状态下 Ctrl+T、h/l 正确切换工作区，进程与草稿不重启；Ctrl+P 仍进入原 TUI 菜单，设置/确认对话框不被穿透。
2. 临时目录有 4200 个无关条目时仍能发现同目录目标；进程探测 EPERM 不误判不存在，ESRCH/过期/错误目录仍拒绝。
3. 真实随包 Neovim 先在平铺窗格启动，Lcode 后在浮窗启动；隐藏浮窗后 Visual 快捷键送达，原文件未保存，Enter 前无模型请求，主动 Enter 后含原草稿与后续问题，退出清理通信文件。
4. 自有后端/复用官方服务两条隔离路径，以及既有 GUI、Rust、Lua、富媒体回归通过；明确不是 OS 键盘/IME 或真实账户测试。
5. 独立打包并逐文件验证 ZIP；本地提交、标签、可恢复源码备份和旧版保留均记录实际证据。
