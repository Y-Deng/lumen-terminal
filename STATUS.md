# STATUS — Neovim 与 Lcode 联动

2026-12-01；feature/nvim-lcode-context；Windows 0.9.0-dev.12。

## 已完成并验证

- 同目录选区桥接、原生输入框草稿追加、<leader>coc 和 :LcodeSend 已实现，未保存内容可以发送，不保存论文、不自动提交（N1）。
- 12项Neovim选区/通信检查、40次桥接测试、70次富媒体组件测试、TypeScript检查、36/36公式语料通过；随包LazyVim自动加载及Visual快捷键调用另行通过（N2、N5）。
- 自有后端与复用官方服务两条实际Lcode链路各26项通过，配置/会话共享6项通过。Enter前没有模型请求，后续输入与位置/内容一并发送，退出清理描述符和inbox（N3）。
- 126项Rust测试、Clippy、138项Windows GUI检查、4档缩放、60次Shell启动压力及退出延迟检查通过（N5）。
- 新目录和ZIP已封装，9529个载荷文件全部哈希匹配、无多余文件。0.8.1及dev.11保留，旧EXE及dev.11 ZIP哈希未变（N5）。

## 版本控制与备份

本轮未推送GitHub。源码提交65c634d92028699a06ce07e167e7bbcadcfa7b38，标签iced-v0.9.0-dev.12；源码ZIP与完整Git bundle已校验、独立恢复和fsck通过（N6）。后续纯文档提交/额外备份身份见../../work/context-final-identity.json。运行包不替代源码历史备份；最终工作区状态也由该文件记录。

## 阻塞、未验证和已知问题

- 当前功能无待处理阻塞。中途失败/中断和修正保留在N4；缩放后长用户消息改变了视口，最终验收定位实际回复后通过。
- Linux/macOS、OS物理键盘/IME、真实模型账户及跨机器/远程编辑器未验证。使用的是真实Neovim/OpenCode/ConPTY/wgpu和本机模拟模型。
- 不自动切换Lumen窗格；Neovim :pwd 需与Lcode当前目录一致；旧Lcode无接收入口；选择大于约64KiB会提示缩小。
- 历史OpenCode共享服务异常重连所有权风险未修复。既有Neovim定位竞态和UI/RPC迁移未宣称全部解决。
