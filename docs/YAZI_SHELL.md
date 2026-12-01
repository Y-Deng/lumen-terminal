# Yazi 退出后的 Shell 目录

2026-12-01，Windows PowerShell；配置源 `integrations/shell/yazi.ps1`。

在 Lumen 中输入 `yazi` 或 `yazi 文件夹`：

- `q`：退出 Yazi，父 PowerShell 切换到最后浏览的目录。
- `Q`（Shift+q）：退出 Yazi，父 PowerShell 保持启动时的目录。

Yazi 26.9.1 的默认键位已经分别是 `quit` 和 `quit --no-cwd-file`。Shell 函数用唯一的临时 `--cwd-file` 接收目录；仅在成功退出、目录存在时执行 `Set-Location -LiteralPath`，随后清理临时文件并保留原退出码。
启动器仍使用 `$env:LUMEN_HOME/bin/yazi.exe`，因此继续加载 Lumen 的图片预览配置。
普通 PowerShell、直接执行 `yazi.exe`、cmd 和其他平台不通过该函数。

官方依据：[Shell wrapper](https://yazi-rs.github.io/docs/quick-start/#shell-wrapper)、[26.9.1 默认键位](https://github.com/sxyazi/yazi/blob/v26.9.1/yazi-config/preset/keymap-default.toml)。

## 安装与回退

当前开发机已经将带 `BEGIN/END LUMEN-YAZI-CWD` 标记的独立配置块追加到
`C:/Users/DengYongjie/Documents/WindowsPowerShell/Microsoft.PowerShell_profile.ps1`。
原文件字节前缀保持不变，原文件备份在 `../../work/yazi-shell-profile-backup-20261201/original-profile.ps1`。
完整路径/前后 SHA256 见同目录 `verification.json`。
该机器配置不包含在既有 portable ZIP 中；既有版本的 EXE、ZIP、标签均未修改。

新建一个 Lumen PowerShell 窗格即可加载。已经打开的 Shell 不会被自动注入命令或中断。
在另一台 Windows 机器，从仓库根目录执行以下命令（备份目录必须尚不存在）：

```powershell
& ./tools/install-yazi-shell.ps1 -ProfilePath $PROFILE -BackupDirectory /absolute/path/to/new-backup
```

使用 Lumen 默认 Windows PowerShell 时应安装到其 `$PROFILE`；PowerShell 7 有自己的启动文件，不能混淆。
安装器保留原文件编码/内容，先备份，检查语法，拒绝覆盖已有备份；重复安装相同块不会再次修改文件。
回退时只移除 `BEGIN/END LUMEN-YAZI-CWD` 标记及其中的配置块；避免用旧备份覆盖后来新增的个人设置。

## 本次验证范围

- `cargo test --locked --offline -p lumen-platform --test yazi_shell -- --ignored --nocapture`：退出 0，1 项实际 ConPTY/PowerShell/Yazi 集成测试通过，分别按 q/Q；覆盖参数传递、中文/空格/方括号/单引号/& 路径、父 Shell 目录、退出码和临时文件清理。日志 `../../work/yazi-shell-test-r2.log`。
- UTF-8/UTF-16 的模拟 profile 均保留原字节、正确备份，重复安装不改写；报告 `../../work/yazi-profile-installer-tests.json`。
- 非 Lumen 的新 PowerShell 进程中不注册 yazi 函数；退出 0。
- `cargo clippy --locked --offline -p lumen-platform --test yazi_shell -- -D warnings`：退出 0，日志 `../../work/yazi-shell-clippy.log`。
- 实际 profile 写入及原内容逐字节验证通过；报告 `../../work/yazi-shell-profile-backup-20261201/verification.json`。
- 首次测试失败：受限进程读取执行策略注册表被拒绝，dot-source 没有加载函数，检测到 Application 而非 Function；日志 `../../work/yazi-shell-test.log`，退出 101。后续测试将本仓库函数文本注入隔离的测试 Shell，不修改系统执行策略。普通 Shell 的首个检查也因此不能作为通过证据，已更正执行方式重测。
- 未声称测试了用户桌面进程自动加载 profile、物理键盘、cmd、Linux/macOS；没有重跑整套 GUI 或重新打包，已有 0.9.0-dev.11 验收仍是历史结果。

测试需要 `LUMEN_TEST_RUNTIME` 指向完整 Windows 运行目录；测试只使用隔离状态和临时目录，不加载用户 profile、不保存命令历史。
