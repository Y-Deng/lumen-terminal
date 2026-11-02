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
- WindowsApps 的 `python.exe --version` 别名不可运行；本次没有把 Linux Python 工具的语法/运行验证写成通过。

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

## E4 — Windows 开发包

组包命令退出 0，日志 `../../work/workspace-package.log`：

```powershell
node platforms/windows/package.mjs ../Lumen-Iced-0.8.1-windows-x64 ../../work/shared-workspace-runtime-1 native/target/release/lumen-iced.exe ../../work/iced03-plugins
```

新包目录 `../../work/shared-workspace-runtime-1`，包含 8,582 个清单文件。
程序 SHA-256：`bc33ba93c5ac8f61f322dfec0d6f51c399f6b69e18c006a9a6acdcccaf3bf41b`。
这是开发验收目录，不是已发布的三端发行版。GUI 与 Lua 结果完成后单独补录。
