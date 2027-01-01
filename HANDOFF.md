# Rune alpha.20 · 交接

长期工作区为 outputs/lumen-terminal，交付分支为 feature/rune-alpha20，基线为 c4752fc。主工作区仍在 feature/pi-client。原有 README.md、apps/lumen-rune/build.ps1、package.json、platforms/windows/package.mjs 的修改与未跟踪 tools/cache.mjs、tools/cache.test.mjs 均独立保留。不要把这些文件暂存到本分支。历史记录中提到的未推送状态仅适用当时。

1. 先核对 git status -sb、git worktree list 和 git log -3 feature/rune-alpha20 --oneline。主工作区有改动时从该分支新建临时工作树。Windows 从工作树根目录通过本地 Lumen-Build.ps1 运行构建命令，顺序使用共享缓存。
2. 共享代码用 Rust 1.91.1，Rune 用 1.99.1。默认走 apps/lumen-rune/prepare.mjs。隔离工作树可以同时设置 LUMEN_RUNE_CHECKOUT 指向固定提交、LUMEN_RUNE_SHARED_INPUT 指向主工作区 runtime 下匹配的补丁源码，构建入口会生成工作树自己的清单。不得编辑生成的框架目录。其余命令见 [验收记录](EVIDENCE.md#e20-1)。
3. 在独立安装和独立 LUMEN_PLUGIN_STATE 下按 [SDK 指南](integrations/sdk/README.md) 运行 labboard。GUI 是有限的数据协议，只有可信进程能执行 Python。切勿把已有进程插件当成不可信代码的隔离环境。
4. 后续优先给 Windows CI 增加 SDK 负面回归和图形桌面测试，补齐窗口缩放、中文输入和大表格性能数据，再评估 Windows 受限进程和跨平台权限实现。默认拒绝未定义动作。保持旧式客户端接口直到有独立迁移验收。

## 可直接使用的启动提示词

> 从 Y-Deng/lumen-terminal 的 feature/rune-alpha20 开始，先核对仓库、工作树、远端 PR 与 EVIDENCE.md 中最新验收。保护未提交修改、个人配置和所有旧版。阅读 crates/lumen-plugin-host/src/gui.rs、apps/lumen-rune/src/ui/guest.rs 与 integrations/sdk/README.md。在独立状态下重跑 tests/plugin-editor 的 Windows 验收，比较核心与完整安装的 SHA-256。先补权限及开发者工作流的回归覆盖，再提出系统进程隔离的方案。不得将进程权限过滤表述为系统沙箱。Pi、Lcode 保持兼容，未经授权不合并、不发布。

---

以下为历史记录。

# Rune alpha.19 · 交接

- 工作区 `outputs/lumen-terminal` 的原分支为 `feature/pi-client`。本次从 `de56cf6` 创建 `refactor/plugin-host-alpha19`，程序提交 `e3bee06`。原分支开始时存在与构建缓存有关的 4 个已跟踪改动和 2 个未跟踪文件（README.md、apps/lumen-rune/build.ps1、package.json、platforms/windows/package.mjs、tools/cache.mjs、tools/cache.test.mjs）。这些改动没有纳入本轮提交。切勿覆盖、自动暂存或清理。
- 先在项目根核对 `git status -sb`、`git worktree list` 和 `git log -3 refactor/plugin-host-alpha19 --oneline`。若主工作区仍有独立开发中的改动，使用隔离的空闲工作树。只在原工作区干净时直接切换。交付以本地分支和独立安装器为准，无远程合并。
- 共享包用 Rust 1.91.1，Rune 用 1.99.1，Node.js 22+、PowerShell 7、MSVC、Python 3.10+。运行 `npm run rune:prepare`。可通过 LUMEN_RUNE_CHECKOUT 复用已校验的上游检出，实际编译输入始终在本工作树下生成。用 `npm run setup:windows -- --output NEW_DIR` 构建，离线时补 `--offline --cache ABSOLUTE_CACHE`。不要覆盖旧包。Windows 验收使用独立测试目录和 LUMEN_PLUGIN_STATE，避免使用个人登录或模型服务。
- 接下来优先将新式编辑器端点和 v1 描述符的兼容用例长期纳入 CI。评估独立第三方开发者仅靠发行包和 SDK 能完成哪些工作。当前进程插件具有本机用户权限，不能运行不可信包。跨平台脚本的改动没有得到对应桌面的实际验证。

## 下一位 Agent 的启动提示词

> 在 Lumen 仓库核实当前 Git 工作区与 refactor/plugin-host-alpha19 分支，先阅读 ARCHITECTURE.md、TASK.md、STATUS.md、EVIDENCE.md 与本文件的最新段落。保护已有未提交缓存改动、用户数据和旧安装器。保持 Pi 与 Lcode 的业务功能冻结，从宿主公开能力出发，优先在已安装且冻结哈希的 Windows 宿主上验证一个独立科研插件能否仅靠 SDK 实现选区、浮窗、公式和返回。按需在隔离工作树开发，记录缺失能力和失败复现，再决定是否扩展协议。复测核心和完整安装，检查升级、回退、运行锁、卸载及资源释放。不要把本地验证外推到 macOS 或 Linux，不经本轮授权不要推送公开仓库、合并或发布。

---

以下为历史记录，版本、验证和授权仅适用于当时的任务。

# Rune alpha.18 · 交接

当前工作分支 `feature/pi-client` 从 `df2240c` 分出。先读 [任务](TASK.md)、[状态](STATUS.md)、[证据](EVIDENCE.md) 的 alpha.18 段与 [Pi 指南](docs/plugin-development/pi.md)。最近的程序提交为 `095a023`。未改变 main，早期公开仓库推送授权不适用于新一轮任务。

## 恢复与后续建议

- 在仓库根核对 `git status -sb` 和 `git log -4 --oneline`。Windows 构建环境延用 alpha.17，使用 Node.js 22.19+、npm、Python 3.10+。离线安装器构建依赖预先准备好的工具缓存。运行 `npm run setup:windows -- --output NEW_DIR` 生成独立候选版。
- 测试使用隔离的 `LUMEN_PLUGIN_STATE` 与 `PI_CODING_AGENT_DIR`。首次安装调用新安装目录的 `bin/lumen.exe plugin install` 加 `examples/plugins/pi` 的绝对路径，然后运行 `plugin run pi --setup`。使用临时项目目录及测试回环服务，避免在个人仓库运行 Agent 写入测试。应用启动时不会替用户安装 Pi。
- 继续验证长回复滚动的尾延迟、真实中文候选窗与高 DPI。为排版未就绪时的短暂空白补充逐帧验收。编辑器目标测试包含两个接收端和重启后的旧 ID，尚未测试用户真实账号下两个长时间并发模型会话。
- 优先完善工具调用前的逐项确认与输出审阅。要增加审批能力，先核对 Pi 当前的工具拦截接口并在执行前拒绝未确认操作。不要以收到工具启动事件等同于可阻断工具。保留显式开启写入的边界。

## 下一位 Agent 的启动提示词

> 在 Lumen 仓库核对当前 Git 分支与工作区，阅读 TASK、STATUS、EVIDENCE 和 HANDOFF 最新段及 docs/plugin-development/pi.md。请从 Pi 客户端现有实现出发，验证长回复快速滚动时占位单元、矢量排版与图片是否同步，优先消除缺帧。使用隔离目录、本地回环模型与合成文件，分别在 Lcode 停用的 Pi 浮窗、Pi 标签页和恢复后的 Lcode 中重跑真实窗口测试。对比前后逐帧结果和耗时分布，保留失败与未验证范围，不读取或改写个人登录、日常安装、旧程序及用户项目。遵循当前任务的分支和授权范围，不自动推送公开仓库或合并。

---

以下为历史记录，版本、授权和验证范围均以当时为准。

# Rune alpha.17 交接 · 2026-12-31

请先读本页、[TASK](TASK.md)、[STATUS](STATUS.md)、[EVIDENCE](EVIDENCE.md) 与 [架构](ARCHITECTURE.md) 的 alpha.17 部分。旧任务仍按原日期留存，下方历史指令不适用于本轮。

## 入口与恢复

- Git 项目为 Y-Deng/lumen-terminal。基线 3b57f72，分支 `feature/rune-plugin-architecture`，本地安装程序内源码为 917c5e4。之后 e8d126d 记录实测指标，4764289 调整 Unix 解锁并添加回归测试，Windows 的 Lease 仍为原有 File。验收记录另作提交。复核当前分支、工作区、远程和已推送范围，优先复用同一工作树。保留本机原有配置、备份和两个安装程序。不要把运行产物加入 Git。
- Windows x64 开发依赖见 [Windows 构建说明](apps/lumen-rune/README.md#源码复现)。确保 MSVC、Windows SDK、PowerShell 7.2+、Node 22.13+、Git、Rustup 可用。共享包用 1.91.1，Rune 用 1.99.1。首次构建需要网络。只在校验过完整缓存的机器才使用离线选项。
- 在实际仓库根目录执行。以下命令假设工作树已在所需分支上且干净。如有其他改动，先辨明归属。准备时间和磁盘占用取决于缓存状态。

~~~powershell
git status -sb
git remote -v
git log -6 --oneline
npm run rune:prepare
node tools/check-architecture.mjs --rune
cargo +1.91.1 test --workspace --locked
cargo +1.91.1 clippy --workspace --all-targets --locked -- -D warnings
cargo +1.99.1 test --release --locked --manifest-path apps/lumen-rune/Cargo.toml
node --test tools/opencode/patches.test.mjs platforms/windows/components.test.mjs
~~~

独立打包时使用 `npm run setup:windows -- --output NEW_DIR`。用空目录替换 NEW_DIR。运行时不需要历史安装程序。验证跨版本升级时才提供旧版安装程序。创建新的短结果目录，使用 `platforms/windows/test-setup.ps1` 的隔离模式，避免写入日常安装。安装与卸载前先退出使用中的程序。测试要验证改动过的配置和自建文件未丢失。旧版 Inno 日志会在最终卸载时清除旧版受管文件，不要在发行文件内保存个人改动。其余命令见 [EVIDENCE](EVIDENCE.md) 和 [性能指南](docs/performance/README.md)。

## 先处理什么

1. 用第二个实际客户端在无核心改动的前提下验证工程内多编辑器选择、未发送草稿、应用返回票据与原消息锚点。新增最小双向确认协议，覆盖过期、编辑器重启、两个同工程 AI 窗格、隐藏浮窗和滚动后返回。保留现有 Lcode 兼容路径直至同一套测试通过。
2. 交错复测旧版、最小安装、完整安装的 P95/P99 及最慢样本。分解 Yazi 子进程启动、命令校验、注册表写入与回收的耗时，保留权限校验。不要以减少滚轮事件或忽略长尾换数字。增加高 DPI、中文候选及多小时会话验证。
3. 监测 Unix 上多个进程并行启动、正常退出与崩溃后的锁寿命，保留重复描述符回归测试。针对已安装的官方插件预备可信增量更新策略。保持当前明确选装、无自动下载的原则。补断电后清理和完整子进程的系统级受限执行。分别在真实 macOS、Linux 桌面完成原生打包和交互测试。
4. 用户当前仅授权在现有公开仓库推送开发分支，本轮没有授权合并、发版或上传可执行文件。验证分支与 main 的差异和实际 CI，获得新授权再处理整合。

## 可直接交给下一位 Agent

> 在 Y-Deng/lumen-terminal 的 feature/rune-plugin-architecture 上接续 Rune alpha.17。先核对工作区、Git 历史与远端，并完整阅读根目录 TASK、STATUS、EVIDENCE、HANDOFF 和 ARCHITECTURE 的当前部分，查看 docs/plugin-api 与 docs/plugin-development/editor.md。使用现有可信进程插件和 SDK 为第二个 AI 客户端做不修改核心的集成验证，优先测同工程两个 Neovim 窗格、选区、草稿、精确跳转与返回原锚点。先用本地合成回复与真实 TUI 验证，避免上传用户数据。若必须修改核心，先用失败用例证明缺口，保留 Lcode 兼容层，提炼无应用名的最小协议。运行两个 Rust 工作区、CLI、编辑器与窗口联动测试，在相同桌面负载下对照输入、反向滚动和 Yazi 启动。记录未验证项目并更新四份交接文档。保留现有配置、Git 历史与本地安装程序。未获新授权不得合入 main、发布版本、改标签或上传二进制。

---

以下为此前交接，路径、基线与权限只适用于相应历史任务。

# Lumen · Rune 单前端交接 · 2026-12-28

后续开发从最新的 `origin/main` 创建短期分支，见[贡献指南](CONTRIBUTING.md)。`refactor/rune-only-20261228`、代码提交 `f56aa4a` 与整合候选 `443b352` 供追溯。Iced 开发版已弃用，只有明确需要历史对照时才运行 `npm run test:iced`。旧 Ubuntu 字形问题仍未修复，不再是 Rune 测试项。

## 新机器启动

~~~sh
git clone --branch main git@github.com:Y-Deng/lumen-terminal.git
cd lumen-terminal
git merge-base --is-ancestor f56aa4af49b1d8e66d2fabe00c605e96959996e5 HEAD
git switch -c feature/rune-work origin/main
~~~

确认祖先检查返回 0 后再开发。配置工具链后执行 `npm run check` 和 `npm test`。平台运行资源另行准备。

## 合并前本地环境与离线恢复

本机目录 `W = C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/work/ro1228`。`W/src` 为本轮工作区，`W/accepted/Lumen-Rune.exe` 是本地验证程序，需保留整个目录。沿用 `0.1.0-alpha.12.integration.1`，请以 Git 提交和 [RO3](EVIDENCE.md) 的校验值识别。未跟踪的运行目录、缓存、测试数据和个人配置不在源码提交内。最终 Git 状态和备份核对以 `W/receipt.json`、`W/logs/final-*.log` 为准。

已有工作区可在 PowerShell 7 下复用本机缓存。其他机器需 Git、Node 22+、rustup、Rust 1.91.1 和 1.99.1 及平台工具链。首次联网构建由 `npm run rune:prepare` 准备固定框架。

~~~powershell
Set-Location C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/work/ro1228/src
git status --short --branch --untracked-files=all
git merge-base --is-ancestor f56aa4af49b1d8e66d2fabe00c605e96959996e5 HEAD
$env:CARGO_HOME=(Resolve-Path ../../ri1228/cargo).Path
$env:RUSTUP_HOME=(Resolve-Path ../../ri1228/rustup).Path
$env:CARGO_TARGET_DIR=(Resolve-Path ../target).Path
npm run check
npm test
npm run lint
~~~

在获得传递授权且拿到本地源码备份后，可在另一台机器的空目录还原。该克隆的 origin 是本地文件，不能代表 GitHub 状态。框架缓存和运行资源需另备。

~~~sh
git clone --single-branch --branch refactor/rune-only-20261228 --no-tags ./lumen-rune-only.bundle lumen-review
cd lumen-review
git fsck --full --no-dangling
git log -3 --oneline
~~~

## 下一步

1. 按 [Linux 指南](platforms/linux/README.md) 在 Ubuntu x86_64 上复验包、安装脚本、Neovim、Yazi、退出和中英文输入。按 [macOS 指南](platforms/macos/README.md) 验证签名、Metal、PDF 与退出。当前只有模拟装配和脚本检查。Windows 仍需物理输入法选词、真实显示器和在线服务测试。
2. 优先核对 Rune 的鼠标选区和 Lcode 双向跳转需求，新增实现放在 Rune 和共享层。保留已有设置路径，避免影响历史安装。
3. 后续 PR 均以 `main` 为目标。自动 CI 检查 Rune 与共享库。保留整合提交的双亲历史及旧版标签。

## 下一位 Agent 可直接使用的提示词

> 从 Y-Deng/lumen-terminal 最新的 origin/main 创建独立开发分支。先读项目工作约定及 TASK.md、STATUS.md、EVIDENCE.md、HANDOFF.md 的 RO1–RO4 当前部分。检查工作树、未跟踪文件及 HEAD 是否包含 f56aa4af49b1d8e66d2fabe00c605e96959996e5 和原整合候选 443b3525c82974b86a26fd12dc6f695a1161ad4a。Rune 是唯一开发前端，Iced 已弃用，只能按需手动对照。先在可用的 Linux 或 macOS 原生环境执行对应平台指南的构建和验收，Windows 可复核物理输入法、鼠标和 Lcode 交互。隔离运行目录和个人配置，不得将模拟、语法或历史结果写成原生通过。无可用环境则记录缺项。只在独立本地工作分支修改和提交，未经用户进一步确认禁止推送、创建或合并远程 PR、改标签、删分支或发布。用四份文档记录真实命令、退出码、证据、未解决项和合并建议，并用中文汇报。

---

# 历史交接 · 整合候选 443b352

以下内容仅供追溯旧环境。旧优先级、命令、分支和提示词已由上方内容替代。

**远程主线尚未更新。** 当前候选仅在本地 `feature/rune-integration-20261228`。代码合并提交 `d6d2537f886affee93c71b178e77358d7277a2a1`，第一父 M = `e92568cfe7de93eeafd841face334f029f6fd0ac`，第二父 R = `b8f562eaf434e06b14aafcd1cc57b8b8c516a957`。R 对应原标签 `rune-v0.1.0-alpha.12`。文档提交在代码提交之后。版本 `0.1.0-alpha.12.integration.1` 是未发布的开发标识。

## 现场与恢复

- 根目录 `C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze`。原仓库 `outputs/lumen-terminal` 保持 `experimental/rune`，不要在其中继续整合。`work/ri1228/src` 是候选，`work/ri1228/main` 为只读使用的 detached M 对照，保留便于复测。`work/ri1228/logs` 存放命令、日志和完整差异，`work/ri1228/accepted` 是本轮实测目录。中间构建不要当成最终程序。
- 合并后原树和候选均无未提交或未跟踪的源码，文档提交仅包含根目录四份文件。生成的 `src/runtime/` 受忽略规则保护，编译目标、运行目录、日志、测试样例和恢复检验留在仓库之外。最终工作区状态查 `logs/final-status.log` 与 `logs/final-source.txt`。
- 不采用整合结果时直接使用原工作区或既有 alpha.12 程序即可。要检验旧源码，在新的空位置运行 `git worktree add --detach <新目录> <M或R的完整SHA>`。无需重置或删除分支。原始源码和固定 Rune 依赖备份在 `outputs/backups/lumen-terminal-0.1.0-alpha.12-b8f562e`。旧包与个人设置不属于 Git 备份。
- 本次整合备份的约定位置为 `work/ri1228/lumen-integration.bundle`，核对同目录 `receipt.json` 和 `logs/final-bundle-*.log`。只覆盖候选及可达历史。把经允许传递的 bundle 放在新机器空父目录下，按下面的命令还原。由 bundle 克隆产生的 origin 指向本地文件，不能用它判断 GitHub 是否前进。直接从 GitHub 拉取目前尚无此候选。

~~~sh
git clone --single-branch --branch feature/rune-integration-20261228 --no-tags ./lumen-integration.bundle lumen-review
cd lumen-review
git log -2 --format='%H %P %s'
git status --short --branch --untracked-files=all
git fsck --full --no-dangling
git merge-base --is-ancestor e92568cfe7de93eeafd841face334f029f6fd0ac HEAD
git merge-base --is-ancestor b8f562eaf434e06b14aafcd1cc57b8b8c516a957 HEAD
~~~

## 建议顺序

1. 在 Ubuntu 24.04 上用同一镜像及相同字体对照 M 和候选，详见下文。若 M 同样失败，另开短期修复分支处理。若仅候选失败，视为整合回归。两边都通过则保留证据，不改断言。
2. 在已登录桌面的 Mac 上运行原生包验收。Windows 如需补验，优先真人操作中文候选选择，然后是独立 dev.22 装配和完整 Iced GUI。不要复用已有结果目录。
3. 可先进行本地代码审查。仅在明确授权后将候选推到同名新分支并开向 `main` 的 PR。若主线前进，先比较两侧新增提交，在独立工作区合入新的主线并重测，禁止强推。建议保留合并历史，避免 squash 或 rebase 让 R 失去祖先关系。合入后以远端 main 实际可达性复查，Windows/macOS 共同从更新后的 main 开 `feature/*` 或 `fix/*`。CI 触发范围见 [CONTRIBUTING](CONTRIBUTING.md)。保留 `experimental/rune`、`iced-linux`、`deprecated-tauri` 和 Draft PR #1。其他分支也不自动清理。

## 在另一台机器复测

需要 Git、Node 22+ 和 rustup。首次准备需要获取固定的框架及 Cargo 依赖。Ubuntu 按 [CI](.github/workflows/ci.yml) 准备 pkg-config、libfontconfig1-dev、libxkbcommon-dev、libwayland-dev、libx11-dev、libx11-xcb-dev、libxcb-shape0-dev、libxcb-xfixes0-dev、poppler-utils。记录原始镜像、字体和区域设置，先不要安装替代字体掩盖问题。以下为待执行命令，须在唯一的新检出目录中运行。

~~~sh
rustup toolchain install 1.91.1 1.99.1 --profile minimal --component rustfmt --component clippy
M=e92568cfe7de93eeafd841face334f029f6fd0ac
out=$(mktemp -d)
git worktree add --detach "$out/main" "$M"
uname -a
fc-match 'Noto Sans Mono CJK SC'
fc-list > "$out/fonts.txt"
for tree in "$out/main" "$PWD"; do
  sha=$(git -C "$tree" rev-parse HEAD)
  (cd "$tree" && CARGO_TARGET_DIR="$out/target-$sha" cargo +1.91.1 test --locked -p lumen-iced --bin lumen-iced widget::grid_text::tests::ascii_runs_retain_each_glyph_at_fractional_zoom -- --exact --nocapture) > "$out/$sha.log" 2>&1
  echo "$sha exit=$?"
  tail -n 18 "$out/$sha.log"
done
npm run build
npm run check
npm test
npm run lint
cargo +1.99.1 fmt --manifest-path apps/lumen-rune/Cargo.toml --check
cargo +1.91.1 fmt --all --check
node tools/check-architecture.mjs --rune
node --test tools/opencode/patches.test.mjs
cargo +1.91.1 check --workspace --all-targets --locked
cargo +1.91.1 test --workspace --locked
cargo +1.91.1 clippy --workspace --all-targets --locked -- -D warnings
~~~

确认每次实际运行 1 个目标测试。若失败，围绕 `apps/lumen-desktop/src/grid_text.rs::shape` 在独立诊断分支记录第一个不匹配的缩放、实际字体、字形数、基线、物理坐标和缓存键。保留 1.0 在内的所有断言。

macOS 另需 Xcode Command Line Tools 和 Python 3.12+。在新的检出中准备同样两套 Rust 工具链，然后执行以下命令。查看签名、中文文件名、PDF 两页、局部公式与 Zen、Yazi 分屏及退出证据，并记录实际 GPU 后端。仅启用 Metal feature 不能证明运行使用了 Metal。

~~~sh
macout=$(mktemp -d)
python3.12 platforms/macos/package.py "$macout/Lumen Rune.app"
plutil -extract LumenBuildVersion raw "$macout/Lumen Rune.app/Contents/Info.plist"
python3.12 platforms/macos/verify.py "$macout/Lumen Rune.app" "$macout/acceptance"
open "$macout/Lumen Rune.app"
~~~

Windows 可在本机 `work/ri1228/src` 下用 PowerShell 7 设置 `$env:RUSTUP_HOME=(Resolve-Path ../rustup).Path` 和 `$env:CARGO_HOME=(Resolve-Path ../cargo).Path`，以新的 `CARGO_TARGET_DIR` 重建。参考 [Windows 装配与验收](apps/lumen-rune/README.md#源码复现)，原版运行目录相对于这里是 `../../../outputs/Lumen-Rune-0.1.0-alpha.12-windows-x64`。真实输入法要单独检查拼音选词、更换候选、取消、连续提交和英文快捷键，记录有无重复或丢失。

## 下一位 Agent 可直接使用的提示词

> 继续审查 Y-Deng/lumen-terminal 的本地分支 feature/rune-integration-20261228。先读 AGENTS.md、TASK.md、STATUS.md、EVIDENCE.md 和 HANDOFF.md 的当前整合部分。确认候选包含合并提交 d6d2537f886affee93c71b178e77358d7277a2a1，第一父 e92568cfe7de93eeafd841face334f029f6fd0ac，第二父 b8f562eaf434e06b14aafcd1cc57b8b8c516a957。先核对 Git 根、远端地址、工作区和真实 GitHub 主线，bundle 的 origin 是文件路径。只使用可用环境。优先按 HANDOFF 复现 Ubuntu scale 1 的 Iced 字形测试，再做 macOS 原生包、Metal、中文、PDF、局部预览、Zen 和 Yazi 验收。Windows 补真实输入法候选选择。若可复现，请用独立本地分支、隔离构建目录和最小测试定位并修复，基线故障单独提交。禁止放宽检查、覆盖既有配置或运行包、修改标签、删除分支、推送、创建或合并远程 PR、发布。保留原工作区、历史证据和 Draft PR #1。把命令、退出码、日志、测试计数、失败与缺项写回四份文档，用中文汇报可否进入合并。未实测的平台不得标为通过。

---

# Rune 主线交接（以下为 M 的历史记录）

新功能从 `origin/main` 创建短期分支，优先修改 `apps/lumen-rune`。终端模型、媒体处理、平台接口和 Neovim 集成在两个前端之间共享。Iced 兼容代码位于 `apps/lumen-desktop`。

## 复现

1. 按 [贡献指南](CONTRIBUTING.md) 准备 Node、Git 和两套 Rust 工具链。运行 `npm run build`、`npm run check` 和 `npm test`。
2. 用 `cargo test --workspace --locked` 检查完整根工作区，包括 Iced。每次修改共享依赖都检查两个 Cargo.lock。
3. 在 macOS 上按 [打包及验收步骤](platforms/macos/README.md) 使用新的输出目录，避免覆盖现有应用和验收记录。
4. Windows 的打包流程见 [Rune 指南](apps/lumen-rune/README.md)。[STATUS](STATUS.md) 记录还需要实机验证的项目。

## 可追溯版本

- 合并前的默认分支为 `6f9a1e6`。两个来源分别为 [Rune alpha.8](https://github.com/Y-Deng/lumen-terminal/tree/d757bd67b79487a1f8e0d032fe7f95e38a04cd44) 和 [macOS 运行包](https://github.com/Y-Deng/lumen-terminal/tree/2bb54d9c8b1a6d7ed2b14e85005c91ff0f8211a2)。
- 旧的 Iced dev.22 资源基线为 `c477d9a`。切换主线保留历史分支与标签。构建目录、运行包和本地验收截图不在 Git 中。
