# EVIDENCE — 共享 workspace 重构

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

## E10 — macOS Apple Silicon

2026-11-04，在 macOS 27.0.1 (26A434)、arm64、Rust 1.91.1 上从 `origin/main` 的 `6f9a1e6` 开发。以下为本地 `feature/macos-runtime` 工作树的结果。

- 干净基线的工作区测试通过。当时 macOS 跳过 PDF helper、旋转页面及 PTY 作业测试。将既有 PDF 用例启用后，直接解码得到未实现错误，独立 helper 则在解码之前被 `setrlimit` 的 EINVAL 阻断。日志见 `work/macos-baseline.log`、`work/pdf-before.log`。
- 初次迁移 PTY 测试时，系统 Bash 3.2 对带双引号的后台 PID 表达式触发历史展开。修正命令后，测试还需持续读取交互回显，防止测试自身堵住 PTY。原始输出见 `work/pty-real.log`、`work/cleanup-probe.log`。最终用例运行忽略 HUP 的后台作业，并验证同一机器上的无关 sleep 得以保留。
- `cargo test --workspace --locked --offline` 通过 **100/100**。覆盖 PDF 双页颜色与尺寸、非法页码、旋转、真实 PTY 调整尺寸、中文、Ctrl+C、主动关闭和 shell 正常退出。fmt、全目标 Clippy（警告视为错误）、架构检查和 release 构建通过。日志为 `work/rust-final.log`、`work/clippy-final.log`、`work/architecture-final.log`、`work/package-final.log`。
- 最终应用为 `dist/Lumen.app`（arm64，本地 ad-hoc 签名）。主程序 SHA-256 为 `26e98e62abb11e1e73640e97965c2ae6e55f96a63ffa6a84d0309b7d70984e60`。应用包含 Neovim 0.12.6、Yazi 26.9.1、仓库锁定的 34 个插件及字体。签名在实际运行前后均通过 `codesign --verify --deep --strict`。
- `python3.12 platforms/macos/verify.py dist/Lumen.app work/macos-final` 退出 0。运行时检查覆盖宿主配置隔离、带中文和 shell 特殊字符的文件名、配置修改保留与缺少资源时拒绝回退。隔离 LazyVim 成功加载。结果见 `work/macos-final/{launchers,lazyvim}.json`。
- 通过 macOS 启动服务打开应用，使用真实窗口、PTY 与 Neovim。检测第一页红色像素后模拟 PgDn，第二页截图有 208,840 个绿色像素、0 个红色像素。随后打开行内公式示例，检测到公式覆盖层，在另一窗格启动 Yazi 并读到目录列表，关闭窗口后复核两个 shell PID 均已退出。结果及两张实际窗口截图位于 `work/macos-final/gui/`。
- 本次验收使用程序输入。物理键盘、中文 IME、多显示器缩放、Intel 主机及 Developer ID 公证待验证。未在本轮重跑 Windows/Linux；历史平台记录见 E1–E9。本机构建和证据目录已由 Git 忽略，源码修改在本地功能分支工作树，未向远端发布。

## E11 — macOS 中文命令、文件名与正文

- 修复前以无语言环境启动 GUI，在独立 PTY 的系统 zsh 输入 `echo 中文日月`，命令行出现 `<00ad>` 等字节转义，`/bin/ls -1q *.txt` 输出 `????????????.txt`，`locale charmap` 为 `US-ASCII`。同一窗口能正常绘制直接输出的 UTF-8 字节。原始记录见 `work/chinese/zsh-before/result.json`。
- macOS 创建 shell 时，只有在 `LC_ALL`、`LC_CTYPE`、`LANG` 全部缺失或为空时才补充 `LC_CTYPE=en_US.UTF-8`。新增用例覆盖显式指定的三种变量。最终 Rust 回归 101 项通过，fmt、Clippy、架构检查和 release 打包通过。
- 从系统启动服务以三个变量均为空的环境运行同一验收程序，zsh 回显和文件名均正确，字符集为 UTF-8。首轮中文检查通过，其后的 PDF 首屏等待超时（`work/chinese/after/gui/result.json`）。同一应用在新证据目录复验时，中文、两页 PDF、Neovim 公式、分屏 Yazi 与退出清理均通过。截图为 `work/cjk-recheck/gui/chinese-shell.png` 和 `work/cjk-recheck/gui/chinese-editor.png`，报告为 `work/cjk-recheck/gui/result.json`。中文输入法的物理键盘交互仍待人工验收。
- 已更新本地 `dist/Lumen.app` 并复核签名。主程序 SHA-256 为 `3c83182098b2d629e88869bf863ac720e5319ddadd0392f70c487b4a4d9f2098`，此前的应用保存在 `work/chinese/Lumen-before-utf8.app`。

## E12 — macOS 正常启动 Neovim 的 PDF 与 Markdown 预览

- 2026-11-04，本机正常交互式 zsh 在读取个人配置后，`whence -p nvim` 返回 `/opt/homebrew/bin/nvim`。用户在出现问题的窗口确认实际运行 Homebrew Neovim 0.12.2，`exists(':LumenRefresh')` 为 0。此前窗口验收启动了跳过用户配置的 zsh，漏掉了这条路径。
- 新的 zsh 启动入口恢复原有 ZDOTDIR、加载个人启动文件，并在首次交互提示符处恢复包内 bin 的优先级。验收使用会把另一个 nvim 排在前面的独立 .zshrc，分别输入 `nvim preview.pdf`、退出、`nvim inline.md`。实际窗口截图确认两页 PDF 和 Markdown 公式。结果和截图见 `work/preview-repair/gui-acceptance/gui/`，检查程序退出 0。
- 将新包放到 `dist/Lumen.app` 后，另用正常窗口（未使用 self-test）、本机 zsh 配置和独立的临时编辑器状态目录复验。两个独立 Neovim 进程的 `v:progpath` 均位于该应用内部，`exists(':LumenRefresh')` 均为 2；PDF 页数为 2，Markdown 有公式标记及 6 个缓存资源。结果见 `work/preview-repair/regular shell/`。
- 三组全新状态目录又分别冷启动 PDF 和 Markdown，六次渲染检查全部通过，E11 的偶发首屏超时本轮未复现。详见 `work/preview-repair/cold starts/`。101 项 Rust 测试、fmt、Clippy 和架构检查通过。
- 当前主程序 SHA-256 为 `98661d68e240c71d825d80e4c082ffd07d6140ffa6cc5f913a7367d8d3ceb363`。替换后已再次验证签名。源码修改保留在本地工作树。

## E13 — macOS PDF 正文缩在页面中央

- 旧解码器把 600 × 450 pt 的测试页传给 Quartz，目标位图为 2048 × 1536 px。页内 540 × 390 pt 的色块却只绘制为 540 × 390 px，左上角位于 (754, 573)。此前只统计页面颜色和像素总数，漏掉了内容实际占用的页面比例。新增的页内坐标检查和带偏移的旋转标记检查均在修复前失败（`work/pdf-scale/test-before.log`）。
- 位图绘图上下文现在显式将旋转后的 PDF 点数换算为像素，Quartz 在原页面单位内处理裁切框与方向。修复后该色块为 1844 × 1332 px，左上角 (102, 102)，与 Poppler 在同样裁切框和输出尺寸下的结果一致。
- 101 项 Rust 测试、fmt、Clippy、架构、release 和签名检查通过。GUI 验证两页 PDF、翻页、公式和 Yazi，运行记录在 `work/pdf-scale/verified/`。同一测试页在相同窗口下的前后对照见 `work/pdf-scale/compare-window.png`（左旧右新）。
- 当前 `dist/Lumen.app` 内 `bin/lumen-media` 的 SHA-256 为 `9aa116f4e96f4ca8196ae30e54b4386a9e0e1904a2dda87198e46253311127c5`。已打开的 Neovim 可用 `:LumenRefresh` 重新解码当前页。
