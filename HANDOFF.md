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
