# Lumen Iced 0.7.7 Windows 验证记录

验证完成日期：2026-10-21；版本控制与备份日期：2026-10-22。
开发分支 `windows-0.7.7` 基于 `main` 的 `877eb086e443c0073e5c2efa1d97ba724fefd611`，
发布后与 `main`、注释标签 `iced-v0.7.7` 指向同一发布提交。
不合入 `iced-linux`，不改变其尚未完成验证的状态。

## 本轮修改

- Neovim 的光标不动时，自动换行、折叠、行号列及插件浮窗变化可能不产生
  原来的刷新事件，导致绝对坐标预览保留旧位置。本轮用 `SafeState` 检查当前
  窗口及预览范围的屏幕几何，并监听相关 `OptionSet`；几何未变不发送重复帧。
- 在 Neovim 更新占位并 redraw 后重新读取窗口裁剪/视口数据，避免把旧视口
  与新的 `screenpos()` 混用。折叠范围内不发送图片覆盖折叠摘要。
- 新建平铺、浮窗、工作区与布局解码统一使用总计 32 个终端、16 个工作区的上限。
  标签栏支持横向滚动。含 32 个终端的深层嵌套树保存/恢复以及超限拒绝有自动测试。
- 这些修复针对已复现路径，不表示所有偶发错位或 Kitty/SIXEL 兼容性问题已解决。

## 验证状态

正式包已通过下述验证，ZIP 封装和逐文件校验均完成。
主要证据目录：`../../work/iced077-final/`。

- `cargo build --release --locked --offline --manifest-path native/Cargo.toml -j 4`：退出码 0。
- `cargo test --locked --offline --manifest-path native/Cargo.toml -j 4`：90 通过，0 失败；
  另有 1 个需要显式运行目录的真实 Shell 退出延迟测试默认忽略；完整验证已单独执行并通过。
- `cargo clippy --locked --offline --manifest-path native/Cargo.toml --all-targets -j 4 -- -D warnings`：退出码 0。
  编译器报告增量缓存硬链接失败而改为复制文件的环境警告，未报告代码 lint 错误。
- 新增 headless `native/tests/nvim_position.lua`：通过。其 `SafeState` 由测试显式触发；
  对应真实 TUI 自动空闲事件由 `nvim_position_ui.lua` 另行检查。
- 正式包 `smoke.mjs`：退出码 0，119 项检查通过，`result.json` 的 `failure=null`。
  使用内部交互事件、真实 ConPTY/Neovim/Yazi 及 Iced/wgpu 截图，不等同于 OS 键盘测试。
- `position-normal.json`、`position-zen.json`、`position-split.json` 各 4 项通过，
  同时比对实际终端覆盖图坐标与 Neovim 报告。截图 `66-position-*.png` 已目视检查。
- 普通/禅模式菜单测试：`popup-*.json` 均为 `layoutClears=0`、`forcedRedraws=0`。
- 真实容量测试至少 12 个会话并存，并验证新增浮窗退出后进程结束、原会话保留；
  `67-expanded-capacity.png` 已目视检查。32 个终端和 16 个标签的边界/恢复是单测范围，
  不是 32 个真实重负载终端的性能验收。
- `verify.mjs`：退出码 0；`verification.json` 与 `verification.log` 包含 Rust/Clippy、
  新增定位、256 公式、图片/PDF、基线/字号、菜单、浮窗快捷键、独立 LazyVim 等验证。
- `exit-latency.json`：真实 Shell 分屏 59.81 ms、浮窗 49.41 ms、最后窗格 49.03 ms。
  图形验收中的分屏/媒体窗格关闭分别为 79/39 ms（`result.json`），均低于 750 ms 阈值。

验证绑定：

- `Lumen-Iced.exe` SHA-256：`b33dbfab24ddfbbc52f1327a3f4b472a509f67722b25d1dd95909a7c6688e902`。
- Native 源码指纹：`b3b589c33cd757b3b6593b8449aa9206e34a279d7c6851c83346f931aff92477`。
  指纹覆盖 `native/`（排除 `target/`）；不等于 Git commit 或整个仓库哈希。

## 失败记录与边界

路径以项目根目录 `outputs/lumen-terminal` 为基准：

1. `../../work/iced077-rc1/result.json`：图形脚本退出码 1，阶段 1 超时。
   测试发送 `nvim --version`，PTY 输出为 `vim --version`，首字符未进入命令。
   相同包重跑通过该阶段，原因尚未确定；未将这次失败归因于图片修复，也未声称修复它。
2. `../../work/iced077-rc1-retry/result.json`：脚本退出码 1，115 项通过后阶段 194 超时。
   报告中实际存在 15 个会话，新建的 11 个浮窗均有 PowerShell 提示符。
   旧的狭窄/滚动窗格没有可见 `PS` 文本，导致验收条件误判；已改为检查所有会话
   无错误且存在，并只要求新浮窗显示启动提示符，另增加退出进程检查和容量截图。
3. 这两次失败目录、候选包和 `../Lumen-Iced-0.7.7-unverified-windows-x64`
   均保留，不能作为通过验收的发行物。
4. 未做人工 OS 键盘、IME、宿主剪贴板或多机验收；受限测试会话中曾出现剪贴板
   `OS error 5` 提示，本轮不宣称剪贴板问题已解决。32 个重型任务同时运行的性能未验证。
5. 未读写用户论文；测试仅修改自动生成的临时文档，不读取或覆盖系统 Neovim 配置。

## 保留版本

本轮重新计算旧 ZIP 的 SHA-256，与既有记录一致：

- `../Lumen-Iced-0.7.6-windows-x64.zip`：
  `94d6c099c69da8a94ccf12dac057c0ced884f0562dc73aa4c7b07903857dc4d8`。
- `../Lumen-0.10.0-windows-x64.zip`：
  `c21aa58bded80b1dc73795349fdfcc317856cb5a3712a8015ee26301aa74a32e`。

## 复现入口

在项目根目录执行；打包和 smoke 目标目录必须全新，避免覆盖旧产物：

```powershell
node native/scripts/package.mjs ../Lumen-0.10.0-windows-x64 ../Lumen-Iced-0.7.7-windows-x64
node native/scripts/smoke.mjs ../Lumen-Iced-0.7.7-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.7.7-windows-x64 ../../work/iced077-final
node native/scripts/verify.mjs ../Lumen-Iced-0.7.7-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.7.7-windows-x64 ../../work/iced077-final
node native/scripts/seal.mjs ../Lumen-Iced-0.7.7-windows-x64 ../../work/iced077-final
```

`verify.mjs` 和 `seal.mjs` 均退出码 0。

## 交付产物与归档核验

- 运行入口：`../Lumen-Iced-0.7.7-windows-x64/Lumen-Iced.exe`。
- 便携包：`../Lumen-Iced-0.7.7-windows-x64.zip`，93,963,973 字节；必须完整解压运行。
- ZIP SHA-256：`2fb2746e5f94bb763f20d86a4ca1aaae859432d3f68727d2c0711a45dca08c4b`。
- `../../work/iced077-archive-check.ps1` 对 ZIP 内清单覆盖的 8,665 个文件逐一校验 SHA-256；
  加上 `manifest.json` 共 8,666 个文件条目，退出码 0，无缺失/重复/额外文件。
  结果：`../../work/iced077-final/archive-verification.json`。
- 便携目录及 ZIP 内 `test-evidence/` 包含 119 项验收结果、90 项测试/Clippy/Lua 日志、
  定位/菜单 JSON 和截图；归档校验结果保存在外部证据目录，未在 ZIP 封装后修改 ZIP。
- 源码通过 `windows-0.7.7`、`main` 和注释标签 `iced-v0.7.7` 保存；本地备份由
  `scripts/backup-native.mjs` 生成并记录提交及逐文件哈希。GitHub Release 二进制资产
  不属于源码提交；其是否上传须以远端 Release/API 核验为准。
- 原有 Windows 0.7.6 便携目录、ZIP 和 `iced-v0.7.6` 标签未覆盖，Linux 分支未修改。
