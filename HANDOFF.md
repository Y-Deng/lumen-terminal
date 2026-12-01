# HANDOFF — Lcode 原生正文与行内公式排版

2026-12-01；fix/lcode-inline-layout；Windows 0.9.0-dev.14。实际进度见 STATUS；当前证据 I，历史 F/N/D 等不冒充本轮结果。

## 实现与边界

integrations/opencode/lumen-inline.ts 使用 OpenTUI Markdown inlineHook 获取带样式 span，用原生 TextBufferView 测量宽度并放置 TextRenderable。公式单独请求 lumen-rich kind=inline，返回 PNG/base64、宽高、基线、密度 JSON；math.rs 与 Neovim 共用测量路径。按墨迹上升/下降预留整行，图片填充到精确格大小，文字对齐同一基线。列表/引用递归保留原生容器。其他块渲染与原 TUI 操作不变。

## 遗留和下一步

1. 完整GUI138、Rust129、Clippy/Lua/压力及最终专项均通过；读取I5/I6和实际报告，封包9595载荷和源码备份独立恢复核验均通过，不将application exitStatus=0误当assertion通过。
2. 本轮已完成。下一步先核对../../work/lcode-inline-final-identity.json、I7与实际Git状态，再按用户新反馈开发。功能提交57b91d6dd8f78eb74fb975bb59ec4b1d4f4ba989，标签iced-v0.9.0-dev.14不移动。
3. 物理键盘/IME、多显示器 DPI、Linux/macOS 和真实模型环境另行验收。
4. 不改真实用户服务、数据库、论文，不移动旧标签，不覆盖旧发行包；本轮未授权 GitHub 推送。

## 下一位 Agent 可直接使用的启动提示词

> 接手 C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal。先读 TASK/STATUS/EVIDENCE/HANDOFF，git status --short、branch --show-current、log -3。当前 fix/lcode-inline-layout，从 0affd50 开始；dev.13/0.8.1 原样保留。确认 ../../work/lcode-inline-* 实际结果，不用历史 F 验收替代本轮。
> PowerShell：RUSTUP_TOOLCHAIN=stable、CARGO_NET_OFFLINE=true、CARGO_INCREMENTAL=0、CARGO_TARGET_DIR=(Resolve-Path native/target).Path、TEMP/TMP=(Resolve-Path ../../work/workspace-test-temp).Path。Bun ../../work/bun144/bun-windows-x64/bun.exe，Node24.19.0，Rust1.91.1。
> 上游 ../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114，skin 2.4.3-lumen.6 位于 packages/cli/lumen-inline-dist-r2/cli-windows-x64/bin/opencode.exe，provenance ../../work/lcode-inline-notices-r1。重编需 OPENCODE_VERSION=2.4.3-lumen.6、OPENCODE_CHANNEL=latest、OPENCODE_TARGET=windows-x64，并用 Bun --tsconfig-override lumen.tsconfig.json packages/cli/script/build.ts --single --skip-install --skip-web-ui --outdir=NEW。先验证 build 脚本递归删除目标位于 packages/cli 下且目录不存在。不要运行 dev:live 或接触真实服务。
> 正式组装目录 ../Lumen-Iced-0.9.0-dev.14-windows-x64-r2；无r2后缀及candidate为中间产物，不交付。最终EXE SHA256 815501d4898fd783d4796d42987c64bcd77fc01fa4d9d852d0c8c54d912da0a6。worker SHA256 b78f95951216506ee6233a9a292b81d79c0539bd81420fe5d136b22ca0d24358。
> 证据前缀 lcode-inline-：before（预期失败旧版）、after-r2（15专项通过，准确120/200%缩放）、adapter-final（100+40和TypeScript）、corpus-final（36）、gui-r2（138/129）、own-r2（29）、shared-r2（29+6）、clarity（4）。所有最终结果exit0，详查result.json/日志。LUMEN_LCODE_INLINE_CHECK=1 开启专项；正常 Lcode 验收不要设置该变量。lcode-smoke.mjs EXE RUNTIME NEW_EVIDENCE [OFFICIAL_EXE] 使用隔离状态、本地 provider；官方EXE C:/Users/DengYongjie/AppData/Roaming/npm/node_modules/@opencode/cli/node_modules/@opencode/cli-windows-x64/bin/opencode.exe。
> verify.mjs 前设 LUMEN_LCODE_EVIDENCE=own-r2、LUMEN_LCODE_SHARED_EVIDENCE=shared-r2、LUMEN_LCODE_ADAPTER_EVIDENCE=adapter-final、LUMEN_RICH_EVIDENCE=corpus-final、LUMEN_CLARITY_EVIDENCE=clarity、LUMEN_INLINE_EVIDENCE=after-r2（均完整路径），参数最终EXE/运行时/gui-r2目录。源指纹验证期间不再改 apps/crates/integrations/tests/platforms/tools/assets。
> seal.mjs FINAL_RUNTIME GUI_EVIDENCE 后，用 ../../work/verify-editor-archive.ps1 核验 ZIP。修改代码后必须新目录重新组装。保留原有 options.lua 英文拼写/CJK 忽略变更。功能提交57b91d6dd8f78eb74fb975bb59ec4b1d4f4ba989及标签iced-v0.9.0-dev.14已保存，源码备份独立恢复/fsck通过见I7。运行ZIP SHA256=67f32e59ed99a890373854620781d315e5d142527f2181023c04d2885aa714c9；9595个载荷校验通过。最终纯文档HEAD、补充备份和工作区状态见../../work/lcode-inline-final-identity.json；没有GitHub推送。
