# Lumen Iced 0.8.1 Windows — 稀疏行号导致的预览失败

日期：2026-11-02。分支 `windows-0.8.1`，基线为 0.8.0 的
`e7a130490a4abf1577d64b1a3a430605f98876bc`。

后续备份任务已将源码分支和标签推送 GitHub；程序包附件尚未上传。
见 [GitHub 核验记录](ICED_0.8.1_GITHUB_BACKUP.md)。下文“未推送”描述首次打包时的历史状态。

## 问题、原因与修复

用户截图显示 `lineheight.lua:27: Cannot serialise table: excessively sparse array`。
0.8.0 将绝对文件行号用作缓存文本表的数字下标；若公式只出现在第 38 行等位置，
Lua JSON 编码器会把该表认作过度稀疏的数组并拒绝编码。更新失败后清理预览，
空闲观察器再次尝试又失败，造成源码恢复和重复警告。

- 改用连续的 `{行号, 文本}` 列表，每行只记录一次。保留行号身份、相关文本变更检测
  以及未变化布局的缓存，不放宽 JSON 编码器的全局校验，不生成占到文件行号大小的空数组。
- 同一条布局异常在恢复前只通知一次；继续允许重试。更新成功后恢复错误报告，
  后续新故障仍可提示。没有通过屏蔽警告掩盖序列化失败。
- 行内公式增高、字号、正文内容与已有预览行为保持原设计；未读取或修改用户论文文件。

## 当前证据

路径相对于仓库根目录。

- `../../work/iced081-rc1/result.json`：**129 项真实 ConPTY、内部应用事件与 Iced/wgpu
  截图验收通过**，`failure=null`，进程退出码 0。直接测试正式目录下的程序和运行文件，
  没有在验收后替换二进制或 Lua 集成文件。
- 程序 SHA-256：`16edb23cd5f90d3b5c5e3e2ff03e2c097c5bc1418b0ac9cac470c6012e47272c`。
  native 源码指纹：`7e01aadc966d22fead424da3f443628eb49bd5cd00c8ad0dde4d48f5cf150164`。
- `../../work/iced081-regression/before.log`：同一个新增回归在修复前退出 1，
  复现完全相同的 `lineheight.lua:27` 稀疏数组错误。
- `../../work/iced081-regression/after.log`：修复后退出 0。
  实际 Neovim extmark 测试覆盖第 1、38、501、10001、19999 行、多组远隔公式、
  缓存复用、无关文本编辑不重排、相关正文编辑失效缓存。
- 同一测试注入真实更新路径的 API 异常：连续重试只通知一次，异常解除后恢复，
  再次异常重新通知。测试使用 headless 的真实 Neovim API；不等于图形端到端验证。
- 新的图形 fixture 将正文整体移动到非零行号：普通模式偏移 36、禅模式偏移 1000、
  分屏偏移 10000，并记录所有 `Lumen:` 警告。`../../work/iced081-rc1/lineheight-normal.json`、
  `lineheight-zen.json`、`lineheight-split.json` 均为 **8 项通过、警告数 0、error=null**。
  检查包括进入/离开源码、完整占位和上下留白、中文/缩进/换行、同内容替换、滚动返回，原文不变。
- `67-lineheight-normal.png`、`67-lineheight-zen.png`、`67-lineheight-split.png` 已逐一查看；
  在较大行号处的公式保留行内显示，分式、积分与重复公式均无该错误造成的预览清空。
- 新增/修改的 Lua fixture 已统一为 LF，`git diff --cached --check` 退出 0。
- `../../work/iced081-rc1/verification.json`、`verification.log`：**93 个 Rust 测试通过**，
  Clippy `-D warnings`、完整 Lua/LazyVim、真实 Shell 退出延迟均通过；
  `sparseLineHeight=true`、`errorRecovery=true`。
  PDF 更新/导航、Space leader、图片/动画、弹窗、浮窗与退出清理均通过既有回归。
  本次没有重跑独立 OpenCode TUI 验证，`opencodeTui=false`。

## 保留版本

0.8.0 ZIP 和 EXE 哈希本次重新核对，分别仍为
`7d34ee6af592aac53890d39a0f2c2970da8b1c9fa9d8f9b76c227b261a1a51eb` 和
`8b8c4426c9ef6edc78cd740b1253f117ece2f524c65f3696c35a5d5e9e29007b`。
旧标签、分支和发行目录未移动；本次仅本地版本控制和备份，未推送 GitHub。

## 正式产物

- 程序：`../Lumen-Iced-0.8.1-windows-x64/Lumen-Iced.exe`。
- 压缩包：`../Lumen-Iced-0.8.1-windows-x64.zip`。完整解压后运行，不要单独复制 EXE。
- ZIP SHA-256：`8e19d40f89d1da9d1bb07e4a8b8ca7f9ed9d8e69128536fd5238414e13c4a8ca`。
- `../../work/iced081-rc1/archive-verification.json`：ZIP 哈希及全部 8,677 个文件的内容哈希
  逐项核验通过，包括正式测试结果和截图。规范化 Windows ZIP 成员路径分隔符，无重复成员。

## 验证入口和边界

```powershell
$env:LUMEN_HOME=(Resolve-Path ../Lumen-Iced-0.8.1-windows-x64).Path
& "$env:LUMEN_HOME/nvim/bin/nvim.exe" --headless -u NONE -n -i NONE -l native/tests/nvim_lineheight.lua
cargo build --release --locked --offline --manifest-path native/Cargo.toml -j 4
node native/scripts/smoke.mjs ../Lumen-Iced-0.8.1-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.8.1-windows-x64 ../../work/NEW-evidence
node native/scripts/verify.mjs ../Lumen-Iced-0.8.1-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.8.1-windows-x64 ../../work/NEW-evidence
```

不覆盖旧目录、旧标签或用户配置。原有 20000 行/2 MiB 编辑器扫描上限不变。
本次仅为 Windows 修复；Linux/macOS、OS 键盘/IME 与所有外部插件组合仍未验证。
