# Lumen Iced 0.7.8 Windows 验证记录

日期：2026-11-01。分支 `windows-0.7.8`，基线 `a5ec0af29280ec3176d47fdd8f88e9cb7468f15a`（`iced-v0.7.7`）。
本轮仅针对 Windows Iced；不修改 Linux 开发分支、Tauri 归档、用户论文或系统 Neovim 配置。

## 范围与修改

1. PDF/图片缓存加入文件修订检测（大小、mtime、ctime、inode），每 250 ms 检查已缓存/可见文件。
   外部修改会取消过时解码任务、失效该文件所有页面缓存，再生成新像素；保留当前页和缩放状态。
   实际更新延迟还包括 PDF 解码时间，不能承诺任意 PDF 都在 250 ms 内完成渲染。
2. which-key 会用 `eventignore=all` 创建窗口，并在 `getchar()` 内等待，此时可能没有窗口事件/SafeState。
   增加每 100 ms 的可见几何观察；相同布局不发送新帧，不强制重绘正文，不扫描整个文件。
   Neovim 仍负责窗口遮挡和布局，Iced 使用裁剪区域绘制。
3. 正常 Shell `exit` 自动移除空工作区，保持剩余工作区的选择与关闭确认目标。
   最后一个会话退出时结束程序；先让后台会话/缓存销毁完成，避免进程退出中断清理。
   非零退出码仍保留错误输出，便于诊断。
4. 启用鼠标跟踪的 TUI 收到带窗格内坐标的滚轮事件（SGR/UTF-8/传统编码），不再统一收到方向键。
   像素滚轮累计不足一行的余量；Shift+滚轮保留本地历史滚动。
5. Shift+Enter、Ctrl+Enter 使用带修饰键的 CSI-u 编码；普通 Enter 不变。

英文空格问题：用户确认暂时不能重现，并明确要求暂不处理。本轮没有修改文本排版来猜测性修复它。
隔离 OpenCode 固定长段落、缩放和滚动测试不代表原问题已解决。

## 验证结果

- Rust 普通测试：最终验证中 92 通过、0 失败；2 个显式环境测试默认忽略，但已在 verify 中单独执行并通过。
- `native/tests/nvim_pdf.lua`：真实 Neovim + 解码助手通过，修改测试 PDF 副本并验证新旧像素不同；
  包括同路径同大小修改、其他页缓存失效、闲置更新、关闭重开、翻页及 Space leader 保留。
- 隔离 OpenCode 2.2.1 实测已运行：导入自行生成的固定回复，无模型请求；120/64/160 列文本、
  滚轮移动回复而保留输入、Shift+Enter 两行输入通过。最终 verify 已使用包内运行时重新执行并通过。
- 最终包图形验收：`../../work/iced078-final2/result.json`，脚本退出码 0，123 项通过、failure=null、
  最终窗格数量 0。使用真实 ConPTY/Neovim/Yazi、内部事件和 Iced/wgpu 截图。
  分屏/媒体窗格正常退出响应为 77/62 ms；剩余工作区和私有缓存清理后实际进程退出码 0。
- `popup-normal.json` 与 `popup-zen.json` 各 5 项通过，layoutClears=0、forcedRedraws=0；
  `68-which-key-normal.png`、`68-which-key-zen.png` 已目视检查，菜单内容及边框完整。
- `verify.mjs` 退出码 0：`verification.json`、`verification.log` 包含上述结果、Clippy `-D warnings`、
  全套原生 Lua 回归、独立 LazyVim、256 公式、图像/GIF/PDF、重排/菜单和容量检查。
  单独真实 Shell 退出延迟为分屏 71.3348 ms、浮窗 49.7626 ms、最后窗格 54.6784 ms。
- 版本绑定：EXE SHA-256 `3c75df4ae03bdd830540e6ebd0c26baeb6bfcf86f1a99669f42832a86381830e`；
  native 源码指纹 `49a5fc10deeac8a17762e3517d3ec1b659b4f75f8ef7a5dc5b0987b4c09a6598`。
  指纹仅覆盖 native（排除 target），不是整个仓库或 Git 提交哈希。
- 测试用外部 OpenCode 2.2.1 的 EXE SHA-256 为
  `9dbff1ac01e9dd0eafff2754e2b688a99929360e57b9e6ea2cc662eaa7cf3696`；不捆绑或升级系统 OpenCode。

## 保留的失败记录

路径相对于仓库根目录：

- `../../work/iced078-rc1/result.json`、`../../work/iced078-rc1-retry/result.json`：阶段 1 超时，
  首次自动输入的 `nvim` 在 PowerShell 中成为 `vim`。这是 0.7.7 已记录的启动握手现象；
  验收现在先给空提示符完成 PSReadLine 初始化。不将这项测试准备调整宣称为产品首字符问题的修复。
- `../../work/iced078-rc2/result.json`：32 项检查后测试脚本报 `E5060: Unknown flag: 1`。
  原因是 Lua `gsub()` 多返回值被当作 `writefile()` 的第三参数；已修正测试代码。
- `../../work/iced078-final/`：截图探针读取到刚创建但尚未写完的 JSON，验收程序报 EOF 并退出，
  未产生 result.json；已改为等下一帧读取完整标记。该候选包改名为
  `../Lumen-Iced-0.7.8-unverified-windows-x64` 保留，不能作为正式通过的包。
- `../../work/iced078-opencode-probe/`：本地服务连接受网络限制，日志为 `EACCES`；获准网络访问后重试。
- `../../work/iced078-opencode-probe3/`、`../../work/iced078-opencode-probe4/`：导入成功后 standalone CLI 等待服务退出，
  测试过早发送启动命令导致 TUI 未启动；修正测试时序，保留日志。
- `../../work/iced078-opencode-paragraphs/`：160 列时 OpenCode 出现会话侧栏，测试将标题 `Lumen` 误判为连字；
  修改断言覆盖已知侧栏文字后，`../../work/iced078-opencode-paragraphs2/` 通过。
- 开发中一次 Rust 编译因测试访问私有 `App.next` 失败，已改用工作区公开 focus；后续完整 Rust 测试通过。

## 验证边界

真实 PTY/Neovim/OpenCode 与内部事件测试不等同于人工 OS 键盘、鼠标、IME、多机或跨平台验收。
旧 Windows 0.7.7 运行目录、ZIP 和标签应保留。当前没有声称 Linux 验证完成。

## 最终产物与版本控制

- 运行入口：`../Lumen-Iced-0.7.8-windows-x64/Lumen-Iced.exe`。
- ZIP：`../Lumen-Iced-0.7.8-windows-x64.zip`，94,186,440 字节；需完整解压运行。
- ZIP SHA-256：`2be87848051d6cd9ce0886d42853c6314d37c8109506d9efeddc797a870c3276`。
- `seal.mjs` 退出码 0；包内带验收报告、截图、日志及隔离 OpenCode 文本快照。
- `../../work/iced077-archive-check.ps1` 本次复用到 0.7.8 ZIP，逐一核对 8,673 个清单文件；
  加上 manifest.json 共 8,674 个文件条目，退出码 0，无缺失/重复/额外文件。
  实际报告：`../../work/iced078-final2/archive-verification.json`。
- 旧 0.7.7 ZIP 本次重新计算 SHA-256，仍为
  `2fb2746e5f94bb763f20d86a4ca1aaae859432d3f68727d2c0711a45dca08c4b`。
- 源码版本使用 `windows-0.7.8` 与不可变注释标签 `iced-v0.7.8`。
  备份入口 `node scripts/backup-native.mjs iced-v0.7.8` 从干净工作区生成全引用 Git bundle、
  标签源码 ZIP、已校验的便携 ZIP 及 backup.json；不覆盖旧备份。
  GitHub 源码引用与本地二进制备份是不同范围；本次未上传 GitHub Release 二进制资产。

## 复现命令

在仓库根目录执行。打包及 smoke 目录必须是全新目录；下列路径为本次已执行记录，不能直接覆盖重跑。

```powershell
cargo build --release --locked --offline --manifest-path native/Cargo.toml -j 4
node native/scripts/package.mjs ../Lumen-0.10.0-windows-x64 ../Lumen-Iced-0.7.8-windows-x64
node native/scripts/smoke.mjs ../Lumen-Iced-0.7.8-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.7.8-windows-x64 ../../work/iced078-final2
$env:LUMEN_PROBE_OPENCODE='C:\Users\DengYongjie\AppData\Roaming\npm\node_modules\@opencode\cli\bin\opencode.exe'
node native/scripts/verify.mjs ../Lumen-Iced-0.7.8-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.7.8-windows-x64 ../../work/iced078-final2
node native/scripts/seal.mjs ../Lumen-Iced-0.7.8-windows-x64 ../../work/iced078-final2
```

上述最终构建、打包、smoke、verify、seal 均退出码 0。所有候选失败记录保留，未将其计入通过结果。
