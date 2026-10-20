# EVIDENCE — 文件、命令与验证结果

核对日期：2026-10-20（Asia/Shanghai）。E01–E10 是较早的总结审计快照；
后续 GitHub 归档见 E11，主线调整见 E12，**本轮 Linux 实机验收见 E13**。
E01–E12 保留历史措辞和路径，不作为本轮 Linux 验收结果。

路径约定：

- 项目根目录 R：`C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\outputs\lumen-terminal`
- 工作目录 W：`C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze`
- 文内相对源码路径均相对 R。
- 本次原始检查快照：[docs/evidence/2026-10-20-handoff-checks.json](docs/evidence/2026-10-20-handoff-checks.json)。

## E01 — 本地 Git 状态（本次执行）

```powershell
Set-Location 'C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\outputs\lumen-terminal'
git status --short --branch
git branch -vv
git log -1 --format='%H %aI %s'
git rev-parse 'iced-v0.7.6^{commit}' 'v0.10.0^{commit}'
git diff --check
```

结果：

- 当前 `iced-linux`，无上游；HEAD 为 `c184f22461a493236f8b27b1042d9df60e5bf192`。
- HEAD 时间 `2026-10-20T17:20:36+08:00`，提交说明 `feat(native): release tested Iced 0.7.6 preview`。
- `iced-native` / `iced-v0.7.6` 对应相同提交。
- `main` / `v0.10.0` 对应 `92188fb7cfb1375719366f198404fbf2f6e0dfdf`。
- 文档写入前有 13 个 tracked 修改、3 个 untracked 新源文件；文档写入后还包含本次文档。
- `git diff --check` 退出 0。
- origin 配置为 `git@github.com:Y-Deng/lumen-terminal.git`。本次没有查询远端分支/Release 或执行推送。

## E02 — 可运行 Windows 产物（本次重算 SHA-256）

| 产物 | 绝对路径 | SHA-256 |
| --- | --- | --- |
| Iced 0.7.6 压缩包 | `C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\outputs\Lumen-Iced-0.7.6-windows-x64.zip` | `94d6c099c69da8a94ccf12dac057c0ced884f0562dc73aa4c7b07903857dc4d8` |
| Iced 0.7.6 程序 | `C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\outputs\Lumen-Iced-0.7.6-windows-x64\Lumen-Iced.exe` | `be885fb273a3d4c64011f0303c284f319409f08e42ec177df547a97f354a6503` |
| Tauri 0.10.0 压缩包 | `C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\outputs\Lumen-0.10.0-windows-x64.zip` | `c21aa58bded80b1dc73795349fdfcc317856cb5a3712a8015ee26301aa74a32e` |

命令形式：`Get-FileHash -Algorithm SHA256 -LiteralPath '<上述绝对路径>'`。
当前 portable `manifest.json` 的 version 为 `0.7.6`、platform 为 `windows-x64`，
sourceSha256 为 `8ad7bada814a4000c9cc65d97a42030bfb511cd486863396a51b894d06603ff1`。
完整目录必须保留；不能只复制 EXE。当前 Linux 草稿没有对应运行包。

## E03 — Windows 0.7.6 验收（既有记录，本次读取核对）

证据目录：`C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\work\iced076-final`

| 文件 | 已读取内容 |
| --- | --- |
| `result.json` | `passed` 长度 114；`failure=null`；`exitStatus=0`；EXE 哈希与 E02 一致；`osKeyboardAndImeTested=false` |
| `verification.json` | `unitTests=87`；Clippy、Lua、布局、密集公式、图片、PDF、image-only、字号、重排、菜单、浮窗、LazyVim 验证为 true；源码指纹与 portable manifest 一致 |
| `verification.log` | Rust 通过数 5+74+1+2+5=87；另有 1 项 ignored 的真实退出测试在后续专门执行中通过；存在增量缓存硬链接失败后改为复制的 warning，不是“无任何警告” |
| `exit-latency.json` | split 43.9848 ms；float 43.5788 ms；last 27.0999 ms |
| `popup-normal.json` / `popup-zen.json` | 各 3 项通过，`error=null`，`layoutClears=0`，`forcedRedraws=0` |
| `reflow-normal.json` / `reflow-zen.json` / `reflow-split.json` | 供复核源码展开/收起后的定位恢复；发布验证器要求每项 3 个通过及无 error |

该目录可见编号 01–65 的截图，例如 `56-baseline-wrap-normal.png`、
`60-cursor-reflow-restored.png`、`61-floating-cycle.png`、
`64-popup-stability.png`、`65-popup-zen-stability.png`。
本次确认文件存在，没有重新逐张做视觉验收。

发布说明：[docs/ICED_0.7.6_RELEASE.md](docs/ICED_0.7.6_RELEASE.md)。
其中记录压缩包 8659 个文件曾逐项验 SHA-256；本次只重算包/EXE 哈希，没有重跑该逐项检查。

旧版使用的验证入口（此处列作可复现入口，不表示本次执行）：

```powershell
cargo test --locked --offline --manifest-path native/Cargo.toml -j 4
cargo clippy --locked --offline --manifest-path native/Cargo.toml --all-targets -j 4 -- -D warnings
node native/scripts/smoke.mjs <EXE> <RUNTIME> <NEW_EVIDENCE_DIR>
node native/scripts/verify.mjs <EXE> <RUNTIME> <EVIDENCE_DIR>
```

必须在匹配的源码/新候选包中运行，不可拿修改后的工作树套用旧版报告。现有脚本尚未适配 Linux。

## E04 — 本地备份（本次哈希与 bundle 校验）

目录：`C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\backups\Lumen-Iced-0.7.6-github-c184f22`

| 文件 | SHA-256 |
| --- | --- |
| `source.zip` | `c2c9f7a0c91ce0970673a354454e91c3848bf81d0ddbbbb9ec906e8ac0df86f7` |
| `lumen-terminal.bundle` | `0ab3d84ad0966893543df7070e39eae9f0fdaae799a1d98113cc7bb266472b87` |

```powershell
git bundle verify 'C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\backups\Lumen-Iced-0.7.6-github-c184f22\lumen-terminal.bundle'
```

本次退出 0：bundle is okay，完整历史，包含 `iced-native`、`main`、
`iced-v0.7.6`、`v0.10.0` 四个引用。目录另含 `RESTORE.md`、校验文件及 `snapshot.json`。
snapshot 记录 271 个源文件、baseCommit 为 c184f22；其 `kind` 字段仍是
`local-uncommitted-source-snapshot`，不要仅凭该字段推断备份阶段。
此备份不包含后续 Linux 工作树改动，也不包含本次总结文档。
本次没有从 bundle 恢复新目录并重新构建，因此不能声称已完成构建级恢复演练。

## E05 — GitHub 证据边界

仓库：[Y-Deng/lumen-terminal](https://github.com/Y-Deng/lumen-terminal)。
历史文件 `docs/GITHUB_BASELINE_VERIFICATION.md` 记录 2026-10-18 对 Tauri v0.10.0
私有仓库、Release 五个资产哈希及恢复结果的核验。
Windows Iced 本地保留 `origin/iced-native` 跟踪引用，但本次未向 GitHub 查询。
故当前远端状态、本次 Linux 改动/文档上传和 Iced 二进制 Release 资产均不作新确认。
一个同盘本地备份不是异地灾备；Git 源码推送也不等于运行包已上传。

## E06 — Linux 草稿源码快照

当前 native 源码指纹（排除 target，按 `native/scripts/integrity.mjs` 算法）：

`040f7e88b06f1ce7c354f2f02e4463be06852f10055d721b9b211cd2588dcf0c`

```powershell
node -e "import('./native/scripts/integrity.mjs').then(async m=>console.log(await m.sourceFingerprint()))"
git diff --name-only -- native
git ls-files --others --exclude-standard -- native
```

修改文件：

```text
native/Cargo.lock
native/Cargo.toml
native/integrations/nvim/math.lua
native/integrations/nvim/media.lua
native/integrations/nvim/profile/lua/config/options.lua
native/src/app.rs
native/src/backend.rs
native/src/bin/lumen-media.rs
native/src/bin/lumen-nvim.rs
native/src/lib.rs
native/src/main.rs
native/src/media.rs
native/tests/media.rs
```

新增源文件：`native/src/platform.rs`、`native/src/pdf_unix.rs`、
`native/src/bin/lumen-yazi.rs`。各文件本次 SHA-256 在检查快照 JSON 的
`sourceAndArtifactAudit.output` 中。在 E06 初始审计时三个新文件尚未加入 Git；
后续归档须一并纳入（见 E11），仅保存初始 `git diff` 不能备份它们。

## E07 — 当前工作树检查：成功与失败分别记录

| 实际命令 | 环境/结果 | 能支持的结论 |
| --- | --- | --- |
| `cargo check --manifest-path native/Cargo.toml --all-targets -j 4` | 前一开发轮启动，本次收取结束输出；退出 0，`Finished dev ... in 9.59s` | Windows host 条件编译检查通过，未执行测试 |
| `cargo fmt --manifest-path native/Cargo.toml -- --check` | 本次退出 0 | 格式检查通过 |
| `cargo check --locked --offline --manifest-path native/Cargo.toml --all-targets -j 4` | 本次退出 101：`no matching package named clipboard_x11 found` | 离线缓存不完整；不是代码通过，也不是已证明 Linux 代码错误 |
| `rustc -Vv` / `cargo -V` | rustc 1.91.1、cargo 1.91.1；host `x86_64-pc-windows-msvc` | 本次不是 Linux 目标检查 |

前一轮第一次 offline 检查还遇到 `clipboard_wayland` 缺失；之后联网解析补了锁文件。
联网检查时出现 Cargo registry 写缓存拒绝访问 warning；后续曾请求缓存写权限。
不能假设该权限跨会话保留，更不能假设 Linux 构建依赖已在 WSL 安装。

## E08 — WSL 连通性（本次执行失败）

```powershell
wsl.exe --list --quiet
& 'C:\Windows\System32\OpenSSH\ssh.exe' -o BatchMode=yes -o ConnectTimeout=5 wsl-codex 'uname -a'
```

- WSL：退出 `-1`，可识别错误 `Wsl/E_ACCESSDENIED`；中文输出存在编码乱码，原始文本保存在快照 JSON。
- SSH：退出 `255`，`connect to host 127.0.0.1 port 22022: Connection timed out`。
- SSH 别名读取自本机 `.ssh/config`；只核对连接目标，不复制私钥/凭证。
- 尚无 `uname`、Linux Rust、DISPLAY/WAYLAND_DISPLAY、WSLg 后端或 Linux 截图结果。

## E09 — 未执行的验证

未执行 Linux Cargo 构建/测试/Clippy、Linux GUI、Linux Neovim/Yazi、
Linux Kitty/SIXEL、Linux PDF/进程树清理、Linux 打包和异地备份。
未为当前 Linux 草稿重跑完整 Windows GUI 验收。
这些均保留为待办，不能从旧版测试计数、代码存在或条件编译推导为完成。

## E10 — 总结文件与全局规范验证（本次执行）

- 对四份 Markdown 执行本地链接存在性、标题/UTF-8 检查，通过，无缺失链接。
- 重新解析 E06 中 16 个变更源文件的 SHA-256，全部未在总结过程中改变；native 源码指纹也未改变。
- 实际解析三份 reflow JSON：均 `error=null`、`passed.length=3`；此为旧结果文件复核，不是重跑 Neovim。
- `git diff --check` 本次通过。
- 已创建并回读 `C:\Users\DengYongjie\.codex\AGENTS.md`，包含四文件格式和证据约束；
  当前会话随后已收到同内容的 `AGENTS.md instructions`。
- 已创建通用偏好的更新说明：
  `C:\Users\DengYongjie\.codex\memories\extensions\ad_hoc\notes\2026-10-20T174500-project-summary-standard.md`。
  未直接修改 `MEMORY.md` 或其他既有记忆。
- 首次仅请求新文件路径权限时创建失败；补充父目录创建权限后写入成功。
  除上述两个新增文件外，没有修改其他 Codex 配置。

按 OpenAI Docs 技能核实，[官方 AGENTS.md 文档](https://learn.chatgpt.com/docs/agent-configuration/agents-md)
将默认 `~/.codex/AGENTS.md` 作为全局指引，可能被全局 override 或更具体的项目指令覆盖。
本次未设置其他主机/自定义 CODEX_HOME，不宣称跨主机同步。

## E11 — Linux WIP 归档（后续用户授权）

本节记录主线迁移前的真实历史操作；后续 `main` 的 Iced 调整见 E12，
不可将本节旧分支值当作当前分支政策。

归档标识：`iced-linux-wip-20261020-r1`，目标分支 `iced-linux`。
这是源码开发快照，不是 Linux 正式 Release，不含 Linux 可执行包；
Linux 构建、GUI 和端到端验证仍未完成。

2026-10-20 归档预检：

- 通过 Windows OpenSSH + `git ls-remote origin` 实时确认：
  `main=92188fb7cfb1375719366f198404fbf2f6e0dfdf`，
  `iced-native=c184f22461a493236f8b27b1042d9df60e5bf192`。
- `v0.10.0` 和 `iced-v0.7.6` 的标签对象及解引用提交与 E01 一致；当时远端没有 `iced-linux`。
- `git diff --check`、`cargo fmt --check` 成功，native 指纹仍为 E06 的
  `040f7e88b06f1ce7c354f2f02e4463be06852f10055d721b9b211cd2588dcf0c`。
- 只使用 `GIT_SSH` 指向 Windows OpenSSH；带参数的 `core.sshCommand` 曾触发 Git/MSYS shell
  `NtCreateDirectoryObject ... 0xC0000022` 失败，改用直接可执行文件后查询成功。
- 未重跑 Linux 编译/测试，也未新增可用性声明。

已执行的代码归档：

```powershell
git commit -m "wip(linux): checkpoint unvalidated native port and handoff"
$env:GIT_SSH='C:\Windows\System32\OpenSSH\ssh.exe'
$env:GIT_SSH_VARIANT='ssh'
git push -u origin iced-linux
git ls-remote origin refs/heads/iced-linux refs/heads/main refs/heads/iced-native 'refs/tags/v0.10.0*' 'refs/tags/iced-v0.7.6*'
```

- 代码提交：`e85e46034bc0554e1dac8cfcc61f0246db002de2`，24 个文件变更；
  四份文档、证据 JSON 与三个新增 Rust 源文件均包含在 Git 中。
- `git push` 退出 0，新建远端分支并设置 upstream；随后 `ls-remote` 确认远端 `iced-linux`
  等于该提交；Windows 引用仍为上述原值。
- README 首屏、提交说明和 STATUS 均明确 Linux 尚未完成验证。
- 此处记录核验已发生的代码提交；本节及 STATUS 的核验说明作为后续文档提交归档，
  最终交付提交通过 `iced-linux-wip-20261020-r1^{commit}` 或备份 `backup.json` 确定，避免在提交内虚构自己的哈希。

首次归档记录提交 `1b4afe2` 与标签 `iced-linux-wip-20261020` 已推送，标签保留不移动。
首次本地备份在 ZIP 逐项校验时报错：PowerShell 5.1 管道中的 JSON 数组未逐项读取；
修正后发现 `.ps1` 的 `eol=crlf` 导出换行以及 JSON 默认编码导致的中文文件名比较问题。
随后改为显式遍历、UTF-8 读取，并按仓库 `.gitattributes` 归一化 `.ps1` 换行，
单独重跑原 ZIP 校验得到 `Verified archive blobs: 280`。
Git bundle 在首次流程中已验证并恢复，但因为整个备份流程未完成，首次目录保留
`INCOMPLETE.md` 标记，不作为最终交付备份。`-r1` 只修正归档工具与记录，不改 Linux 功能或验证状态。

WIP 归档使用 annotated tag，不创建正式 GitHub Release，不上传未经验证的 Linux 可执行程序。
独立备份命令：

```powershell
$env:GIT_SSH='C:\Windows\System32\OpenSSH\ssh.exe'
$env:GIT_SSH_VARIANT='ssh'
node scripts/backup-development.mjs iced-linux-wip-20261020-r1
```

该脚本拒绝脏工作树和已存在的目标目录，先核对本地/远端标签与 Windows 保护引用，
然后生成 Git bundle、源码 ZIP、两份未改动 Windows ZIP 副本、校验清单，
在新目录恢复 checkout 并执行 `git fsck --full`，逐项对比源码 ZIP 与已提交 Git blob。
运行结果写入：

`C:\Users\DengYongjie\Documents\Codex\2026-10-15\ze\backups\iced-linux-wip-20261020-r1-<最终提交前7位>`

目录中的 `backup.json`、`SHA256SUMS`、`archive-verification.txt`、
`git-verification.txt`、`RESTORE.md` 是最终实际备份/恢复证据；仅脚本存在不代表运行成功。
GitHub 上核验的是源码分支和标签，这些 ZIP/bundle 本地备份文件没有作为 Release 资产上传。
成功的源码恢复检查也不等于 Linux 构建或运行验证。

## E12 — Iced 成为主线，Tauri 弃用归档

2026-10-20，用户明确授权“将 Iced 版本作为主分支，Tauri 版本作为弃用分支”。

已执行：

- GitHub 仓库查询确认默认分支原本为 `main`，无需更改默认分支名。
- 远端查询确认迁移前 `main=92188fb`、`iced-native=c184f22`、`iced-linux=39ee33a`。
- `git merge-base --is-ancestor main iced-native` 退出 0；建立 `deprecated-tauri`，
  仅添加两个文档的弃用说明，提交 `9a3a172`。
- `git switch main`、`git merge --ff-only iced-native` 成功，加入四个 Markdown
  主线说明，提交 `877eb08`，annotated tag `iced-main-20261020`。
- `git diff --exit-code iced-v0.7.6 -- . ':(exclude)**/*.md' ':(exclude)*.md'`
  退出 0：主线程序、插件、测试、依赖和打包脚本与原 Windows Iced 基线一致。
- 两个原 Windows ZIP 的 SHA-256 与 E02 / E11 一致。
- `git push --atomic origin refs/heads/deprecated-tauri:refs/heads/deprecated-tauri
  refs/heads/main:refs/heads/main refs/tags/iced-main-20261020:refs/tags/iced-main-20261020`
  退出 0。没有 force push，也没有移动旧标签。
- 将主线合入 Linux 草稿时，README 和版本策略产生预期的文本冲突；
  保留 Linux 未验证提示，采用新分支政策解决。没有用 Linux 代码覆盖主线。

同步范围仅为文档和 `backup-development.mjs` 的引用保护规则：改为核对原始
发布标签、`deprecated-tauri` 的祖先和纯文档差异、`main` 的 Iced 祖先，
不再要求 `main` 固定指向旧 Tauri。Linux 程序源码应与 `39ee33a` 完全相同。

后续核验：PR #1 调整为 `iced-linux` → `main` 且保持 draft；
查询远端全部分支/保护标签并从新的 Git bundle 恢复。
记录位置 `../../backups/iced-main-promotion-20261020-*/verification.json`。
只有真实成功记录才表示此核验完成，不以本节计划替代结果。
本次没有重新运行 GUI 或 Linux 构建/测试；Linux 尚未完成验证。


## E13 — Linux 0.7.7 预览版实机验收

2026-10-20，按用户“根据 iced-native 分支开发 iced-linux 分支”的要求，在真实 Linux 工作区完成实现和验收。
基线 `c184f22`，开始时 Linux WIP 为 `39ee33a`；实现提交 `773bce2`。
推送时远端已前进至 `b908f4e`，经审阅只含主线文档/备份策略更新；普通合并为 `e975a37`，保留双方历史。

环境：Ubuntu 24.04.4 x86_64、WSL2 6.18.33.2、Rust/Cargo 1.97.1、WSLg X11。
`DISPLAY=:0 WINIT_UNIX_BACKEND=x11`；Iced/wgpu。具体 GPU 适配器未记录。
[环境记录](docs/evidence/linux-0.7.7/environment.json)。

实际执行并通过：

- Linux release 构建；91 项 Rust 测试，另行执行原本 ignored 的真实退出延迟测试；Clippy 全 targets 零 warning。
- release GUI 114 项检查、65 张截图；操作由内部事件触发，真实 PTY/Shell/Neovim/Yazi/wgpu。`osKeyboardAndImeTested=false`。
- Lua 公式扫描、256 密集公式、布局、图片/GIF/PDF、Space leader、菜单、重排和隔离 LazyVim。
- Shell 退出：分屏 10.398382 ms、浮窗 10.419397 ms、最后窗格 10.477970 ms；门槛每项 <750 ms；GUI 两项各 20 ms。
- 隔离启动器的特殊字符参数、缺少资源拒绝宿主回退、退出码 7、源文件和用户配置保留。
- 完整包重定位到中文目录后，逐一核验 8061 个文件哈希及真实启动器检查。

主要证据：
[result.json](docs/evidence/linux-0.7.7/result.json)、
[verification.json](docs/evidence/linux-0.7.7/verification.json)、
[完整验证日志](docs/evidence/linux-0.7.7/verification.log)、
[release 日志](docs/evidence/linux-0.7.7/release.log)、
[重定位验收](docs/evidence/linux-0.7.7/archive-verification.json)。
代表截图：[公式](docs/evidence/linux-0.7.7/44-tex-native.png)、[PDF](docs/evidence/linux-0.7.7/32-neovim-pdf-page1.png)、[浮窗](docs/evidence/linux-0.7.7/61-floating-cycle.png)。

- 完整包：`/home/dengyj/Desktop/LumenDevelopment/Lumen-Iced-0.7.7-linux-x64.tar.gz`，105703620 字节。
- SHA-256：`edab8127b7ee3ad5bfbf34443ecd914c2a3ba51f7412c0458be9db236e4f56d5`。
- native 源码指纹：`76587fe52a83aaa4e4409d1ab084e91e0d164bc1e53b99c78721f46896941819`。
- 主程序 SHA-256：`5c14b201caf2a81f135bbcfe77bbb085630413c3de137292d8dd390a4a0a82d5`。

合并只改变 native README 的政策说明；重新封装后的 7984 个运行文件与此前 GUI 验收版本逐字节相同。
已重新执行 verifier 并生成新指纹，随后封包与重定位复验。
[文档同步记录](docs/evidence/linux-0.7.7/documentation-sync.json)。没有重跑未变化的 GUI，也没有将旧 Windows 证据算作 Linux 证据。

限制：glibc 2.39 基线；未完成 OS 键盘/IME、系统剪贴板人工流程、Wayland、多显示器和本次共享代码 Windows 实机回归。
主线与旧标签保留；Linux PR 继续 draft。运行包本地交付，未上传 GitHub Release。
详细完成报告见 [本轮报告](docs/conversation_reports/2026-10-20_iced_linux_0.7.7_completion.md)。

远端复核：`a0f17b991d5cc6b7d8b6a45fe3b65adbf47728af` 已推送为 `iced-linux`；其他分支和发布标签与推送前相同。
PR #1 已更新说明并保持 draft。证据：[remote-refs.txt](docs/evidence/linux-0.7.7/remote-refs.txt)、[pull-request.json](docs/evidence/linux-0.7.7/pull-request.json)。此核验记录随后单独提交。
