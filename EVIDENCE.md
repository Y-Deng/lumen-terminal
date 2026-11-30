# EVIDENCE — 当前窗格 OpenCode TUI（L 系列）

日期：2026-11-30（Asia/Shanghai）。本机 Windows x64，Iced/wgpu + ConPTY。
分支 `feature/pane-opencode-tui`；代码提交 `64a93ba061a2c0802654d83c7170d0ecf942a7a5`；起点 `4775a1a1adcf2f2e011229f34470e8445fde9c0a`。
历史 dev.4 报告在起点提交保留，不能证明当前版本。

## L1 — 代码、上游与构建

- OpenCode 2.4.3，提交 `4e517ca4987fd57daffef1b47dd16c31c165b114`；Bun 1.4.4。
  源 ZIP `../../work/opencode-2.4.3-source.zip`，SHA256
  `61455037b4841ae09b28ffaa5d7e116d8aed9d17cd2e3cedc0013e0ef03312e5`。
- 对 pinned ZIP 原有 9282 个 TS/TSX/JSON 文件逐项比较，只有预期的五个文件改变：CLI build.ts、
  index.ts、standalone.ts、TUI app.tsx、message-parts.tsx。
  报告 `../../work/lcode-upstream-audit.json`；新增适配器/配置/测试另在仓库。
- `cargo build --workspace --release --offline --locked -j4`、
  `cargo clippy --workspace --all-targets --offline --locked -j4 -- -D warnings` 退出 0；
  日志 `../../work/lcode-build-rust-final2.log`、`lcode-clippy-final2.log`。
  使用 RUSTUP_TOOLCHAIN=stable（本机 1.91.1），CARGO_TARGET_DIR=native/target，TEMP/TMP=../../work/workspace-test-temp。
- 构建上游命令和锁文件见 [BUILD](integrations/opencode/BUILD.md)。最后构建日志
  `../../work/lcode-upstream-build-final.log` 退出 0；独立隔离 `--version` 返回
  `opencode v2.4.3-lumen.1`，`../../work/lcode-version-final.log` 退出 0。
- 架构检查 `node tools/check-architecture.mjs` 退出 0，`../../work/lcode-architecture.log`。

## L2 — 组件、源码类型与工作区测试

- `node tools/test-opencode.mjs UPSTREAM BUN RENDERER MEDIA NEW_EVIDENCE`：
  `../../work/lcode-adapter-final2/result.json`，60 pass/0 fail（6 个真实 OpenTUI 组件场景重复十次），
  类型检查退出 0，仅覆盖适配器及其依赖范围，不是全上游 monorepo。
- 最终包的 `platforms/windows/verify.mjs` 退出 0，111 项 Rust 测试，Clippy、Lua、
  LazyVim、公式排版/稠密/编号/错误、PDF 变更/翻页、图片/布局、浮窗/退出与 60 个 Shell 压力测试。
  完整日志与分项 JSON：`../../work/lcode-regression-final/verification.log`、`verification.json`。
- 启动器 Job 回收专门测试：`cargo test -p lumen-platform --bin lumen-opencode --offline --locked -j4`，
  `../../work/lcode-launcher-test.log` 两项通过；随后最终 verify 再次运行。

## L3 — 最终实际窗口验收

- `node platforms/windows/smoke.mjs EXE PACKAGE NEW_DIR`：134 项通过、failure=null、exitStatus=0。
  `../../work/lcode-regression-final/result.json`，截图在同目录。
- `node platforms/windows/lcode-smoke.mjs EXE PACKAGE NEW_DIR`：12 项通过、failure=null、exitStatus=0。
  `../../work/lcode-gui-final/result.json`；截图 02/03/04/05/06/08/07 分别为回复、菜单、分屏、浮窗、
  缩放、上翻和返回 Shell。读取 PNG 实际像素并检查图片位于输入框上方；翻页检查实际内容改变。
- 上游收到本地确定性 SSE 模型流。测试 XDG、状态、配置与模型均隔离，不使用用户账号。
  输入采用应用内部事件和真实 PTY，不能写为物理键鼠/IME 验收。
- /exit 至 Shell 检测 1713 ms；输入后真正执行标记输出且 PID 未变。
  如触发后台兜底，`../../work/lcode-gui-final-fixture/bounded-exit.json` 记录 1500 ms 清理界限。
  这是本进程树有界回收，不是上游全局 finalizer 根因已修复。

## L4 — 保留的失败与范围限制

- Bun install 在限制环境报临时路径 EBADF；宿主旧 Bun 安装曾崩溃。pnpm 常规/hoisted 安装报
  EPERM workspace link；日志 `../../work/lcode-install*.log`、`lcode-pnpm*.log`。
  812 个包已物化后通过源码路径映射构建；全新机器安装仍未验证。
- 全上游 typecheck 报工程引用/rootDir，`lcode-typecheck-2.log`；只有限定适配器检查通过。
  两次测试入口误用根脚本/错误 tsc 路径已改正，`lcode-stream-test.log`、`lcode-adapter-typecheck-3.log`。
- `lcode-gui-r1/r2/r3` 失败：图片层级/同步帧位置与退出等待；r4/r5 失败：临时 probe 运行时
  缺少工具/Neovim bootstrap；r6/r7、exit-r1/r2 失败：正常 UI 后全局清理等待。
  r8 开发包 12 项通过；最终证据仅采用 L3 中 r2 发行目录上的重跑。
- 公开 Job API 的裸句柄 Clippy 警告已改用 Child 借用封装，失败日志 `lcode-clippy-final.log`；
  一次重建碰到仍在运行的测试 EXE 拒绝访问（`lcode-build-rust-9.log`），后续退出再构建通过。
- 未设置 toolchain 时架构检查尝试写受限 rustup 临时目录失败；改用已安装 stable 后通过。
  初次 CLI --version 未隔离时宿主日志目录写入被拒绝；后续均隔离，没有成功改写宿主配置。

## L5 — 发行物与旧版保留

- 运行目录：`../Lumen-Iced-0.9.0-dev.5-windows-x64-r2`；EXE SHA256 `c4bcffa2eb64ae069d2a57483e4e998dc0b67ad68691d0e1c589ee878e70aacc`。
- ZIP：`../Lumen-Iced-0.9.0-dev.5-windows-x64-r2.zip`；SHA256 `eb0b91d7685609d8a421ecfbd1d1212ad020cf10e1fb83542c5e60d0efb2ce81`。
- `platforms/windows/seal.mjs` 仅在最终 GUI/工作区/适配器/源指纹都匹配后封包；
  包含 test-evidence、依赖许可证和构建 provenance。
- `../../work/verify-editor-archive.ps1 -Archive ZIP -Report ../../work/lcode-archive-verification.json`
  退出 0，9420 个文件哈希匹配，额外文件 0；是 ZIP 内容验证，不是解压后的第二台机器验收。
- 稳定 `iced-v0.8.1` -> `a0b15efe5b1ae86e584fa762beb252d87bb86067`；旧 EXE SHA256
  `16edb23cd5f90d3b5c5e3e2ff03e2c097c5bc1418b0ac9cac470c6012e47272c`。
  旧 dev.4 r3 EXE SHA256 `da5ce1e6edf5b43873c02871b40de1d1ff70fb4ac2d220f240131ce85dcdc550`。
  核验范围是这两个 EXE 与稳定标签；不声称重测了旧版全部资产。

## L6 — 版本控制与源码备份

代码提交 `64a93ba061a2c0802654d83c7170d0ecf942a7a5`；本证据文档另提交，最终分支 HEAD、标签和文件哈希记录于
`../../work/lcode-final-identity.json`。本地发行标签 `iced-v0.9.0-dev.5`。
源码 checkpoint 使用 `node tools/backup-source.mjs HEAD`；准确目录与哈希见
`../../work/lcode-final-backup.json`，Git bundle 镜像恢复/fsck/分支/稳定标签结果见
`../../work/lcode-backup-verification.json`。以这些最终实际报告为准；源码 bundle 不包含发行二进制。
没有本轮 GitHub 推送；源码本地提交、远端备份和发行资产备份不能互相替代。
