# EVIDENCE — Alt+F 修复（A 系列）

2026-11-30，Windows x64，Rust stable 1.91.1；本轮从 dev.6 的 f6cafd9 开始。
路径相对本仓库根目录。下方 Q 系列为 dev.6 历史结果，本轮未据此宣称新程序通过。

## A1 — 定位与回归

- App::key 的 application_keys/locked 分支使 Alt+F 被转发给 Lcode；ToggleFloats 未清除 zoom，
  而 view 优先展示 zoom 窗格。修复位于 apps/lumen-desktop/src/app.rs。
- 新增两项测试，修复前命令 cargo test --locked --offline -p lumen-iced alt_f_ -j4 退出 101，
  两项失败；日志 ../../work/altf-before.log。分别暴露最大化残留和窗格按键模式残留。
- 首次修复构建因 GUI 测试读取 App 私有成员而编译失败（退出 101，../../work/altf-after.log）；
  改用现有公开工作区状态，未扩大生产 API。
- 最终同一测试命令退出 0，2 pass/0 fail；../../work/altf-after-final.log。
  包含 Shell/应用/透传组合、最大化、仅剩浮窗、关闭框、设置、Ctrl/Logo 修饰键、Ctrl+P 交接。
- Cargo.lock 仅四个工作区包由 dev.6 更新为 dev.7；第三方依赖未变。

## A2 — 构建和运行

- cargo build --workspace --release --offline --locked -j4 退出 0，../../work/altf-build.log。
- node platforms/windows/lcode-smoke.mjs ../Lumen-Iced-0.9.0-dev.7-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.9.0-dev.7-windows-x64 ../../work/altf-lcode
  退出 0，20 项通过，failure=null；包含真实 OpenCode TUI/ConPTY/wgpu，使用本地假模型和内部按键事件。
- 已查看 ../../work/altf-lcode/lcode-altf-hidden.png：浮窗收起，Shell 露出；lcode-altf-restored.png：同一 PID 的 Lcode
  恢复，公式、表格、图片仍显示。测试还验证 Ctrl+P 菜单、缩放、滚动及退出清理；不是物理键盘验收。
- ../../work/altf-adapter/result.json：真实 OpenTUI 组件 70 pass/0 fail、限定类型检查通过；工具进程
  SHA256 a721ece73ddc82319437af6eb8dd5f95d1744e21af5aafac1fe4b744db72e247。
- ../../work/altf-corpus/result.json：最终 helper 的 36/36 公式语料通过（重新运行，未沿用旧 helper 的结果）。
- ../../work/altf-regression/result.json：134 项既有 GUI 回归通过，failure=null，退出 0。
  最终 EXE SHA256 31da7d3c306192976f5cfc24e9c9f76d8d7d24268c9d3ece7aab813a9e410360。
- platforms/windows/verify.mjs 退出 0：120 项 Rust、Clippy、60 次真实 Shell 启动/首次输入/清理、Lua/LazyVim 验证通过。
  ../../work/altf-regression/verification.json、verification.log 和 ../../work/altf-verify.log 记录完整结果。
  opencodePane=true、20 项 Lcode 检查、70 次适配器测试、36 组公式；旧 Companion/Native 模式未执行。
- exit-latency.json：Shell split 82.5806 ms、float 65.4239 ms、last 71.6552 ms；Lcode /exit 1739 ms（含采样等待）。
  这些数值不是 Alt+F 响应延迟基准；Alt+F 是同步切换可见性，不等待子进程结束。
- 最终源码指纹 de85bed29eef616ce9653f4850d743dc0564d52fa804dcc3013c4bd9657940e9；上游 OpenCode 及适配器源码本轮未改动。

## A3 — 发行物和旧版

- ../../work/altf-preserved.json 核对 dev.6 标签、EXE 和 ZIP 与上一轮 final-identity 相同，0.8.1 标签未变。
- platforms/windows/package.mjs 和 seal.mjs 均退出 0，记录 ../../work/altf-package.log、altf-seal.log。
- 新目录 ../Lumen-Iced-0.9.0-dev.7-windows-x64，启动文件 Lumen-Iced.exe（SHA256 见 A2）。
- ZIP ../Lumen-Iced-0.9.0-dev.7-windows-x64.zip，227005791 字节；SHA256
  d9b4f5269c2798cdb6bb5a21992c576aea22c2a76d100fefc79af4973e00a5ff，同名 .sha256 文件记录相同值。
- ../../work/verify-editor-archive.ps1 退出 0，9466 个载荷文件逐项哈希相同，额外文件 0；
  报告 ../../work/altf-archive-verification.json。包内 test-evidence 包含最终验证、GUI 截图和本轮失败/修复测试日志。

## A4 — 源码版本和备份

- 代码提交 819dee901a0a6b48cc57afb7883dc5de7d11c9af，源码树 6eb50d32c76a685a70add6f8d17233d073bb2797，分支 feature/pane-opencode-tui。
- node tools/backup-source.mjs HEAD 退出 0；源码 ZIP 与全引用 Git bundle 备份目录
  ../backups/Lumen-source-819dee901a0a-2026-11-30T11-55-19-275Z。
- source.zip SHA256 0729555bcd133a555994e5bbf7d6d05cfeaa7b5603eb04eeae7630e2c06a5bde；
  bundle SHA256 444dda75c81f1a9624f9dcacebc37350fa79dfddcf0c5cd4b66491f7d09071b3。
- ../../work/verify-lcode-backup.ps1 独立 mirror 恢复与 git fsck --full --strict 通过，恢复分支等于上述提交，
  0.8.1 标签未变，文件哈希相同；报告 ../../work/altf-code-backup-verification.json。
- 最终文档 checkpoint/iced-v0.9.0-dev.7 标签/完整文档 bundle 的独立恢复报告与干净工作区状态，
  统一索引于 ../../work/altf-final-identity.json。实现与文档提交分开记录，文档补充不改变源指纹或运行包。
未推送 GitHub；源码 bundle 不包括运行资产。

---

# 历史记录：dev.6 清晰度与公式（本轮修改之前）

# EVIDENCE — Lcode 渲染质量（Q 系列）

日期 2026-11-30（Asia/Shanghai），本机 Windows x64，Rust stable 1.91.1，Bun 1.4.4，Iced/wgpu + ConPTY。
分支 `feature/pane-opencode-tui`；起点 `4f73cbdbe36e79409daee1f14dd9afcbc9ba48d9`（dev.5）。
本轮 GUI 实测目录为 r4；交付 r5 的全部 9284 个载荷文件与 r4 哈希一致，见 Q4。以下路径相对仓库根目录。

## Q1 — 根因、公式与栅格化

- 旧版实际运行的 30 组语料中 20 组失败，见 `../../work/lcode-quality-before.json`。
  用户截图的 `operatorname` 缺少 Typst 兼容定义；MiTeX 可转换不等于 Typst 能执行生成的排版表达式。
- 新增 `crates/lumen-media/src/latex.typ` 受信任兼容层。扩展后 36 组实际 worker 输出通过，
  `node tools/test-rich-quality.mjs native/target/release/lumen-rich.exe ../../work/lcode-quality-corpus-final`
  退出 0。`result.json` 记录各 PNG、尺寸和哈希；每张宽 2700 像素，对应逻辑宽 900。
- worker SHA256 `71ca3a8822388b11b3d7a6957e5a490fc6ac865f0517a35913180df05156fb12`；
  corpus SHA256 `e9ce99fb572cd589c2b9bdd02c27ed620de1ed5c7a6a4c81414b2ea1ccb56302`。
- 单测检查高密度图片与旧图插值放大不同、逻辑行高不变、不同中文字体改变像素、根号次数和文本空格保留。
- 200% 放大截图发现另一个问题：忽略 Kitty 源矩形，整张表格缩进裁剪后的一行。
  r3 的 `../../work/lcode-quality-zoom-final/lcode-200-percent.png` 留作修复前证据。
  修复遵循 [Kitty 源矩形说明](https://sw.kovidgoyal.net/kitty/graphics-protocol/#controlling-displayed-image-layout)。
  针对性测试 `../../work/lcode-quality-crop-tests.log`：5 个相关 core 测试、2 个 widget 测试通过，cargo 退出 0。

## Q2 — 最终 r4 的实际 Lcode 窗口

`node platforms/windows/lcode-smoke.mjs ../Lumen-Iced-0.9.0-dev.6-windows-x64-r4/Lumen-Iced.exe ../Lumen-Iced-0.9.0-dev.6-windows-x64-r4 ../../work/lcode-quality-gui-r4`
退出 0；`result.json` 18 项通过，failure=null。假模型使用独立 loopback 服务、隔离 XDG，不使用个人账户。
验证真 ConPTY/上游 OpenCode TUI/wgpu；输入由内部事件驱动，不是物理键鼠/IME 验收。

- `lcode-resolution.json`：4 个文字块宽 2970，对应 110 列，高清像素通过实际 Kitty 传输。
- `lcode-font-simsun.png`、`lcode-font-yahei.png`：已有回复更新，标题、段落、表格变换字体。
- `font-native-pixels.json`：额外比较普通 TUI 中文标题矩形 (48,32,67,16)，449 个像素改变。
- `lcode-200-percent.png` 已查看：公式放大清楚，顶部裁剪表格保持字号，不再展示缩小的完整表格。
- 分屏、浮动、PgUp/PgDn、Ctrl+P、退出清理检查通过；/exit 1739 ms 后回到同一个 Shell 并执行命令。
  该时间包含约 1 秒的检查采样门槛，不是精密性能基准。

## Q3 — 构建与回归

- `cargo build --workspace --release --offline --locked -j4` 通过；最终日志 `../../work/lcode-quality-build-crop.log`。
- `cargo clippy --workspace --all-targets --offline --locked -j4 -- -D warnings` 通过，日志 `../../work/lcode-quality-clippy-crop.log`。
- `tools/test-opencode.mjs` 在真实 OpenTUI Markdown/ImageRenderable 上重复 10 次，70 pass/0 fail；限定类型检查通过。
  `../../work/lcode-quality-adapter-final/result.json` 绑定 worker、适配器、测试文件哈希，不代表整个上游测试套件。
- `../../work/lcode-quality-regression-r4/result.json`：134 项真实窗口回归通过，退出 0，failure=null。
- `platforms/windows/verify.mjs` 最终退出 0：118 项 Rust、Clippy、60 次真实 Shell 首次输入/清理、Lua/LazyVim 检查通过。
  记录 `../../work/lcode-quality-regression-r4/verification.json`、`verification.log`、`../../work/lcode-quality-verify-final.log`。
  `exit-latency.json`：split 82.0522 ms、float 59.9832 ms、last 71.9012 ms；不是 Lcode /exit 时间。
  `opencodePane=true`、18 个窗口检查、70 次适配器测试、36 组公式；旧 Companion/Native 模式的 false 是未执行，不是失败。
- r3 的 134 项 GUI 仅为历史候选结果，不替代 r4。
- `node tools/check-architecture.mjs`（RUSTUP_TOOLCHAIN=stable）通过：四个共享包、单向依赖、核心没有 GUI 依赖。最终日志 `../../work/lcode-quality-architecture-final.log`。
  未设置该变量的一次重复检查触发受限 rustup 更新并退出 1；使用现有 stable 后退出 0。

## Q4 — 候选与负面记录

- r4 EXE SHA256 `7cad8b6172cf3baf4a828f791a4d2b8e2eb364de33fe24d691563af46049c695`。
- r4 原源指纹 `baf12678a54052e78933a5bcef61532a8fccc4a3b9431157bf0ca9fecf60e846`；
  r5/最终 verify 源指纹 `ac32722d2dfb04356bd1fb2163d42e19a09e5e6b7e6837c265db1f8f4ae57d7a`。
- 首次统一 verify 退出 1：scope 单测错误地使用不支持的 CSI 16 t，core 61 pass/1 fail。
  仅修正 `cfg(test)` 为实际 OpenTUI 使用的 CSI 14 t，正确验证启动/退出时整个文本区的像素尺寸。
  生产代码不变；后续完整 118 测试通过。`../../work/lcode-quality-verification-correction.json` 记录失误及日志命名 caveat。
- r5 首次组装误指不存在的 runtime/windows，退出 1；改为已有 0.8.1 运行时种子后退出 0。
  `../../work/lcode-quality-package-r5-final.log` 和 `../../work/lcode-quality-r4-r5-identity.json` 记录 9284 个载荷零差异；
  因而沿用 r4 的实际二进制 GUI 证据，未伪称在 r5 路径另跑 GUI。
- `lcode-quality-math-1.log`、`-math-2.log` 分别记录兼容定义和 text 节点未补齐时的失败；后续修复通过。
- `lcode-quality-gui-1/result.json` 记录高清图在传输时降回 1 倍的失败；像素协商修复后通过。
- dev.6 无 r 后缀的首次候选因未设置 RUSTUP_TOOLCHAIN 而触发受限 rustup 更新，封包退出 1；
  改用已安装 stable 后构建/打包成功。r2/r3 均是中间候选，保留但不交付。
- r3 的自动检查没有发现源裁剪缩小，截图人工审查才发现；r4 补充源矩形和实际裁剪场景检查。

## Q5 — 旧版保留

`../../work/lcode-quality-preserved.json` 实际核验：
- `iced-v0.8.1` -> `a0b15efe5b1ae86e584fa762beb252d87bb86067`；旧 EXE
  `16edb23cd5f90d3b5c5e3e2ff03e2c097c5bc1418b0ac9cac470c6012e47272c`。
- `iced-v0.9.0-dev.5` -> `4f73cbdbe36e79409daee1f14dd9afcbc9ba48d9`；r2 EXE
  `c4bcffa2eb64ae069d2a57483e4e998dc0b67ad68691d0e1c589ee878e70aacc`；旧 ZIP
  `eb0b91d7685609d8a421ecfbd1d1212ad020cf10e1fb83542c5e60d0efb2ce81`。
核验范围为这些标签与文件，没有声称重测了所有旧版资产。

## Q6 — 源码、封包与恢复

- `node platforms/windows/seal.mjs ../Lumen-Iced-0.9.0-dev.6-windows-x64-r5 ../../work/lcode-quality-regression-r4` 退出 0。
- 交付目录 `../Lumen-Iced-0.9.0-dev.6-windows-x64-r5`；运行入口 `Lumen-Iced.exe`；程序哈希同 Q4。
- 便携包 `../Lumen-Iced-0.9.0-dev.6-windows-x64-r5.zip`，226978677 字节；SHA256
  `1c028a02eae7ee871411f2b9f1cbda9f324d2e5d85e741f5eddf6f94f31e318a`，同名 `.sha256` 文件。
- `../../work/verify-editor-archive.ps1 -Archive ../Lumen-Iced-0.9.0-dev.6-windows-x64-r5.zip -Report ../../work/lcode-quality-archive-verification.json`
  退出 0：9464 个载荷文件逐一通过 SHA256，额外文件 0。包内 `test-evidence` 包含 GUI、组件、语料、完整 verify 和 r4/r5 同一性记录。
- 封包后再次核验旧标签与 3 个旧发行文件，仍未变化，报告 `../../work/lcode-quality-preserved-final.json`。
- 实现提交 `cb1c5355837d8c40dfc7c12ca8e9a4081af249bd`（分支 `feature/pane-opencode-tui`）；源码树 `a827a9c2f82ca94041e5310b8a26e8bc97e2a33f`。
- `node tools/backup-source.mjs HEAD` 退出 0，源码备份
  `../backups/Lumen-source-cb1c5355837d-2026-11-30T09-40-30-625Z`。
  `lumen-terminal.bundle` SHA256 `5b8c21dc57cdcb5c2665342d72100c4d099ea64f4d0bac7b6be30903656e261f`；
  `source.zip` SHA256 `317156a76906cc8bc8ec9962abe190aa201aaba5539f101034d1b017e3b19626`。
- `../../work/verify-lcode-backup.ps1 -Backup <上述备份> -Restore ../../work/lcode-quality-restore.git -Report ../../work/lcode-quality-backup-verification.json`
  退出 0：两个文件哈希一致，独立 mirror clone 与 `git fsck --full --strict` 通过，恢复分支等于上述提交，0.8.1 标签保持不变。
- 完整文档 checkpoint 的最终提交/树/`iced-v0.9.0-dev.6` 标签，以及其独立 bundle 恢复报告，统一索引于
  `../../work/lcode-quality-final-identity.json`；实现提交和文档提交分开记录，不用自引用提交哈希。
  文档补充不改变 Q4 中的生产源指纹、可执行文件或封包哈希。
未进行 GitHub 推送；本地提交/源码 bundle 不能代表远端发布或运行资产上传。
