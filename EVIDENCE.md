# EVIDENCE — 全宽原生 OpenCode 客户端

所有 N 系列路径相对本仓库根目录，日期 2026-11-30，Windows x64 / PowerShell / Rust stable 1.91.1。

## N1 — 基线、构建与失败记录

基线 `1256df9fe6ee6dada4efba1980cf45f7065d6a24`，分支 `feature/native-opencode`，版本 `0.9.0-dev.4`。
使用 `RUSTUP_TOOLCHAIN=stable`、`CARGO_TARGET_DIR=native/target`、
`TEMP/TMP=../../work/workspace-test-temp`、`CARGO_INCREMENTAL=0`。

- `cargo check --workspace --locked --offline -j4`：check1/2/3 日志退出 0；文件为 `../../work/native-opencode-check*.log`。
- `cargo test --workspace --offline --locked -j4`：110 项普通测试通过，`../../work/native-opencode-unit.log`，退出 0；之后小修改由 N3 verify 重跑。
- 严格 `cargo clippy --workspace --all-targets --offline --locked -j4 -- -D warnings`：
  `native-opencode-clippy.log`、`clippy2.log` 失败（退出 1，布尔条件和测试默认初始化警告），
  修复后 `../../work/native-opencode-clippy3.log` 退出 0。
- `cargo build --workspace --release --offline --locked -j4`：`../../work/native-opencode-build.log` 退出 0。
- 最初大补丁的同路径删除/新增被工具原子拒绝，拆分后成功；首次 fmt 的缺括号语法错误已修复。
- 一次未设置隔离 XDG 的 CLI help 因宿主日志写入权限失败；后续命令均使用测试目录，未更改宿主配置。

## N2 — 实际 OpenCode API 与原生输入链路

测试 CLI：本机 `@opencode/cli` 的 OpenCode 2.4.3。实际服务监听 `127.0.0.1:41966`；
模型 `lumen-fixture/fixture` 指向 `127.0.0.1:41967/v1`，由 `tests/opencode/provider.mjs` 返回固定消息。
测试 XDG、项目、数据库均在 `../../work/native-opencode-test`；不调用真实模型、不修改真实会话。
配置与服务日志留在该本地工作目录。服务日志包含临时认证信息，不复制进仓库或发行包。

命令：`cargo test --offline --locked -p lumen-platform live_native_client -- --ignored --nocapture`。

- api1：退出 101，新会话尚未显式选模型导致断言失败；改为先选择并读取确认 fixture 模型。
- api2：退出 101，测试未设置 ask 权限规则，未产生待确认请求；后续在隔离会话显式设置。
- api3：退出 101，`partial_observed=false`。证据说明 list 接口未给出逐字增量，不能宣称流式 GUI 已完成。
- api4：退出 101，测试误将创建权限请求的返回 `ask` 当作最终 `deny`；改为检查显式回复后待确认项消失。
- api5：退出 0，完整通过新建、模型/代理、幂等发送（用户消息仅一条）、最终回复匹配、表单回答、权限拒绝、中断。
  `../../work/native-opencode-api5.log`。`../../work/native-opencode-provider.jsonl` 记录 slow 请求 cancelled；
  中断后 time.idle >= time.busy。随后完成一条用于 GUI 的回复。
- `cargo test --offline --locked -p lumen-iced live_native_composer_to_reply -- --ignored --nocapture`：退出 0，
  `../../work/native-opencode-composer1.log`。验证原生事件分发、带换行输入、输入清空和历史恢复、实际 API 消息和富文本纹理。
  这是界面状态/渲染链路测试，不等于物理键盘或 IME 验收。

## N3 — Windows 最终验收

- r1：`../../work/native-opencode-smoke1.log`，wrapper 退出 1，应用退出码 0，但 result.failure 非空，
  仅 42 项通过。popup-normal 在公式准备阶段失败（Expected two real math slots）；加入最多 8 秒的实际就绪等待，
  不改变后续弹窗稳定性断言。r1 不可作为最终交付。
- r2：`../../work/native-opencode-smoke2.log`，wrapper 退出 1，应用退出码 0，113 项通过后 stage 95 超时。
  PDF page1 截图空白（coloredPixels=0），最终状态有 1 个公式图像、0 渲染错误。不得据此宣称 PDF 通过。
  普通/Zen popup 报告已通过，均 layoutClears=0、forcedRedraws=0。verify 因 GUI 失败主动拒绝运行，退出 1。
  为 PDF 首帧加入最多 8 秒的后续截图检查，保留原始红/绿像素阈值和总超时。r2 不可作为最终交付。
- build2/build3 均退出 0；对应日志 `../../work/native-opencode-build2.log`、`native-opencode-build3.log`。
  r3 最终验收如下，不把前两次失败候选视为通过。

最终对象 `../Lumen-Iced-0.9.0-dev.4-windows-x64-r3`：

```powershell
node platforms/windows/smoke.mjs ../Lumen-Iced-0.9.0-dev.4-windows-x64-r3/Lumen-Iced.exe ../Lumen-Iced-0.9.0-dev.4-windows-x64-r3 ../../work/native-opencode-gui-r3
node platforms/windows/verify.mjs ../Lumen-Iced-0.9.0-dev.4-windows-x64-r3/Lumen-Iced.exe ../Lumen-Iced-0.9.0-dev.4-windows-x64-r3 ../../work/native-opencode-gui-r3
```

- 两条命令均退出 0，日志 `../../work/native-opencode-smoke3.log`、`native-opencode-verify3.log`。
- result.json：136 项真实 PTY/Iced/wgpu 窗口检查通过，failure=null，退出 0。
  实际检查截图 `84-opencode-preview.png` 为全宽原生客户端，`32-neovim-pdf-page1.png` 有完整红色第一页。
  GIF/PDF/公式/菜单/分屏/浮窗/退出断言全部通过。GUI split/media-pane 退出耗时 79/59 ms。
- verification.json：110 项 Rust 普通测试、严格 Clippy、Lua/LazyVim、5 轮共 60 个终端首命令和清理均通过。
  独立实际 shell split/float/last 退出约 49.64/49.33/27.03 ms，均小于 750 ms。
- opencode-native.log：原生 composer 与平台 API 两项 ignored 集成测试通过；opencode-companion.log
  是沿用名称的 v2 只读接口测试，不表示仍有侧栏。opencodeTui=false：本轮没有重跑原 TUI 输入探针。
- `node tools/check-architecture.mjs` 退出 0，`../../work/native-opencode-architecture.log`。
- 已测源码指纹 `45f72cd1f5d5c63980e1795a96ce10d0328ecddf5d696255febb4417bb24f284`，
  EXE SHA-256 `da5ce1e6edf5b43873c02871b40de1d1ff70fb4ac2d220f240131ce85dcdc550`，与 r3 清单一致。

边界：窗口输入使用内部事件，API 使用本地模拟模型；不是物理键鼠/IME、真实模型账户或 Linux/macOS 验收。

## N4 — 运行包

`node platforms/windows/package.mjs ../Lumen-Iced-0.9.0-dev.3-windows-x64-r5 ../Lumen-Iced-0.9.0-dev.4-windows-x64-r1 native/target/release/lumen-iced.exe`
退出 0，`../../work/native-opencode-package.log`；8586 个初始清单文件。
EXE SHA-256 `e82effa09a4e9bf6df0b31fb9488bd8ee23d95bf0e2954fb62bee768f6c56d2a`。
上述 r1 包未通过完整 GUI 验收，不是最终交付。r2 EXE 为 `074fb7f8de71223c3628360146ff4afed96b96b702bfdfb8c1520d4627f90005`，
同样保留为失败测试候选。

最终交付：`../Lumen-Iced-0.9.0-dev.4-windows-x64-r3/`，直接启动 `Lumen-OpenCode.cmd`；
`Lumen-Iced.exe` 默认进入终端，`--opencode` 进入新界面。启动脚本内容及参数入口已检查；
GUI 本身由窗口测试切换进入，未宣称物理双击/OS 输入测试。

`node platforms/windows/seal.mjs ../Lumen-Iced-0.9.0-dev.4-windows-x64-r3 ../../work/native-opencode-gui-r3`
退出 0，日志 `../../work/native-opencode-seal.log`。
`../../work/verify-editor-archive.ps1` 校验 ZIP 中全部 8690 个清单文件，额外文件 0，退出 0；
报告 `../../work/native-opencode-archive-verification.json`。

- ZIP：`../Lumen-Iced-0.9.0-dev.4-windows-x64-r3.zip`，95564306 字节。
- ZIP SHA-256：`da0176821d9a5aad524f5d2e502ded6237798084d64cb50b5284c2931a5f039e`。
- EXE SHA-256：`da5ce1e6edf5b43873c02871b40de1d1ff70fb4ac2d220f240131ce85dcdc550`。
- 包含 test-evidence、使用说明和第三方运行时；没有模型、OpenCode 程序或用户账户凭证。

## N5 — 版本与备份

代码提交 `a34d5c9519400f7fb2da6cad0623b787acad3436`，分支 `feature/native-opencode`。
`node tools/backup-source.mjs HEAD` 退出 0；代码恢复点目录：
`../backups/Lumen-source-a34d5c951940-2026-11-30T06-49-58-043Z`。

- Git bundle SHA-256 `a1b66b83c72e2577522b9de1e77b683a5754c93f441af72a4fbfabe5da680c96`。
- 源码 ZIP SHA-256 `d0e7e8925e7420ca9d63f409811589baec468d7067e0e59c8d2f410b13f50466`。
- `../../work/verify-native-opencode-backup.ps1` 校验两份哈希，恢复新镜像到
  `../../work/native-opencode-source-restore.git`，`git fsck --full --strict` 退出 0，
  分支提交与稳定标签均匹配。报告 `../../work/native-opencode-backup-verification.json`。
- 稳定标签 `iced-v0.8.1` 仍为 `a0b15efe5b1ae86e584fa762beb252d87bb86067`；
  本轮实测旧 0.8.1 EXE SHA-256 `16edb23cd5f90d3b5c5e3e2ff03e2c097c5bc1418b0ac9cac470c6012e47272c`，
  dev.3 r5 EXE SHA-256 `7cd7d7bc0b90933506276a3ee9b56b33ba31abb80d637641e73ffcfec3a12735`，与此前记录一致。

此恢复点包含代码及当时文档（当时窗口验证仍在进行）；不包含运行时资产。最终包、最终文档备份另记。
本轮没有 GitHub 推送，也不把本地 Git bundle 当作远程备份。
最终文档提交/本地标签以 `../../work/native-opencode-final-identity.json` 为准；
该提交的独立备份与恢复结果分别见 `../../work/native-opencode-final-backup.json`、
`../../work/native-opencode-final-backup-verification.json`。用外部收尾报告避免本文自引用自身提交哈希。

---

# 历史证据 — dev.3 及之前版本（本轮不重复声称这些旧结果）

## R1 — 环境、基线和构建（2026-11-30）

分支 `feature/rich-preview-fonts`，基线 `ffa2d04917a6ecb7df54795667aa47d3d2fb3206`，
开发版本 `0.9.0-dev.3`。Windows x64 / PowerShell；本轮不推送 GitHub。
所有下列路径相对仓库根目录；日志/包位于仓库外。环境：

```powershell
$env:RUSTUP_TOOLCHAIN='stable'
$env:CARGO_TARGET_DIR=(Resolve-Path native/target).Path
$env:TEMP=(Resolve-Path ../../work/workspace-test-temp).Path
$env:TMP=$env:TEMP
$env:CARGO_INCREMENTAL='0'
cargo build --workspace --release --locked --offline -j 4
```

`../../work/rich-preview-build1.log`、`rich-preview-build2.log` 均退出 0。
`rich-preview-tests1.log` 为初轮 Rust 测试（不是最终完整验收）；
`rich-preview-clippy1.log` 为全目标 Clippy `-D warnings` 退出 0。
`node tools/check-architecture.mjs` 通过四包边界检查。
首次单独架构命令漏设 stable，触发 `.rustup/tmp` 拒绝访问；补上环境后通过。

## R2 — 真实 OpenCode API 与负面结果

本机 `@opencode/cli` 2.4.3；读取官方 `https://opencode.ai/docs/api` 及
本地 `/openapi.json` 核对真实路由。本轮不升级程序，不调用模型。
服务运行在独立 `../../work/opencode-preview-test/{data,cache,config,state}`，
通过对应 `XDG_*` 环境隔离。仅测试服务导入 `examples/opencode-preview.md` 样例。
初次 `--version` 使用宿主目录写日志被拒绝；使用独立 XDG 目录后正常。
初始服务连接返回 EACCES，申请网络权限后旧服务连接超时；在获准权限下重新启动到
`127.0.0.1:41964` 后可访问。服务启动日志含临时认证信息，不入库、不入包、不作为交接内容。

API 列表实际返回 `data`，已修正原先仅接受 `items` 的适配；消息请求明确
`order=desc&type=assistant&limit=10`，避免取到最旧一页。只读助手 text，排除 reasoning/tool。
仅助手的孤立导入没有生成消息；包装为 info 返回 400；补齐前置 user 消息后导入成功。
隔离样例会话 `ses_lumenpreview_withuser`，`rich-preview-live-api.log`：
`cargo test --offline --locked -p lumen-platform live_v2_read_only_preview -- --ignored --nocapture`
通过 1 项，退出 0，完整正文与示例逐字匹配。没有向真实会话发送消息。

r1 在 release 构建完成前被组装，EXE 仍为旧版哈希；已明确排除，禁止交付。
说明见 `../../work/rich-preview-candidate-r1-invalid.md`。重新组装的 r2 用于初轮窗口检查。
`rich-preview-gui-2/83-chinese-font.png` 已检查：标题公式、楷体中文与表格正常。
其 `84-opencode-preview.png` 截图过早，出现 GPU 上传前的空白；验收增加下一帧等待，
由 build2 和新目录 r3 重跑。不能把数据 ready 断言当作画面已显示。

`rich-preview-gui-2/result.json` 初轮为 136 检查通过；r3 对应的首轮
`rich-preview-gui-3/result.json` 131 检查后在 stage 196 超时，外层 smoke 退出 1
（GUI 自身退出码 0 不能当通过）。失败窗格 id=9 / PID=49156，PTY 和最终网格显示
收到的是 `xit` 而非自动写入的 `exit`，Shell 报 CommandNotFound 后保持存活。
没有跳过或放宽关闭断言；保留完整失败记录，停止并发运行 GUI 回归后对同一 r3 二进制
使用 `rich-preview-gui-4` 单独重跑。首字符丢失的根因尚未定位，不能宣称已修复。
`rich-preview-gui-3/84-opencode-preview.png` 延后截图已确认真实 API 回复可见，含
标题公式、中文字体、行内分式、表格、积分及原样代码；左侧 Neovim 仍正常。

`rich-preview-smoke4.log`：第二次 r3 复测没有完成报告，Iced/wgpu 创建
`iced_wgpu.offscreen.source_texture` 时因 `Dimension X is zero` 崩溃，外层退出 1。
用户确认测试期间发生过最小化/显示桌面；与零尺寸截图一致。已在自测截图入口检查窗口尺寸，
遇到零尺寸时报告验收错误而不是直接调用 GPU。`rich-preview-build3.log` 构建退出 0；
新候选为 `../Lumen-Iced-0.9.0-dev.3-windows-x64-r4/`，证据使用 `rich-preview-gui-5/`。
此为截图验收路径保护，不是对正常媒体绘制算法的变更。

## R3 — 批量终端首字符丢失：复现和修复

`rich-preview-gui-5/result.json` 同样在 stage 196 超时：131 检查，外层退出 1，
窗格 9 / PID 63516 仍收到 `xit`。没有最小化截图异常，不能归因于用户操作。
独立新增 `real_shell_startup_input_stress`，一次启动 12 个 Shell；
`rich-preview-startup1.log` 第 0 轮即失败，退出 101。测试专用的
`rich-preview-startup1/0/pty-input-43668.jsonl` 记录实际写入完整 `exit\r`，
同时 PTY 输出仅有 `xit`；字节未在 Lumen 写入队列中截断。

检查实际依赖 portable-pty 0.9.0：启动启用了 INHERIT_CURSOR。
ConPTY 初始 DSR/DA 查询原来等 UI Tick 回应，批量 spawn 会阻塞该线程。
上游 [VtIo](https://github.com/microsoft/terminal/blob/main/src/host/VtIo.cpp) 的等待预算为 1 秒；
[InputStateMachineEngine](https://github.com/microsoft/terminal/blob/main/src/terminal/parser/InputStateMachineEngine.cpp)
在捕获标志清除后会把 CPR 当作 F3。该路径解释迟到回复触发 PSReadLine 消耗首字符的现象。

Windows 适配层现在只识别新空终端开头的完整 DSR/DA 握手，在后台读管道线程立即回复
`1;1` 和相同的设备属性；移除已处理的查询，避免 UI 重复回复。后续查询、未知前缀及
普通数据原样交给核心；写队列使用弱引用，避免握手持有者阻止会话关闭。
加入所有字节分割边界/只处理一次/未知前缀直通单测；仅测试模式记录输入，普通会话不记录。

`rich-preview-startup2.log` 初步修复连续 5 轮、60 个真实终端首命令及清理通过，退出 0。
最终弱引用实现已由完整 verify 再跑相同压力回归，通过 5 轮（R4）。`rich-preview-build4.log` 退出 0。
新候选 `../Lumen-Iced-0.9.0-dev.3-windows-x64-r5/`，最终证据 `rich-preview-gui-6/`；
r1–r4 均非最终交付，保留为失败/阶段记录。

## R4 — 最终 r5 窗口验收

`../../work/rich-preview-smoke6.log` / `rich-preview-gui-6/result.json`：136 项通过，
failure=null，进程与外层 smoke 均退出 0；12 终端清理断言未降低。
GUI 退出延迟：split 77 ms、media-pane 47 ms，均低于 750 ms 预算。
`84-opencode-preview.png` 人工查看确认标题公式、楷体中文、行内分式、表格、积分、
原样代码与左侧 Neovim 同屏显示；左侧正文/行号正常。`83-chinese-font.png` 为字体切换证据。

- 最终 EXE SHA-256：`7cd7d7bc0b90933506276a3ee9b56b33ba31abb80d637641e73ffcfec3a12735`。
- 构建源码指纹：`26ffd5fd46e5b4e752fd34119816d6b96ad5cad5e05f8da3c5173ac3675665b8`。
- 架构检查 `rich-preview-architecture.log` 退出 0。
- `rich-preview-preserved.json` 确认旧 0.8.1 EXE 和 dev.2 r4 ZIP 哈希与原记录一致。
- `rich-preview-verify6.log` / `verification.json`：104 项 Rust 测试、Clippy、完整
  Lua/LazyVim、媒体/布局/行高/退出及 OpenCode companion 均通过，verify 退出 0。
  `startup-stress.log` 为最终实现 5 轮、60 Shell 检查；`opencode-companion.log`
  为真实只读 API 的 1 项忽略测试显式运行通过。`opencodeTui=false`，未执行全 TUI 交互探针。
- `exit-latency.json` 真实 ConPTY：split 49.34 ms、float 49.16 ms、last 32.55 ms。
- 封包、Git 检查点和备份的实际结果见 R5。
- 验收使用内部事件、真实 PTY、实际只读 API 和 GPU 截图；不等于物理键鼠/IME、
  真实模型流式或 OpenCode 全流程输入测试。零尺寸截图保护已编译，未故意最小化重测分支。

## R5 — 发行物、Git 和本地备份

最终目录 `../Lumen-Iced-0.9.0-dev.3-windows-x64-r5/`，完整解压/保留目录后运行
`Lumen-Iced.exe`。`rich-preview-seal.log`：seal 退出 0，生成独立 ZIP 和 `.sha256`。
ZIP SHA-256：`15f5e70aca77d6ce68548132d3f5a8533a1c8089eb1a6e8a7c3f48dda4c2f999`。
`rich-preview-gui-6/archive-verification.json`：逐文件核验 8,688 项、extraFiles=0，退出 0。
测试证据随运行包保存在 `test-evidence/`；API 服务临时认证、原始 PTY 输入日志不入包。

关键命令（在 R1 环境下；smoke 使用新证据目录，seal 不能重复覆盖）：

```powershell
node platforms/windows/smoke.mjs ../Lumen-Iced-0.9.0-dev.3-windows-x64-r5/Lumen-Iced.exe ../Lumen-Iced-0.9.0-dev.3-windows-x64-r5 ../../work/rich-preview-gui-6
node platforms/windows/verify.mjs ../Lumen-Iced-0.9.0-dev.3-windows-x64-r5/Lumen-Iced.exe ../Lumen-Iced-0.9.0-dev.3-windows-x64-r5 ../../work/rich-preview-gui-6
node platforms/windows/seal.mjs ../Lumen-Iced-0.9.0-dev.3-windows-x64-r5 ../../work/rich-preview-gui-6
```

前两条命令本轮设置了独立 XDG 目录、`LUMEN_OPENCODE_SERVER=http://127.0.0.1:41964`、
`LUMEN_OPENCODE_TEST_SESSION=ses_lumenpreview_withuser`，认证仅由测试进程环境传入。
重新运行必须先建立独立测试服务并导入示例，不能假设该临时服务仍在线，也不能写真实会话。

代码提交 `1f20edf62314f298231cf0b7ea3475482ce6d7c5`，分支 `feature/rich-preview-fonts`。
`node tools/backup-source.mjs HEAD` 退出 0，备份目录：
`../backups/Lumen-source-1f20edf62314-2026-11-30T03-28-13-133Z/`。

- `source.zip` SHA-256：`70730178316cb22a4675cb9fd62204f4c6e573252c4e8ef7a1dc8f75f38c34cc`。
- `lumen-terminal.bundle` SHA-256：`d23939e934a0d4feaa7f3fd2e01b39144a88f8ee726317c1f75afccdcb3d6cfa`。
- `../../work/verify-rich-preview-backup.ps1` 校验备份哈希，从 bundle 新克隆到
  `../../work/rich-preview-source-restore1.git`，执行 `git fsck --full --strict`，退出 0；
  恢复的开发分支与代码提交相同，`iced-v0.8.1` 仍指向 `a0b15efe5b1ae86e584fa762beb252d87bb86067`。
  报告：`../../work/rich-preview-backup1-verification.json`。

这份备份覆盖代码检查点及完整 Git 引用，不含后续的证据文档提交或运行时二进制。
最终文档提交的独立全量备份/恢复结果以 `../../work/rich-preview-backup-final-verification.json`
为准。运行包单独保存在上述目录和 ZIP；本轮未推送分支、未上传发行物，也没有修改 main 或稳定标签。

以下为历史证据，本轮结果以上方 R 编号为准。

# 历史：Windows 显示与操作修复

## W1 — 2026-11-16 本轮代码与环境

分支 `fix/windows-editor-interaction`，main 基线 `6f9a1e6`，版本 `0.9.0-dev.2`。
代码提交 `051dde4c289fa39b91467704b8a7486d717db946`；本轮未推送远端。
Windows x64，PowerShell，实际工具链 cargo/rustc stable 1.91.1。
下文路径相对本仓库根目录。

```powershell
$env:RUSTUP_TOOLCHAIN='stable'
$env:CARGO_TARGET_DIR=(Resolve-Path native/target).Path
$env:TEMP=(Resolve-Path ../../work/workspace-test-temp).Path
$env:TMP=$env:TEMP
cargo test --workspace --locked --offline -j 4
cargo build --workspace --release --locked --offline -j 4
node tools/check-architecture.mjs
```

- `../../work/editor-interaction-tests4.log`：100 个 Rust 测试通过，退出 0。
- `../../work/editor-interaction-build3.log`：最终 release 构建退出 0。
- 架构检查退出 0。旧 0.8.1 EXE SHA-256 仍为
  `16edb23cd5f90d3b5c5e3e2ff03e2c097c5bc1418b0ac9cac470c6012e47272c`。
- 实际读取参考项目 `C:/Users/DengYongjie/Documents/Codex/2026-10-10/zai/outputs/VimCanvas/`
  的显示设置、CSS、Neovim mouse 设置，未修改该项目。

## W2 — 失败与修复过程

- 未设置 stable 时，rustup 尝试下载固定工具链并在 `.rustup/tmp` 写入失败；
  使用现有同版本 stable 后恢复。初始编译暴露 scale_factor 返回类型以及测试 App 字段缺失，已修复。
- `editor-interaction-tests2.log` 的 Yazi 配置原子发布测试在 sandbox TEMP 返回拒绝访问；
  改为上述专用 TEMP/TMP 后同一测试通过，未屏蔽测试。
- `../../work/editor-interaction-gui-1/result.json`：33 项通过后，侧栏关闭时额外开启行号，
  公式位置比预期右移 4 列。改为只在初始文档/FileType 时设置，不在 BufEnter 时强制重置。
- 第一轮 130% 截图有细网格缝隙；背景 Quad 改为像素吸附，最终截图已逐张检查。
- `../../work/editor-interaction-gui-2/result.json`：133 项通过，failure=null，退出 0。
  r3 同样通过 133 项窗口检查，但后续 verify 在旧 GIF Space 暂停断言失败。
  `../../work/editor-interaction-verify.log` 记录失败。新预期是 GIF 用 P 暂停、Space 留给 leader，
  更新断言后该 Neovim 测试通过，并额外实际执行 GIF 中的 leader 序列。
  最后将 Markdown 标题/表格限定于 markdown 文件类型，避免覆盖 Python 等源码注释。

## W3 — 最终 Windows 验收

最终包：`../Lumen-Iced-0.9.0-dev.2-windows-x64-r4/`，封包前清单 8584 项。
EXE SHA-256：`e167fc2390d3d54fe20752cee0a8cc8224026e8097c76d4bcc20f76a4456d832`。
来源指纹：`73d2b7ec3c731aca8eeb9a7cc16c111655282dce0d0f8e2cc4e25fd44486de17`。
GUI 证据目录 `../../work/editor-interaction-gui-4/`。
`result.json`：133 项检查通过，failure=null，exitStatus=0。
`verification.json`：100 Rust 测试、Clippy、Lua/LazyVim、公式、图片、PDF、退出检查通过。
`display-regression.log`：PNG/PDF/GIF 操作、leader、关闭返回正文、行号恢复、侧栏不改行号、
Markdown 表格/标题解析通过。`tests/neovim/nvim_pdf.lua` 额外验证 GIF 的实际 leader 序列。
已查看最终包的 `80-markdown-native.png`；r3 相同二进制的 `81-markdown-zoom.png`、
`82-display-settings.png` 也已检查，确认像素吸附消除了网格缝隙。
`mouse-click.json` 验证实际 Neovim 接受鼠标协议后，目标行为第 10 行、第 5 字节列且行号启用。
物理键鼠和 IME 未验证；computer-use guidance 禁止自动化终端应用，采用内部事件、真实 PTY 与 wgpu 截图。
本轮未执行 Linux/macOS 测试；完整 Markdown 嵌套/HTML 并非当前支持范围。

最终执行命令（均退出 0）：

```powershell
node platforms/windows/smoke.mjs ../Lumen-Iced-0.9.0-dev.2-windows-x64-r4/Lumen-Iced.exe ../Lumen-Iced-0.9.0-dev.2-windows-x64-r4 ../../work/editor-interaction-gui-4
node platforms/windows/verify.mjs ../Lumen-Iced-0.9.0-dev.2-windows-x64-r4/Lumen-Iced.exe ../Lumen-Iced-0.9.0-dev.2-windows-x64-r4 ../../work/editor-interaction-gui-4
```

完整外层日志为 `../../work/editor-interaction-smoke4.log`、`editor-interaction-verify4.log`。

## W4 — 封包与本地备份

`node platforms/windows/seal.mjs ../Lumen-Iced-0.9.0-dev.2-windows-x64-r4 ../../work/editor-interaction-gui-4`
已生成带测试证据的 ZIP；记录见 `../../work/editor-interaction-seal.log`。
ZIP 为 `../Lumen-Iced-0.9.0-dev.2-windows-x64-r4.zip`，94871212 字节，SHA-256：
`b4c253b1fc304b28bed07ee27e3223bbde8a9e6cfcc4770c18cca6c7d49114b6`。

`../../work/verify-editor-archive.ps1` 对 ZIP 内清单逐文件重新计算 SHA-256：
8682 项全部匹配，无额外文件，退出 0。报告 `../../work/editor-interaction-gui-4/archive-verification.json`。
首次核验脚本退出 1，因为 Windows ZIP 使用反斜杠而清单使用斜杠；核验脚本规范化分隔符后通过，
没有修改 ZIP 或跳过文件。该脚本及报告在工作目录，未收入源码 Git。

代码备份 `../../work/editor-interaction-code.bundle` 包含全部本地 Git 引用和代码提交 `051dde4`，
不含随后更新的五份根文档。bundle SHA-256：
`346e9e08bc73dcef280e9b188bbdae6b6e359d1581a053de4f81db0b2f22f9f5`。
已用 `git clone --mirror` 恢复到 `../../work/editor-interaction-restore.git`，
`git fsck --full --strict` 退出 0；恢复分支提交精确等于 W1 的完整提交值。
源代码备份不包含运行时；完整运行时在上述 ZIP。本轮未推送 GitHub、未移动 main 或稳定标签。

以下为历史证据；旧测试结果不代表本轮重跑。

# 历史：共享 workspace 重构

日期：2026-11-02，Windows x64 / PowerShell。路径相对于实际仓库根目录。
本轮不重用历史 129/93 作为新代码测试结果；本轮结果如下。

## E1 — 基线与导入来源

- 起点 `windows-0.8.1`：`c2f41ba857760275aab45c6006bc48031b7b7e50`。
- 原测试版本 `iced-v0.8.1`：`a0b15efe5b1ae86e584fa762beb252d87bb86067`。
- Linux 适配来源：`94e28369c5f63d67c2d2d75aa54665433ac21538`。
- 初始工作区干净。随后创建 `refactor/shared-platform-workspace`；未移动 main/旧标签。
- `docs/history/LINUX_0.7.7_STATUS.md` 是旧分支状态副本，其链接和测试数是历史记录。

## E2 — 环境与真实失败

- 本机已安装 `stable` 的实际版本为 rustc/cargo 1.91.1。项目固定同版本工具链名称；
  本机精确名称未安装，所以使用 `RUSTUP_TOOLCHAIN=stable` 复用现有相同版本。
- 首次 `cargo check --workspace --all-targets --offline -j 4` 退出 101：
  缺 `clipboard_wayland` 索引。授权网络后完成依赖解析，新锁文件保留既有版本并增加
  Linux X11/Wayland 依赖。日志 `../../work/workspace-check-initial.log`、`workspace-check.log`。
- 拆包过程编译暴露缺失直接依赖与 Iced Bytes 转换问题；已修复，失败日志保留于
  `../../work/workspace-check.log`、`workspace-check-2.log`。
- 首次完整单测中 Yazi 原子配置发布在系统分配的 sandbox 临时目录返回拒绝访问。
  记录 `../../work/workspace-tests.log`、`workspace-yazi-test.log`。改为仓库外的工作区
  专用 TEMP/TMP 后同一测试通过；没有放宽宿主权限或屏蔽失败。
- `rust-toolchain.toml` 触发本机下载精确工具链名称时 `.rustup/tmp` 写入拒绝，未安装新工具链。
- `wsl.exe --list --quiet` 退出 1，`Wsl/E_ACCESSDENIED`；无本次 WSL 构建/GUI结果。
- WindowsApps 的 `python.exe --version` 别名不可运行；随后用 `uv python find --no-python-downloads`
  找到本机 CPython 3.14，`ast.parse` 检查两个 Linux Python 脚本通过（退出 0，
  `../../work/workspace-linux-python-syntax.log`）。没有在 Linux 运行它们。

## E3 — Windows workspace 检查

从根目录运行，使用已有 `native/target` 编译缓存（仅本机 CARGO_TARGET_DIR 覆盖，
新克隆默认仍是根 target）：

```powershell
$env:RUSTUP_TOOLCHAIN='stable'
$env:CARGO_TARGET_DIR=(Resolve-Path native/target).Path
$env:TEMP=(Resolve-Path ../../work/workspace-test-temp).Path
$env:TMP=$env:TEMP
cargo check --workspace --all-targets --offline -j 4
cargo test --workspace --locked --offline -j 4
cargo clippy --workspace --all-targets --locked --offline -j 4 -- -D warnings
cargo build --workspace --release --locked --offline -j 4
node tools/check-architecture.mjs
```

- check 退出 0：`../../work/workspace-check-3.log`。
- **98 项 Rust 测试通过，0 失败**，退出 0：`../../work/workspace-tests-final.log`。
  3 项需要显式运行时的 Windows 测试仍为 ignored，不算已通过。
- Clippy 退出 0：`../../work/workspace-clippy.log`。
- release 构建退出 0：`../../work/workspace-release-build.log`。
- 结构检查退出 0：四个 workspace 成员，单向项目依赖，核心无 GUI/GPU，活动 Rust 无旧版引用。
- tools/Windows/Linux 的 `.mjs` 经 `node --check`，退出 0；这只是语法检查，不是 Linux 运行验收。
- 对三个目标分别运行 `cargo tree --locked --target TARGET -p lumen-iced -e normal`，
  均退出 0。三个解析图都使用同一组四个 Lumen 包；下表为抽查的后端 crate 实际存在性
  （`../../work/workspace-target-graphs.json`），仅证明 Cargo 选择，不是跨平台编译结果。

| Cargo target | windows | x11rb | wayland-client | objc2 |
| --- | --- | --- | --- | --- |
| x86_64-pc-windows-msvc | 是 | 否 | 否 | 否 |
| x86_64-unknown-linux-gnu | 否 | 是 | 是 | 否 |
| aarch64-apple-darwin | 否 | 否 | 否 | 是 |

## E4 — Windows 开发包

组包命令退出 0，日志 `../../work/workspace-package.log`：

```powershell
node platforms/windows/package.mjs ../Lumen-Iced-0.8.1-windows-x64 ../../work/shared-workspace-runtime-1 native/target/release/lumen-iced.exe ../../work/iced03-plugins
```

新包目录 `../../work/shared-workspace-runtime-1`，包含 8,582 个清单文件。
程序 SHA-256：`bc33ba93c5ac8f61f322dfec0d6f51c399f6b69e18c006a9a6acdcccaf3bf41b`。
这是第一轮开发验收目录，不是发行版。其 GUI 回归未全部通过，见 E5。

## E5 — Windows 实际 GUI 回归

- 第一轮 `platforms/windows/smoke.mjs` 的包装器退出 1：88 项通过后第 65 阶段超时，
  `../../work/shared-workspace-gui-1/result.json`、`../../work/workspace-gui.log`。
  该阶段直接用 Neovim 打开 PNG；PTY 记录已经出现该资产与坐标，首次截图还没有红色像素。
  原检查一直读取同一张截图。改为在拿到 overlay 之后，等待实际呈现帧、限时重新取样；
  保留 35 秒失败期限、原图像阈值和其他业务检查。
- 改后 `cargo fmt --all --check` 和结构检查均退出 0，记录在
  `../../work/workspace-fmt-final.log`、`../../work/workspace-architecture-final.log`。
  重建 release 和用 E4 命令组装到新目录 `../../work/shared-workspace-runtime-2`，
  两者退出 0；清单 8,582 个文件，见 `../../work/workspace-{build,package}-final.log`。
- 第二个 EXE SHA-256：`3b05f9ac1b59c5ebee8d2c66bb984c72dc8286b3439b000e882ca514fbfed271`；
  清单源码指纹：`034418ff6294b7531adca9c387a0cc1639e6b84c2bfd3d0cf3113abbd703a6c1`。
- 该程序第二轮回归：`smoke.mjs` 退出 0，129 项真实 PTY + Iced/wgpu GUI 检查全部通过；
  `verify.mjs` 退出 0，98 项 Rust 测试、Clippy、Lua 和隔离 LazyVim 通过；
  分屏、浮窗、最后窗格的三个显式 ConPTY 退出样本分别为 77.19、82.29、44.13 ms。
  对应 `../../work/shared-workspace-gui-2/{result,verification,exit-latency}.json`。
  逐文件复核该包的 8,582 项 SHA-256 通过（`../../work/workspace-runtime-files.json`）。
  未执行可选 OpenCode 探针、OS 粘贴板、硬件键盘或中文 IME 人工测试。

## E6 — Git 和恢复

- 代码提交 `afb8032c49aff750c247509ded43227f8ad86141`，已推到私有仓库
  `Y-Deng/lumen-terminal` 的 `refactor/shared-platform-workspace`，用 `git ls-remote` 回读一致。
  此时远端 `main` 仍为 `b2717312a0a0694cf48ed3e21f3dec5c8ea2464b`，
  `iced-v0.8.1^{}` 仍为 E1 的旧稳定提交。
- 以 `node tools/backup-source.mjs HEAD` 备份此代码提交。新目录
  `../backups/Lumen-source-afb8032c49af-2026-11-02T06-03-49-736Z/` 中：
  源码 ZIP SHA-256 `a72086d01c9e3e371d325626323f74cc3a9ba74b4d8dcc7acaa7109e672ef532`，
  全引用 bundle SHA-256 `c1ec9ebca20ca291dc2bc56edf7cee5679af776ab7a94e2098c30a5f91faf93a`。
- 重新核对两个散列；从 bundle 独立克隆开发分支，恢复出的 commit/tree 一致、工作树干净；
  其源码指纹与 E5 包清单一致，ZIP 文件数与跟踪的 339 个文件一致。另以 `git clone --mirror`
  恢复全部 33 个引用并逐个比较，`git fsck --full --strict` 退出 0。
  机器记录：备份目录内的 `backup.json`、`restore.json`，另见 `../../work/workspace-restore.json`。
  本次备份为源码和 Git 历史，不含第三方 runtime 或新二进制。
- 旧 Windows 0.8.1 ZIP / EXE 的 SHA-256 分别为
  `8e19d40f89d1da9d1bb07e4a8b8ca7f9ed9d8e69128536fd5238414e13c4a8ca`、
  `16edb23cd5f90d3b5c5e3e2ff03e2c097c5bc1418b0ac9cac470c6012e47272c`；
  实际路径在 `../../work/workspace-stable-files.json`。
- 私有仓库的 Actions 状态无法在本会话核验：`gh run list` 退出 1 / HTTP 404
  （`../../work/workspace-ci-readback.log`），GitHub 集成查询 commit status 返回 403。
  三端 workflow 已提交；不据此报告 Linux/macOS 编译或 GUI 通过。

## E7 — 新克隆下的 Windows 运行时边界

- 回归复现：将上述提交的真实 Shell 测试程序单独复制到没有 DLL 的目录，明确传入完整运行时，
  旧实现仍从测试程序旁找 ConPTY，15 秒等不到 PowerShell，测试退出 101；
  `../../work/workspace-detached-before.log`。旧缓存中的 `target/debug/deps/conpty`
  使常规开发机验证看不出这一问题。
- 修复提交 `e3504c451528834ce8f69e450057b9791f14d88d`：通过所选运行时的绝对
  路径加载并固定 ConPTY；缺文件或已加载不同模块时仍报错，不回退到系统 DLL。
  原来为 Windows 在构建目录复制 DLL 的 `native/build.rs` 已移除；
  `native/` 不再有任何跟踪的文件。Linux 的 Poppler 分页和旋转 PDF 用例也已接回
  Linux 目标（本机未执行）。最新协议说明位于 [docs/PROTOCOL_V3.md](docs/PROTOCOL_V3.md)。
- 使用相同完整运行时，同样把新编译的 `lumen-iced` Rust 测试程序独立放置（没有同目录 DLL），
  重跑 `real_shell_exit_latency --ignored --nocapture`，退出 0：分屏 87.77 ms、
  浮窗 60.16 ms、最后窗格 66.06 ms，见 `../../work/workspace-detached-after.log`。
- 此提交 Windows all-targets check、fmt、依赖边界检查、release 构建通过；
  `../../work/workspace-detached-{check,build}.log`。新建开发测试包
  `../../work/shared-workspace-runtime-3`，清单 8,582 项，EXE SHA-256
  `eeb1f9c3de64f3c5e67a29aaef85c827af38d4870cc579ce45a69ffdbdaa4a3b`，
  源码指纹 `fa5aa3459fcb941744dffe4402bab8d62ceb6697a5a01376a631616bd673be56`。
  对应分支已推送并用 `ls-remote` 核对（`../../work/workspace-remote-code.txt`）。
- 独立读取最终开发包的每个清单条目并重新计算 SHA-256：8,582 项全部一致，
  除清单本身无额外文件；独立测试目录只有与包内字节相同的 EXE。
  机器记录：`../../work/workspace-detached-runtime-files.json`。

最终图形复验的执行方式（EXE 单独存在；完整运行时来自 E7 的组包）：

```powershell
$exe=(Resolve-Path ../../work/shared-workspace-external-exe/Lumen-Iced.exe).Path
$runtime=(Resolve-Path ../../work/shared-workspace-runtime-3).Path
$evidence='../../work/shared-workspace-gui-3'  # 复跑应选新目录
node platforms/windows/smoke.mjs $exe $runtime $evidence
node platforms/windows/verify.mjs $exe $runtime $evidence
```

最终两个命令均退出 **0**。129/129 项实际窗口检查通过，最后退出时窗格数为 0。
98 项 Rust 测试、Clippy、Lua、隔离 LazyVim 检查通过；显式 Shell 退出计时为
分屏 60.15 ms、浮窗 60.37 ms、最后窗格 38.56 ms。GUI 使用实际 ConPTY、Neovim
和 wgpu，加内部输入事件。覆盖普通/禅模式/分屏公式、PNG/JPEG、Yazi、Kitty/SIXEL、
GIF 动画、PDF 翻页、浮窗和退出清理。未运行可选 OpenCode 探针或物理键盘/IME 测试。
生成的 `result.json`、`verification.json`、`verification.log`、`exit-latency.json`
在上述 evidence 目录；包括修复后直接显示红色 PNG 的 `22-neovim-direct-png.png`。

## E8 — 如何核对最终交付

最终四文档以独立提交跟在 E7 的代码提交之后。在本机使用
`../../work/workspace-final-restore.json` 定位最终文档与代码的 bundle、源码 ZIP、
重建出的 ZIP 比对、所有引用的严格 fsck 及恢复目录；
`../../work/workspace-remote-final.txt` 记录远端分支和旧稳定引用的回读。
这两个记录都在 Git 仓库外，以免把最终提交的哈希写进它自身。

## E9 — 主线 PR 的目标系统验证

[PR #2](https://github.com/Y-Deng/lumen-terminal/pull/2) 对比 `main` 和共享工作区分支。
提交 `d8696e6` 仅更新开发入口和验证说明，当时复核源码指纹与 E7 的 Windows 验收记录一致。
Windows 0.8.1 的远端维护分支、标签对象、标签指向的提交和本地 ZIP/EXE 散列均与 E1/E6 相符。

该 PR [首轮 CI](https://github.com/Y-Deng/lumen-terminal/actions/runs/41404589631)
在 macOS 26 arm64 和 Ubuntu 24.04 x86_64 上均通过全目标编译检查，
分别通过 96 项和 100 项 Rust 测试。两端的 Clippy 均因 `let_unit_value` 退出 101。
Unix 适配层现以零大小的类型表示已设置的进程限制，
Windows 仍持有原有 Job Object 句柄。后续运行和分平台结果可查
[PR 检查记录](https://github.com/Y-Deng/lumen-terminal/pull/2/checks)。
