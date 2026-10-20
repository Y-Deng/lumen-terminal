# HANDOFF — 下一位 Agent 接手说明

更新日期：2026-10-20（Asia/Shanghai）。
先读 [TASK.md](TASK.md)、[STATUS.md](STATUS.md)、[EVIDENCE.md](EVIDENCE.md)。

## 1. 接手点

当前任务由 Linux 开发转为用户授权的总结、GitHub 开发快照和备份。代码状态是：

- 仓库 `C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\outputs\lumen-terminal`。
- 分支 `iced-linux`，基于 `c184f22461a493236f8b27b1042d9df60e5bf192`。
- 原 13 个 tracked 修改及 3 个新增源文件作为本次 WIP 快照输入一同归档；
  接手时重新执行 `git status`，不要假定后续工作树仍然干净。
- 代码快照 `e85e46034bc0554e1dac8cfcc61f0246db002de2` 已推送并核对，
  归档记录另作后续提交；交付标识 `iced-linux-wip-20261020-r1`，见 E11。
- 中断前的 Windows cargo check 已结束并成功取回结果，不需继续轮询旧 session。
- Linux 尚未编译、运行或打包。不要在对话里声称“Linux 已支持”。
- 后续主线调整见 E12：`main` 已是 Iced，`deprecated-tauri` 是弃用归档；
  Linux 同步主线文档，但未并入主线。原 WIP 标签不移动，实际 HEAD 需实时查询。

## 2. 不能破坏的内容

1. 保留 `deprecated-tauri`、`v0.10.0`、`iced-native/iced-v0.7.6` 和旧运行包；
   `main` 现为 Iced 主线，Linux 验证通过前不能合入。不 force-push、不移动旧标签。
2. 不改用户论文原文；只对项目生成的测试副本操作。
3. Neovim 默认使用包内运行时、隔离 LazyVim/profile，不读写宿主 Neovim 配置；缺资源明确报错，不静默 fallback。
4. 保留 Windows 已验证的公式基线、字号、菜单遮挡、源码展开重排和浮窗层逻辑。
5. 不借迁移之机切换 GUI 框架、重写公式协议或扩展到 macOS。
6. 旧测试记录只能证明其绑定源码与二进制，不得挪用于新 Linux 包。

## 3. 下一步顺序（尚未执行）

### 第一步：核对工作树、恢复 WSL 测试入口

```powershell
Set-Location 'C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\outputs\lumen-terminal'
git status --short --branch
git diff --stat
git ls-files --others --exclude-standard
wsl.exe --list --verbose
& 'C:\Windows\System32\OpenSSH\ssh.exe' -o BatchMode=yes -o ConnectTimeout=10 wsl-codex 'uname -a'
```

上次 WSL 拒绝访问、SSH 超时；请先获取新结果。历史候选发行版为 `ubuntu-hep`，
不能把这个名字或 WSLg 可用性当成当前确认事实。已请求用户在自己的 PowerShell
启动 `wsl -d ubuntu-hep`，进入后 `sudo service ssh start`，尚未收到完成确认。
如仍不可访问，向用户说明具体阻塞，不尝试绕过权限，不反复重试相同失败。
SSH 服务是否配置到 22022 也需实际确认。

接通后记录 `uname -a`、`/etc/os-release`、`rustc -Vv`、`cargo -V`、
`command -v nvim yazi pdfinfo pdftoppm`、`printenv DISPLAY WAYLAND_DISPLAY XDG_RUNTIME_DIR`。
检查 Linux 原生编译器、字体、X11/Wayland 与 wgpu 依赖；不要输出全部环境变量。
建议用独立 Linux 文件系统构建目录，避免挂载 Windows 目录的性能/权限问题。
复制源码时以 `iced-linux` 归档提交为起点，确认包含 `platform.rs`、`pdf_unix.rs`、
`bin/lumen-yazi.rs`；如之后有新未提交改动，也要显式包含，不能只复制旧 Windows HEAD。

### 第二步：补齐当前明显缺口

1. **Linux 原生构建**：先用锁文件取依赖再检查。Cargo offline 目前缺 `clipboard_x11`；
   新增 X11/Wayland 包未完整缓存。不要通过去掉功能掩盖依赖问题。
2. **Yazi**：新 `native/src/bin/lumen-yazi.rs` 尚未替换 `@CACHE_DIR@`；
   确定 Linux TOML、Unix 编辑器命令和 MIME 插件方案，并验证隔离、已有用户配置保留及缺资源错误。
3. **生命周期**：`backend.rs` Linux 没有等价于 Windows Job Object 的实现。
   测试前台任务、后台子进程、Shell 正常/异常退出和强制关窗。
   如补进程组/会话清理，要考虑 Shell job control、PID 重用，避免按进程名广泛终止。
4. **PDF**：核实 Poppler 路径、页数/源尺寸语义、无效页、超大文件、
   watchdog/取消时外部子进程及临时目录清理。现有 Unix RLIMIT 只是草稿，不代表防护已验收。
5. **字体/剪贴板**：处理 Linux 缺 Cascadia Mono、中文 fallback、DPI 与公式基线；
   根据 WSLg/桌面环境验证 wl-clipboard/xclip，不调用宿主 PowerShell 作为默认 Linux 依赖。

### 第三步：移植验收，不降低原来的功能要求

`native/src/smoke.rs` 的 PowerShell 输出、提示符、子进程探针需平台化；
非 Windows 的 `process_running` 目前是占位实现。退出延迟测试只在 Windows 编译。
`native/scripts/smoke.mjs`、`verify.mjs`、`seal.mjs` 和 `package.mjs`
仍以 Windows/.exe/ZIP 为假设，不能直接声称能验收 Linux。

可复用 `native/tests/*.lua`、`native/examples/`、`fixtures.rs`、
`tests/media.rs`，但须在 Linux 运行并记录实际结果。
优先完成 TASK A1–A7：真实 PTY，Neovim 行内/展示公式与密集公式，
菜单/禅模式/分屏，Yazi 图片，GIF/PDF，
Kitty/SIXEL 滚动缩放动画、浮窗切换与退出清理。
使用 WSLg 实际窗口截图核对；内部合成事件不能充当人工 OS 键盘/IME 验证。

Linux 构建入口（在确认 Linux 仓库目录后执行；尚未验证成功）：

```bash
cargo fetch --locked --manifest-path native/Cargo.toml
cargo test --locked --manifest-path native/Cargo.toml -j 4
cargo clippy --locked --manifest-path native/Cargo.toml --all-targets -j 4 -- -D warnings
cargo build --release --locked --manifest-path native/Cargo.toml -j 4
```

Rust 最低版本由 `native/Cargo.toml` 指定为 1.91。
不要把 Windows 上这些同名命令的成功当作 Linux 结果。

### 第四步：独立发行与 Windows 回归

构建新 Linux 包目录，按锁定版本提供 Linux Neovim/Yazi、插件与许可证，
记录系统依赖和适用发行版，不复制 Windows EXE 充当 Linux 工具。
当前 Cargo 版本仍是 0.7.6；发布前选择新的 Linux 预览版本/标签，旧标签不可复用。
验收源码指纹、工具哈希、最终运行包哈希要对应同一候选构建。
对共享路径/启动器/Lua/依赖变更补 Windows 回归，旧程序包不能覆盖。
本次用户已授权源码提交/推送/备份，实际归档结果见 EVIDENCE E11。
WIP 标签不是正式 Release，也不是 Linux 验收通过；后续发行仍需完成上述步骤。

## 4. 常用证据与入口

- Windows 当前程序和 ZIP：见 EVIDENCE E02。
- Windows 原验收：`C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\work\iced076-final`。
- 完整历史备份：`C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\backups\Lumen-Iced-0.7.6-github-c184f22`。
- 原生使用说明：`native/README.md`（仍是 Windows 0.7.6 说明）。
- 富媒体协议：`native/PROTOCOL_V3.md`。
- Linux 草稿源码与哈希：EVIDENCE E06 和 `docs/evidence/2026-10-20-handoff-checks.json`。
- 开发快照归档：EVIDENCE E11；恢复命令与精确最终提交见独立备份目录的 `RESTORE.md` / `backup.json`。
- 主线调整：EVIDENCE E12、`docs/ICED_MAIN_PROMOTION.md`；新增备份
  `iced-main-promotion-20261020-*` 的完成状态以 `verification.json` 为准。
- 备份父目录：`C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\backups`；
  新目录命名为 `iced-linux-wip-20261020-r1-<最终提交前7位>`，不覆盖旧备份；
  无 `-r1` 的 `...-1b4afe2` 是首次未完整结束的备份，不能当最终备份。

## 5. 下一位 Agent 可直接使用的启动提示词

```text
请接手 Lumen 原生富媒体终端的 Linux 移植任务。

工作目录：
C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\outputs\lumen-terminal

先完整阅读 TASK.md、STATUS.md、EVIDENCE.md、HANDOFF.md，再只读核验当前分支、
HEAD 和未提交/未跟踪文件。预计分支 iced-linux、Windows 基线 c184f22，
Linux 原始代码快照 e85e460，原归档标签 iced-linux-wip-20261020-r1；
此后已同步 Iced 主线文档，实际 HEAD 不等于旧标签，请以 Git 结果为准。
Linux 草稿未完成：Windows cargo check 曾成功，但 Linux 未编译、未运行、未打包。
本次 WIP 归档包含原 13 个修改和 3 个新增源文件；重新核验是否又有后续未提交改动。

main 现为 Iced 主线，旧 Tauri 位于 deprecated-tauri/v0.10.0。
在保留这些归档、iced-native/iced-v0.7.6 和旧运行包的前提下，
继续完成 Linux 版。用户允许使用 WSL2 测试；先验证 WSL/SSH/WSLg 是否恢复。
上次 wsl.exe 报 Wsl/E_ACCESSDENIED，wsl-codex 127.0.0.1:22022 超时。
若仍受阻，准确报告并请求恢复环境，不把静态代码或 Windows 检查当作 Linux 验收。

优先补齐 Linux 构建依赖、Yazi 模板与包内工具、PTY/后台子进程清理、
Poppler PDF 解码/取消清理、字体与跨平台验收脚本。沿用 Iced/wgpu 与现有公式协议。
验证 Neovim 公式、图片/GIF/PDF、Yazi、Kitty/SIXEL、浮窗/分屏/滚动/退出清理；
不要修改论文原文或宿主 Neovim 配置。测试通过后才制作独立 Linux 包。
根据真实执行结果持续更新四份文档；每项结论关联文件、命令、日志、哈希，
未实现/未测试/失败/阻塞必须明确区分，不得把计划写成完成。
Linux PR #1 以 main 为目标，未验证前保持草稿，不自动合并。
```
