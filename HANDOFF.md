# HANDOFF — Neovim 与 Lcode 联动

2026-12-01；feature/nvim-lcode-context；Windows 0.9.0-dev.12。功能与新包已完成验收。源码提交/备份身份见EVIDENCE N6和../../work/context-final-identity.json；接手再次核对git状态，不能从旧聊天推定已推送。

## 实现与边界

integrations/nvim/lcode.lua 用getregion/getregionpos取缓冲区快照，在LUMEN_MEDIA_DIR的同级lumen-preview-*下查找同目录存活TUI；bootstrap自动加载快捷键和命令，独立于旧opencode.nvim的4096端口配置。integrations/opencode/lumen-editor.ts管理nonce inbox、请求校验、ack、限额/超时与退出清理。tools/opencode/patches.mjs仅增加App生命周期和原生PromptRef追加方法，不替换输入框、不自动提交。

多目标由Neovim选择；约64KiB上限；不会保存文件，不自动切换Lumen窗格。当前只测Windows本机。共享服务失联重连所有权风险、Neovim RPC、多端验收仍是遗留问题。

## 下一步优先顺序

1. 根据用户实际使用反馈改进目标选择和快捷键体验；保持草稿保留、不自动提交的语义。
2. 需要扩大覆盖时，测试长选区、各种项目根目录规则和真实物理键盘；不要用固定屏幕位置推断图片是否消失。
3. 若处理共享服务失联风险，仅用隔离故障夹具，禁止在用户实际数据库上重启试验。
4. 本轮没有推送GitHub；后续得到上传要求后再推送当前功能分支/标签。保持main、旧标签和稳定包不变。

## 下一位Agent可直接使用的启动提示词

> 在C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal接手。先读TASK/STATUS/EVIDENCE/HANDOFF，运行git status --short、git branch --show-current、git log -3，并核对../../work/context-final-identity.json。当前功能是Neovim <leader>coc把选区的路径、行列、未保存内容追加到同目录Lcode草稿；绝不能自动发送或保存用户论文。
> 完整程序在../Lumen-Iced-0.9.0-dev.12-windows-x64/Lumen-Iced.exe；ZIP已逐文件核验，报告../../work/context-archive-verification.json。0.8.1、dev.11保持原样。两个candidate目录只是早期测试输入，不能交付为最终包。
> PowerShell先设RUSTUP_TOOLCHAIN=stable、CARGO_NET_OFFLINE=true、CARGO_INCREMENTAL=0、CARGO_TARGET_DIR=(Resolve-Path native/target).Path，TEMP/TMP=(Resolve-Path ../../work/workspace-test-temp).Path。
> 固定上游../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114；Bun ../../work/bun144/bun-windows-x64/bun.exe。skin 2.4.3-lumen.5在packages/cli/lumen-context-dist，构建来源../../work/context-notices。可复用现有依赖，不要更改系统OpenCode或声称干净依赖安装已验收。
> 最终证据：context-gui（138GUI、126Rust、Clippy、Lua/LazyVim、启动/退出），context-lcode-r5和context-shared（各26，后者6配置检查），context-clarity（4档）、context-adapter（70+40）、context-corpus（36/36），context-lazyvim-shortcut.json。r1/r2缩放超时；r3/r4人工停止的截图仍在。最后r5已经通过。
> lcode-smoke.mjs参数EXE RUNTIME NEW_EVIDENCE [OFFICIAL_EXE]；官方EXE为C:/Users/DengYongjie/AppData/Roaming/npm/node_modules/@opencode/cli/node_modules/@opencode/cli-windows-x64/bin/opencode.exe。只允许其配套隔离XDG/config/data/state/cache/temp和本机provider；不要使用真实服务测试故障。
> verify.mjs使用LUMEN_LCODE_EVIDENCE、LUMEN_LCODE_SHARED_EVIDENCE、LUMEN_LCODE_ADAPTER_EVIDENCE、LUMEN_RICH_EVIDENCE、LUMEN_CLARITY_EVIDENCE绑定当前二进制。新二进制必须重新验证。普通smoke清掉LUMEN_DISPLAY_CLARITY；清晰度单独设为1。
> package.mjs参数OLD_RUNTIME NEW_DIRECTORY EXE PLUGINS OPENCODE_EXE NOTICES，种子0.8.1，plugins ../../work/iced03-plugins。seal后跑../../work/verify-editor-archive.ps1，再本地提交和backup-source.mjs并独立恢复/fsck。更新四文档，保留失败证据；不移动旧标签，不将本地提交说成已上传。
