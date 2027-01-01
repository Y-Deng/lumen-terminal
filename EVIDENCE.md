# Rune alpha.20 · Windows x64 · 2027-01-01

本轮证据目录 W 相对长期工作区是 `../../work/gui20`，只保存在本机。命令摘要略去本地的 Lumen-Build.ps1 启动器，所有安装、插件状态、测试与卸载均指向专用目录。以下通过的命令退出码为 0，负向用例单独标注。

## E20-1

基于 c4752fc，在 feature/rune-alpha20 构建程序提交 `ef7b55d83c84ca88f093e3c7e0745b8e9b91f24a`，树 `071f24dbec736998f4a97989a4987b4f82e428ca`。Windows 10.0.26300，PowerShell 7.7.0，Python 3.12.13，Rune 521264d，使用已校验的 LUMEN_RUNE_CHECKOUT、LUMEN_RUNE_SHARED_INPUT 与共享 target。测试和开发配置关闭调试信息，CARGO_NET_OFFLINE=true。

| 范围 | 命令 | 本地证据 |
|---|---|---|
| 工作区 | `cargo +1.91.1 test --offline --locked --workspace` | shared-final.log，148 通过，4 忽略，含两个计时基准、Poppler 夹具和下文单跑的真实 Yazi |
| 代码质量 | `cargo +1.91.1 clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo +1.91.1 fmt --all --check`、`cargo +1.99.1 fmt --manifest-path runtime/rune-build/Cargo.toml --check` | lint4.log、fmt4.log、fmtrune.log |
| 依赖和组件 | `node tools/check-architecture.mjs --rune`、`node --test tools/opencode/patches.test.mjs platforms/windows/components.test.mjs` | arch.log、node.log，架构检查及 5 项 Node 测试通过 |
| Rune 发布构建 | `pwsh -NoProfile -File apps/lumen-rune/build.ps1 -Offline` | release.log，Rust 1.99.1，49 通过、1 忽略。上游存在弃用及未使用导入警告 |
| 安装器 | `npm run setup:windows -- --offline --cache ABSOLUTE_CACHE --output OUT` | setup.log，重复执行的发布测试不叠加计数 |

初期 GUI 探针超时或卡在静态帧（firstgui.log、gui3/failure.txt、gui4/frame.txt）。改为让探针只在自身可见的测试窗口上触发尺寸变化，等待有效截图。gui5 的状态断言通过，但人工检查发现图像没有显示，改成直接绘制解码像素并复查 gui6 和最终安装版。lint3.log 的 Clippy 检查曾因测试模块后出现新函数返回 101，调整顺序后重跑通过。

## E20-2

Inno Setup 6.4.3 两次使用 `/ISOLATED=1 /NOICONS /VERYSILENT /SUPPRESSMSGBOXES /NORESTART` 和单独的 /DIR，分别指定 core 和 core,nvim,yazi,lcode。固定组件含 Neovim。两次安装返回 0，见 core-install.log、full-install.log。清单 sourceDirty=false，程序和 SDK 归属 E20-1 的源码提交。之后 5e97fd2 追加验收脚本，不改动安装内容。

- `python platforms/windows/plugin-sdk.py FULL OUT` 打包，sdk-archive.log。解压后 621 项，含 sdk.json，本机检查器、SDK、文档和依赖许可文件按索引核对。Windows x64 下用 Python 隔离模式执行 SDK，测试工程在源码树和安装目录之外。插件源码目录中额外放入 unused.py，输出只有 plugin.json 和 view.gui.json。
- `pwsh -NoProfile -File tests/plugin-editor/gui.ps1 -Runtime FULL -Python PYTHON -Sdk SDK -Results NEW_DIR`，第二次加 `-ProcessView`。纯 GUI 运行时启用 LUMEN_GUI_ONLY=1，另一组为可信 Python 插件调用 display.gui。分别从真实 PowerShell 运行 `lumen plugin run labboard`，控件通过应用内键盘探针测试。两组 gui.json 内容相同，主图、公式和表格可见，Muon 将 4 条记录筛到 1 条，Tab 切到第 2 页并清空筛选，Esc 返回同一个窗格 1。插件退出码 0，移除成功。记录在 gui-standalone、gui-process，各自包含 panel.png、filter.png、page.png。两张 filter.png 的 SHA-256 同为 `dd49d3b90dde802c51cd11c3cd0ca2b56887112edea6b9beddb8a11946669d97`，没有断言不同窗口尺寸的截图全部相同。
- `python tests/plugin-editor/sdk_lifecycle.py CORE SDK NEW_DIR`，gui-lifecycle.log、gui-lifecycle/checks.json。20 项通过，7 项预期返回 1。SDK 与安装版分别拒绝 editor.write 越权和 execute 动作。拒绝 GUI 更新为 Python，旧版仍可回退。禁用、卸载后均不能启动。
- 两次执行 `pwsh -NoProfile -File platforms/windows/test-plugins.ps1 -Runtime RUNTIME -Results NEW_DIR -Python PYTHON`，核心安装加 `-CoreOnly`。撤销 display 后进程不再获得该授权，拒绝未声明的 editor.write，恢复 display 生效。GUI-only 拒绝进程插件。并发运行保护、退出码 23、授权清理、数据保留、升级、失败升级、回滚和卸载如预期。见 lifecycle-core.log、lifecycle-full.log。两个 freeze 目录共 14 份快照，每份含 15 个宿主文件。所有快照 SHA-256 同为 `ec804b8427fe0d7c5f65507385534ca5b78f29675be74a12994493e9b252babd`。

## E20-3

本机真实 Rune 通过 RTX 5060 Ti / DX12 运行。使用专门的临时测试环境与回环服务，不使用个人模型账户。

- `python tests/plugin-editor/test_bridge.py`，LUMEN_TEST_NVIM 指向核心安装。editor.log 中 8 项通过，100 次选区请求 P50/P95/P99 为 29.91/53.19/68.12 ms，仅为本机本次样本。
- `pwsh -NoProfile -File tests/plugin-editor/windows.ps1 -Runtime FULL -Python PYTHON -Results NEW_DIR`。首次在 VISUAL 状态等待 GPU 截图超时，见 science/failure.txt、science.log，退出 1。调整测试脚本使两类探针都能触发自身窗口重绘，未修改已装程序。复测 science2.log、science2/verified.json 通过。选中 2, 4, 6, 8，统计浮窗返回均值 5，寄存器写回，文件未改，回到原窗格，媒体与 Shell 已释放。
- `node apps/lumen-rune/typeset-smoke.mjs CORE NEW_DIR --editor-only`，preview.log。Markdown 5，TeX 8，编辑公式时 7，离开恢复 8，分屏及换行均为 16。
- `node apps/lumen-rune/typeset-smoke.mjs FULL NEW_DIR --interactions-tabs`，lcode.log 与 lcode/interactions.json。Lcode 跳至 report.md 第 3 行第 5 列，保留未保存缓冲区，返回前后回复定位一致，追加选区和路径测试通过。
- LUMEN_TEST_RUNTIME 指向完整安装，`cargo +1.91.1 test --offline --locked -p lumen-launchers --test yazi_shell -- --ignored --nocapture`，yazi.log。ConPTY 下实际执行 Yazi，q 和 Q 在含中文的路径中均符合预期。
- 从完整安装目录注册示例 Pi，第一次 `lumen plugin run pi --setup` 因默认离线 npm 缓存缺 yaml 包失败（setup-pi.log，退出 1）。使用已有 Pi 项目依赖缓存后成功（setup-pi2.log，1.12.0）。停止测试状态下的 Lcode 后用 `node apps/lumen-rune/typeset-smoke.mjs FULL NEW_DIR --pi` 验证，pi.log 与 pi/interactions.json 记录跳转至同一位置、保留未保存内容和回复位置。设置 LUMEN_PLUGIN_DATA 后 `python tests/pi/test_pi.py` 7 项通过，含本地 RPC。随后恢复该状态下的 Lcode 并移除 Pi，见 unregister-pi.log。

## E20-4

本机长期工作区的上一级 outputs 中保留以下交付物。二进制仅在本地，两个包都有同名 .sha256 文件。再次核对原有 alpha.16 至 alpha.19 安装器与各自校验文件，四份都一致，见 W/original-installer.sha256。

| 文件 | 字节 | SHA-256 |
|---|---:|---|
| Lumen-Setup-0.1.0-alpha.20-windows-x64.exe | 183100415 | `4fb0c7c4af5c9eb2cb152b9f9859124433ef81ab9912250d43c3d842114bd06e` |
| Lumen-Plugin-SDK-0.1.0-alpha.20-windows-x64.zip | 1723442 | `6d55018e400fab52269fabb11f5e916ef0f3e1028ceb28a40467c2798a35bb1e` |

独立测试生成的两文件示例目录移至 outputs/Lumen-Labboard-alpha.20。在 Lumen 中通过 `lumen plugin install ABSOLUTE_PATH` 安装，通过 `lumen plugin run labboard` 打开。测试没有向个人安装注册插件。

所有 GUI 回归之后逐个重算安装文件 SHA-256。核心安装 7913 个文件一致，缺少的 716 项恰为 components.json 中未选择的 Yazi、Lcode 项。完整安装 8629 项全部一致，见 core-verified.json、full-verified.json。仅针对这两次隔离安装调用卸载器，均返回 0，安装路径已消失，见 full-remove.log、core-remove.log。独立 SDK 解压副本按 ZIP 逐项核对后回收，保留 sdk-verified.json。未动个人安装和旧包。

---

以下为历史记录。

# Rune alpha.19 · Windows x64 验证记录 · 2027-01-01

本轮本地证据目录记作 `W`，相对长期工作区为 `../../work/host19`。安装程序在 `../Lumen-Setup-0.1.0-alpha.19-windows-x64.exe`，另有同名 `.exe.sha256`。日志、发行资产和临时路径不进入 Git。命令从本分支仓库根执行，RUNTIME、PYTHON、OUT 分别代指隔离安装根、Python 解释器和不存在的结果目录。复测请使用新的输出路径及独立 LUMEN_PLUGIN_STATE。

## E19-1

本地分支 `refactor/plugin-host-alpha19`，基线 `de56cf6`，生成二进制的源码提交 `e3bee06fb326065bbf93cc8ba7757b07de6e7ab9`，Git 树 `0d33a13a8d9b9aeaafdfdfffce33201bbb118d9b`。manifest.json 记录 sourceDirty=false。后续只有交付文档变化。Windows 10.0.26300 x64、PowerShell 7、Node 24.19.0、Python 3.12.13、Neovim 0.12.6、RTX 5060 Ti / DX12，Rune 源码固定在 `521264d37095fc50112d955e08dfcfebd3f56433`。以下成功命令退出码均为 0。

| 范围 | 命令摘要 | 结果和 W 内证据 |
| --- | --- | --- |
| 共享工作区 | `cargo +1.91.1 test --offline --locked --workspace` | 145 通过，4 忽略，含宿主 20 项，shared4.log。Yazi 后单独运行，余下为两个计时测试和 Poppler 外部夹具 |
| 边界和静态检查 | `node tools/check-architecture.mjs --rune` 与 `cargo +1.91.1 clippy --workspace --all-targets --locked --offline -- -D warnings` | arch-final.log、clippy.log |
| 发行装配 | `node --test tools/opencode/patches.test.mjs platforms/windows/components.test.mjs` | 5 通过，node.log |
| Rune | `pwsh -NoProfile -File apps/lumen-rune/build.ps1 -Offline` | Rust 1.99.1 release 测试 49 通过，1 个 CPU 基准忽略，build4.log、setup.log 两次运行不重复累计 |
| 安装器 | `npm run setup:windows -- --offline --cache ABSOLUTE_CACHE --output OUT` | setup.log、build-scope.json。生成时使用本地既有下载缓存和 LUMEN_RUNE_CHECKOUT。安装包 182733137 字节，SHA-256 为 `4fdf5c706785a58d638e484e05d76ceb2f38843b3bb4a61a38c32942c6907dec` |

回归过程中曾出现 Store 初始化缺少 policy（first.log，E0063）、Program::Child 与 navigation 尚未接入（build-init.log、release2.log，E0599、E0433）以及 rustdoc 缺少 OUT_DIR（shared3.log），这些构建未用于交付。完成接口迁移和构建输入准备后重跑了上表各项。Windows 环境创建目录联接受限，改为从核实过的上游检出生成本地构建输入。没有改写原检出。

## E19-2

安装器用 `/ISOLATED=1 /NOICONS /VERYSILENT /SUPPRESSMSGBOXES /NORESTART` 指定不同的 /DIR，分别选择 core 和 core,nvim,yazi,lcode。两个进程均为 0，见 core-install.log、full-install.log。两种安装分别运行 `pwsh -NoProfile -File platforms/windows/test-plugins.ps1 -Runtime RUNTIME -Results OUT -Python PYTHON`，核心版补 `-CoreOnly`，均为 0。

- 先读取 Lumen-Rune.exe、bin 下全部程序及 sdk，再在安装目录以外创建带中文和空格路径的 counter 插件。拒绝 API 99 的首次安装，核对清单并显式安装兼容的 1.0.0，停用、启用、配置 cm，升级 2.0.0 后保留配置。拒绝 API 99 的 3.0.0 后仍可运行 2.0.0。回滚 1.0.0 成功。模拟崩溃返回预期码 23，双实例运行时阻止更新和删除。退出后可卸载，授权已清理，独立数据保留，移除后命令不可用。见 lifecycle-core.log、lifecycle-full.log。
- 两种安装的 freeze-core/ 和 freeze-full/ 均有 baseline、installed、updated、failed-update、rolled-back、removed 六份 JSON。共 12 份，每份含 13 个文件，快照本身的 SHA-256 全部为 `6ac3b6d585717d643dbfd1f58477489efc4498bf83fd3c2b6407b1dfe6740bac`。其中 Lumen-Rune.exe 为 `e730a6406b5ba3d05a4bd03af4ddd3dc50951cc35cc75a2b8ed87cfe331473a3`。脚本没有调用编译器或修改安装树。

## E19-3

下列回归均通过，退出码 0。客户端使用隔离状态和本地测试数据，无个人账号或付费调用。

- `python tests/plugin-editor/test_bridge.py` 指向核心安装的 Neovim，8 项通过，editor.log。100 次选区请求 P50/P95/P99 为 21.00/28.63/30.94 ms，仅为此次样本。
- `node apps/lumen-rune/typeset-smoke.mjs RUNTIME OUT --editor-only` 在无 Lcode、Yazi 组件的核心安装中运行。Markdown 5、TeX 8 个矢量预览，进入公式变 7、离开恢复 8，分屏及换行后 16。退出无残留，preview.log。
- `pwsh -NoProfile -File tests/plugin-editor/windows.ps1 -Runtime RUNTIME -Python PYTHON -Results OUT` 在完整安装中实际选区并启动统计浮窗。结果写回寄存器，modified=false，浮窗剩余 0，预览目录与 Shell 正常释放。见 science.log、science/editor-result.json、science/plugin-result.json。
- 同一 smoke 脚本以 `--interactions-tabs` 验证 Lcode。通过 `lumen plugin install` 独立安装示例 Pi，使用离线 npm 缓存 `lumen plugin run pi --setup`，停用 Lcode 后以 `--pi` 验证 Pi 1.12.0。两次均跳到 report.md 第 3 行第 5 列，未保存缓冲区保持原状，追加选区与路径保留原草稿，返回时 before 和 after 相同。见 lcode、pi 各目录 interactions.json 与截图。随后恢复测试状态下的 Lcode，`python tests/pi/test_pi.py` 7 项通过（pi-unit.log），移除测试 Pi（unregister-pi.log）。
- `LUMEN_TEST_RUNTIME` 指向完整安装，`cargo +1.91.1 test --offline --locked -p lumen-launchers --test yazi_shell -- --ignored --nocapture` 通过真实 ConPTY 验证 q/Q 在中文路径下切换和保留父 Shell 目录，见 yazi.log。

## E19-4

GUI 回归后按安装清单重新核验 SHA-256，核心版已选文件 7911 个一致，716 个未选，完整版 8627 个一致，见 core-verified.json、full-verified.json。仅卸载两套隔离测试实例，均返回 0，见 core-remove.log、full-remove.log。交付目录复核 alpha.16、.17、.18 三份旧安装器与 prior.sha256 一致。没有向远程写入。未进行 macOS 或 Linux 原生测试。

---

以下为历史记录，版本、验证和授权仅适用于当时的任务。

# Rune alpha.18 · Pi 验收记录 · 2026-12-31

Windows x64 10.0.26300，RTX 5060 Ti（Rune wgpu DX12），PowerShell 7，Node.js 24.19.0，npm 11.17.0（Pi 安装）和 11.18.0（宿主打包），Python 3.12.13，Neovim 0.12.6。W 表示本机仓库外的 `../../work/pi18/`，仅保留本机复验材料。下列通过的命令退出码均为 0。供应商请求由回环服务接收，未登录个人账号。

## P1 版本与交付

- 本地 `feature/pi-client` 基于 `df2240caa77e06873f1c3456de794083941425bb`。实现 `9a50c11`，修正及验收代码 `095a023671a6271e864805395662276907f7afe8`，安装清单源码树 `df88dd7f4e35a303b27155d44e6db49511c7a01d`，sourceDirty 为 false。后续说明文件另行提交。没有推送、标签或远端发行。
- `npm run setup:windows -- --offline --output W/out2` 使用预备缓存，日志 `W/out2.log`。验收后将生成的程序及同名 .sha256 移到 `../Lumen-Setup-0.1.0-alpha.18-windows-x64.exe` 及其旁边。共 182,777,135 字节，未签名，SHA-256 为 `3716cb2f691f21f97c7a984456a7acf1b0015652b63895e35f36f6ea4a479fff`。同目录 alpha.16 和 alpha.17 安装程序的摘要均与各自原校验文件相符。
- 安装程序包含插件源码与 npm 锁文件。注册并显式执行 `lumen plugin run pi --setup` 才准备 Pi 引擎。首次要联网或有完整缓存。复现步骤见 [Pi 指南](docs/plugin-development/pi.md)。

## P2 编译与回归

- `cargo +1.91.1 test --workspace --locked` 默认并发时 4 个预览测试超时，退出 101，见 `W/shared.log`。设置 `RUST_TEST_THREADS=2` 后原命令 142 通过，4 忽略（计时、重放、Poppler、Yazi），见 `W/shared2.log`。没有据此判定并发延迟问题已修复。
- `cargo +1.91.1 clippy --workspace --all-targets --locked -- -D warnings` 通过，见 `W/clippy.log`。`pwsh -NoProfile -File apps/lumen-rune/build.ps1 -Offline` 与最终安装器构建各运行 Rune 相关测试 49 通过、1 忽略，见 `W/rune2.log`、`W/out2.log`。
- `node --test tools/opencode/patches.test.mjs platforms/windows/components.test.mjs` 5 通过，`node tools/check-architecture.mjs --rune` 通过，见 `W/node.log` 和 `W/arch.log`。

## P3 真实引擎与编辑器

- `W/ship-engine.log` 记录首次安装 121 个 npm 包，禁用安装脚本，校验 Pi 1.12.0。指定隔离的 `LUMEN_PLUGIN_DATA` 后运行 `python tests/pi/test_pi.py`，7 项全通过，包含实际 Pi RPC 在临时工程读文件、流式中文、中止、恢复会话、新建会话、切换模型及显式 Agent 写文件。最初取消请求产生连接中断日志，随后新增切换用例暴露 `KeyError: model`，见 `W/unit1.log` 和 `W/unit3.log`。按引擎实际返回的 data 结构修正后复验通过，见 `W/unit4.log`。
- 设置 `LUMEN_TEST_NVIM` 指向随附程序，运行 `python tests/plugin-editor/test_bridge.py`。首次在默认临时目录 5 个错误，改用短路径 TEMP、TMP 后重测，新增双接收端测试后 8 项全通过。包含指定接收端、拒收和过期、重启后旧目标、中文位置、一次性返回、本地 Lcode 兼容测试。见 `W/bridge.log`、`W/bridge4.log`。100 次选区请求 P50/P95/P99 为 45.86/51.81/54.37 ms，仅是该组桥接测试。

## P4 Windows 安装与窗口验收

- 早期探针在主动清缓存后过早截图，出现空白，已调整为等待可见票据绘制。先用 `9a50c11` 的候选安装器运行 `/ISOLATED=1 /COMPONENTS="core"`，doctor 确认未装 Lcode。Pi 浮窗和标签页两轮均通过，见 `W/ship.log`、`W/doctor18.log`、`W/ship-float.log`、`W/ship-tabs.log`。
- 最终 `095a023` 安装器以 `/ISOLATED=1 /NOICONS /COMPONENTS="core,nvim,yazi,lcode"` 装入 W/final。逐项核对 manifest.files 中的 8,626 个 SHA-256，全部相符。未指定 LUMEN_PYTHON，注册随包插件，复用已验证的隔离引擎。doctor、重复 setup、禁用 Pi 后拒绝启动、重新启用均符合预期。见 `W/final.log`、`W/verified.log`。
- 停用 Lcode 后运行下列前两项，重新启用 Lcode 后运行第三项。APP 指隔离安装目录。每项均通过，见 W 下同名 .log 及结果目录中的 interactions.json。

~~~text
node apps/lumen-rune/typeset-smoke.mjs APP W/final-float --pi
node apps/lumen-rune/typeset-smoke.mjs APP W/final-tabs --pi --interactions-tabs
node apps/lumen-rune/typeset-smoke.mjs APP W/final-lcode --interactions-tabs
~~~

- 三轮均检查选区、拖动分屏、复制、跨目录跳到未保存的 report.md 第 3 行第 5 列，返回前后可见排版标识及位置逐项相等，草稿保留并可追加选区。Pi 两轮各只有一次测试请求，无自动提交草稿，见各自 offline/provider.jsonl。核阅 `W/final-float/return.png` 与 `W/final-tabs/image.png`，可见中文行内分式、表格及本地图片。探针还检查翻页、缓存恢复和退出时窗格预览清理。稳定帧截图不能证明逐帧都无空白。
- 两套隔离状态均执行 `plugin remove pi`，列表已无 Pi。候选和最终隔离安装卸载成功，见 `W/ship-remove.log`、`W/final-remove.log`。W 内保留测试日志、合成工程、截图及复验缓存。日常安装和凭据未用于验收。
- 本次没有验证真实提供商和 OAuth、物理快捷键或输入法、混合 DPI、长时压力、macOS 或 Linux。没有验证所有上游扩展兼容性。

---

以下为历史记录，版本、授权和验证范围均以当时为准。

# Rune alpha.17 验收证据 · 2026-12-31

本机 Windows x64 10.0.26300，NVIDIA GeForce RTX 5060 Ti，Rune wgpu DX12。PowerShell 7，Node.js 24，Python 3.12，Neovim 0.12.6。以下 W 代表本次工作区内相对仓库根目录的 `../../work/a17/`，运行结果留在本机。通过的脚本、Cargo 及 Node 命令退出码均为 0，另行标注的负例为预期拒绝。测试采用隔离状态、合成内容和本地夹具。不会把 PTY 记录、用户路径和运行包放进公开仓库。

## P1 · 可复现构建与版本控制

- 本次开始和推送前均复核 main `3b57f72186f6a7148395b2a4d3162e03adebfe65`。一个工作树，SSH origin 指向 Y-Deng/lumen-terminal。GH API 确认公开、未归档、可写，用户另行明确授权公开开发分支。范围包括宿主 73452b3、编辑器 ec35ade、Rune 和装配 c97e194、性能与测试 dd44abb、指南 f0a371a。
- `git push -u origin HEAD:refs/heads/feature/rune-plugin-architecture` 后用 `git ls-remote` 比对得到 `f0a371a9d53aa4e6500cb52427c5c666c9458f56`。卸载文件保护 39e1f59、回收时限测试 4ece448、空目录清理 917c5e4 均分别提交并推送。交付安装程序记录源码 `917c5e4797708874f804d8e823f7c0fab0369fc2`，树 `c0f2db8d14ab70a94009f267f303519a15463066`，sourceDirty 为 false。用 git ls-remote 核对上述提交。随后 e8d126d 记录性能，4764289 在 Unix 按所有者释放锁并补回归，Windows 保留 File 类型别名。验收记录另作 Markdown 提交。Windows 安装程序在更改 Unix 解锁前构建。未创建版本标签、PR 或 Release。
- `cargo +1.91.1 test --workspace --locked`，141 通过、4 忽略（W/ws5.log、ws7.log、ws9.log）。其中包含 512 个三节点依赖图、运行期租约、清单冒认、权限确认、分片导航等。两个忽略项随后通过真实 Yazi 与 Poppler 夹具单独运行（W/cwd.log、poppler.log）。另两个性能专用测试不计入通过数。
- `cargo +1.91.1 clippy --workspace --all-targets --locked -- -D warnings`（W/lint5.log、lint7.log、lint9.log）、两个工作区 fmt --check、`node tools/check-architecture.mjs --rune`（W/architecture5.log）、`node --test tools/opencode/patches.test.mjs platforms/windows/components.test.mjs` 5 通过（W/node5.log、node8.log）。Linux 打包脚本通过 node --check，macOS 的 package.py 通过 Python AST 检查。
- `pwsh -NoProfile -File apps/lumen-rune/build.ps1 -Offline` 与 Setup 内重跑 `cargo +1.99.1 test --release --locked --offline --manifest-path apps/lumen-rune/Cargo.toml`，49 通过、1 忽略，随后 release build 成功。上游 Rune 构建仍有编译警告，见 W/build5.log、setup1.log、setup2.log、setup3.log。

- [最新源码的 GitHub Actions 52949648765](https://github.com/Y-Deng/lumen-terminal/actions/runs/52949648765) 对应 `4764289431106144e2201f9c1da5dc9b7dc1302f`，工作流和全部六项作业均为 success。回读了 Ubuntu 与 macOS 的锁测试日志。后续四份 Markdown 交接文件不改变程序，CI 配置忽略纯 Markdown 更新。Windows 安装程序对应 917c5e4，不包含后来的 Unix 专用改动。
- 交接提交前核对单一工作树，无其他暂存、未跟踪或待提交源码。已审阅的改动仅为 TASK、STATUS、EVIDENCE 和 HANDOFF。核验范围包括本轮涉及的 12 份 Markdown 文档（四份交接文档只检查新段落），84 个相对路径均存在，59 处 W 证据路径可访问。历史副本沿用 Git 记录，未新建工作树。

## P2–P5 · Windows 功能

- W/guard5/verified.json 保存 `apps/lumen-rune/test-guards.ps1` 的五个窗口场景。包括 WM_CLOSE 取消与确认、最后一个 Shell 退出、手动和启动恢复 32 个标签（activeIndex 19）、交换与浮窗缩放后 PID 保持、透明按键、Kitty 负层级采样 100/100/100/0。窗格测试通过 Windows 消息与应用的测试入口驱动。
- W/headless/results.txt 对应内置 nvim.exe 执行 `--headless -u NONE -n -i NONE -l tests/neovim/<名称>.lua`。nvim_dense、nvim_image_only、nvim_lineheight、nvim_math、nvim_position、nvim_rich、nvim_math_size、nvim_layout、nvim_rune_scroll 全部通过。另用 pdflatex 和原生 PDF 解码跑 nvim_tikz （W/tikz.log），覆盖启用、光标展开、导言片段变化、语法错误与缓存清理。
- W/pdf5.log 来自 `node apps/lumen-rune/typeset-smoke.mjs RUNTIME RESULTS --pdf`，实测翻页和退出。Markdown 5 个矢量，TeX 8，进入公式 7，退出恢复 8，双分屏与换行各 16。W/float5.log 使用 --interactions，W/lc3.log 使用 --interactions-tabs，含原位复制、两种分屏、编辑器跨子目录定位 report.md 第 3 行第 5 列、保留未保存缓冲和回复锚点、选区追加到未发送的草稿。测试中使用实际 TUI 与回环模型，未验证线上账户。
- W/editor/sdk-check.log 运行 `tests/plugin-editor/test_bridge.py`，7 项通过，使用真实 Neovim 和 TypeScript 适配，另有旧桥 14 项（W/editor/legacy3.json）。100 次串行选区请求 P50/95/99 为 39.22/77.78/236.51 ms，含夹具调度，编译同时进行。不能视作键盘输入延迟。
- W/cliB.log 运行 `platforms/windows/test-plugins.ps1`，含错误 API、设置、升级、回退、故意退出 23、双实例、忙碌移除被拒绝、退出后移除和用户数据保留。W/editor/gui4/verified.json 验证设置目录、真实编辑器选区、应用键盘入口 Alt+Shift+M、浮窗显示、l 寄存器返回、源文件哈希和所有媒体目录清理。计算 n=4，均值 5，样本标准差 2.58199，按键到结果标记 524 ms。
- 实际执行 `cargo +1.91.1 test --locked -p lumen-platform --test yazi_shell -- --ignored --nocapture` 通过 q 与 Q 的父 Shell 切目录、Unicode 路径和临时文件清理。W/perf/q17c 和[采样点摘要](docs/performance/yazi-preview.json)说明系统 PATH 下图像和 PDF 切换与退出。
- 首次安装 W/post-tests.txt、第二次 W/final-tests.txt 与交付构建 W/ship-tests.txt 各 10 次退出码均为 0。完整安装运行 test-plugins、tests/plugin-editor/windows.ps1、tests/plugin-perf/yazi.ps1 -CheckDirectory -SystemOnly、typeset-smoke 默认及 --interactions-tabs、test-focus、test-guards、test-icon。只装核心时运行 typeset-smoke --pdf 与 test-guards。另在首次核心安装上通过 test-focus 和同一 SDK 示例（W/minimal-focus.log 和 W/minimal-editor/verified.json）。测试脚本各用独立结果路径，未替换日常安装。
- W/ship-yazi/result.json 的 PNG 命中 35/49，PDF 49/49，切换至文本及退出后为零。W/ship-navigation.log 记录 Lcode 回复返回、选区与草稿。W/ship-guards/verified.json 与 W/ship-core-guards/verified.json 记录布局、按键、PID、退出保护。W/ship-focus.log 记录 plain.md 32、mixed.md 69、mixed.tex 53 项，原文件不变。统计示例从快捷键到结果标记，交付版完整版用时 323 ms（W/ship-editor/verified.json），首次构建核心版用时 312 ms（W/minimal-editor/verified.json），结果均为 5 与 2.58199，源文件不变且记录了卸载。W/ship-editor/plugins.png 与 W/ship-editor/math.png 是实际窗口采样，用于核对内容和布局。
- 从 [开发教程](docs/plugin-development/editor.md) 直接提取 selection-count 的两个代码块，Python AST 解析后在核心版运行 inspect、install、doctor、disable、enable、remove、doctor，均为 0（W/docs-check.log）。此处没有直接测试该片段的 Alt+Shift+Y。完整渲染链路使用 science 示例。
- 用只声明 display 权限的独立 Python 插件执行 `lumen plugin run paper`，在真实 PowerShell 窗格收到 math、paragraph、table、plot、image、pdf 六条有正尺寸的显示消息。检查 W/sdk2/terminal/frames.json、image.png 和 pdf.png，实际窗口可见公式、粗体段落、表格、曲线、PNG 与 PDF 页面。退出 Shell 和移除插件均成功。这是安装器修正前的核心程序。
- [GitHub Actions 52943728940](https://github.com/Y-Deng/lumen-terminal/actions/runs/52943728940) 的提交为 f0a371a。回读六项结论均为 success，分别覆盖 ubuntu-24.04、macos-latest、windows-latest 的 Rune 与共享工作区。没有验证另外两个系统的真实窗口和安装程序。工作流忽略纯 Markdown 提交，后续验收文档与程序提交分开记录。

## P6 · Windows 性能

采用 `./tests/plugin-perf/windows.ps1 -Runtime RUNTIME -Results RESULTS -WindowCapture` 及 `node tests/plugin-perf/summary.mjs --window-capture RESULTS`。使用真实 PowerShell 和 Neovim 进程，按目标窗口注入消息，比较时均用 PrintWindow 读回。W/coreBench.json、W/rebaseBench.json、W/allBench.json 为安装后顺序复测，均通过脚本断言。复测使用首次安装的运行目录，两个新版主程序哈希一致，旧版与本次使用的安装程序相互独立。本轮核心与完整环境的测量针对首次安装，后续打包不应当被视作重新跑过全部性能场景，见 P7。

- 按 alpha.16 全组件、alpha.17 核心、alpha.17 全组件排序。Neovim 输入 P95 为 22.497 / 22.982 / 21.120 ms，滚动为 25.408 / 23.329 / 22.322 ms。图文连续变化 P95 为 24.402 / 24.033 / 23.518 ms。2,402 行文档收齐 204 下和 168 上，跳转到 1803 行后均有 10 个矢量和 2 张图。三个突发输入场景均为 96 个字符、96 个滚轮事件和 288 行位移，中文消息回显相同。未测试物理键盘到面板发光的全链路。
- 初测及复测存在慢样本，不作整体加速承诺。特别是复测中旧版最慢滚动 416.782 ms，完整版排版批次 P95 达 304.802 ms。分批复核结果及更早的 Yazi 进程开销见[测量文档](docs/performance/README.md)。保留 W/workerCompare/runs.txt 的原始摘要。
- 负载测试使用两个不同 ID 的插件各 32 次，8 路并发，验证自身身份、数据目录、授权文件和退出清理，64/64 完成（W/stress.log）。核心版另用无额外权限插件输出 20,000 行。W/bulkCorePlugin/test/bulk.json 记录了完整计数、后续命令及退出码 0。从按下回车到检测到写端完成标记耗时 981 ms，未测最后一帧的显示时间。

## P7 · 安装、修复与回退测试

- 使用已校验的下载缓存，在 Git 干净时运行 `npm run setup:windows -- --offline --output NEW_DIR`。独立构建目录重新装配固定版本的 Rune、34 个 LazyVim 插件与 Lcode，未从历史安装中借用依赖。只验收现有工具链和锁定缓存下的离线构建。W/setup3.log 记录测试和打包。新安装运行 `lumen doctor`、`lumen plugin doctor`，见 W/ship-installs.log。
- W/payload-vs-candidate.json 对比前两次装配，8,618 项中有 5 个哈希不同，包括 nvim-sources.pack、OpenCode 二进制和两份对应清单、components.json。最终包已重跑 Windows 功能测试。没有证明不同构建能产生字节级相同的安装程序。
- 使用 `pwsh -NoProfile -File platforms/windows/test-setup.ps1 -Setup NEW_EXE -PreviousSetup ALPHA16_EXE -Results NEW_TEST_DIR`。W/shipSetup.log 及 W/shipSetup/ 内保留 Inno 日志。在中文目录内，依次验证最小安装、增装 Yazi、故意缺失 adapter.exe 时诊断返回非零、修复、取消选装保留定制模板、完整安装、逐文件比对 8,618 项哈希。卸载后只剩新建的用户文件和在完整安装后修改的 yazi.toml。
- 使用本机原版 alpha.16 安装程序进行完整安装，另外创建 local.txt 并改动旧版 ya.exe。在原目录升级到新版核心再增装两个插件。核验旧版未改动的 yazi.exe 与 opencode.exe 已移除，改动过的 ya.exe 和自建文件在升级时保留。卸载整个程序后保留 local.txt。原 alpha.16 卸载记录仍会删除受管的 ya.exe（见 W/shipSetup/remove-upgrade.log），不要把修改过的发行文件当作用户数据存放位置。
- 本地交付文件以仓库为起点，`../Lumen-Setup-0.1.0-alpha.17-windows-x64.exe`（182,718,858 字节）及同名 .sha256，SHA-256 为 `c3a7c4caf410dcfec18e58d667be4d78fd2c14137d010c22723186a7c50734b0`。原 `../Lumen-Setup-0.1.0-alpha.16-windows-x64.exe` 保留，SHA-256 为 `be3bcd613086b8b2904e8550b1a231cabee840e97b9dcaddab4453377e7d5d0c`。未向 GitHub 上传运行文件。
- W/ship-installs.log 记录两次独立安装。程序和预览进程 SHA-256 分别为 `2625e1a886e4630d4c7b2c9ebbb6bf74777f4d9ccb997b917ecb40f2460901f6`、`e6423ed8eb65ed143007a7f1a02cd50c05ea9a7f8382258939447dc3a5526178`，与性能复测相同。W/installed-bytes.json 汇总清单中实际安装的文件，核心 7,902 项共 345,485,580 字节，完整 8,618 项共 648,298,744 字节，差约 288.8 MiB。该统计不含卸载器、清单文件本身、用户缓存与文件系统分配开销。
- 核心与完整安装的两套窗口用例结束后，分别运行独立卸载器并断言安装路径消失，均通过（W/final-removal.log）。在定制配置用例中，清理时只删除当前清单已知且哈希相符的可选文件，路径含重解析点时跳过，目录只对空目录执行移除。
- 真实窗口与编辑器用例复现时，用自建的短路径替换下方 APP、OUT、PYTHON。各 OUT 必须不同。退出码与具体日志对应 W/ship-tests.txt。图形测试应串行执行，结果目录不能占用日常配置和安装位置。

~~~powershell
pwsh -NoProfile -File platforms/windows/test-plugins.ps1 -Runtime APP -Results OUT -Python PYTHON
pwsh -NoProfile -File tests/plugin-editor/windows.ps1 -Runtime APP -Results OUT -Python PYTHON
pwsh -NoProfile -File tests/plugin-perf/yazi.ps1 -Runtime APP -Results OUT -CheckDirectory -SystemOnly
node apps/lumen-rune/typeset-smoke.mjs APP OUT
node apps/lumen-rune/typeset-smoke.mjs APP OUT --interactions-tabs
node apps/lumen-rune/typeset-smoke.mjs APP OUT --pdf
node apps/lumen-rune/test-focus.mjs APP OUT
pwsh -NoProfile -File apps/lumen-rune/test-guards.ps1 -RuneDir APP -Results OUT
pwsh -NoProfile -File apps/lumen-rune/test-icon.ps1 -RuneDir APP -Results OUT
~~~

交付包没有 Authenticode 签名。文件摘要用于完整性核对，不能验证发布者身份。用户日常安装未被替换。程序代码与最新开发分支的差异见本页 P1 和下方的 Unix 修复记录。

## 失败记录、处理及证据边界

- 首轮构建 W/build1.log 报 Option 字符串类型不一致。修正后重新构建并跑测试。编辑器早期集成有注册状态格式不一致、可视选区未就绪问题。改为明确等待 VISUAL 状态，再检查实际选区、寄存器和源码。早期截图位于 W/editor/gui1 至 gui3，不能当作通过证据。
- W/ws4.log 中 private_cache_v2 与 popup_clips 两项在固定等待后失败，改成等待结果就绪并设超时，随后两次完整工作区验证成功。较早的屏幕直接取样受遮挡影响，多轮可比较结果统一选用客户区读回。首个 SDK 探针起初在进程关闭前无法读取已打开的跟踪文件，退出后能解码，第二次 W/sdk2 在进程退出后统一核验。早期大输出测试由 Windows 阻止了临时 PowerShell 脚本，改用显式安装的无额外权限 Python 插件，没有更改执行策略。
- 首次安装流程 W/installerTest.log 退出码 1。Inno 报告卸载成功，但实际遗留 701 个受管文件。将可选文件的哈希校验挪到真正的卸载时，保留额外或已变化的文件。W/dry-remove.log 的 723 文件夹具和 W/finalSetup.log 均通过。复核发现新装整包卸载后仍有 688 个空目录，修复程序按清单从子目录到父目录尝试非递归删除，跳过重解析点。第一次空目录夹具留下空根目录，补充清理后 W/dry-final.log 的 726 文件夹具验收通过。清理过程不枚举用户目录、不递归删除用户文件。
- [39e1f59 的 Windows 作业](https://github.com/Y-Deng/lumen-terminal/actions/runs/52946761060/job/163926155299) 退出码 1，normal_ui_exit_deadline 测试的 6 秒上限从 PowerShell 启动前开始，作业记录两项约 8.08 秒。日志不足以确定启动本身占了多少时间。现在从写 PID 文件的时间起算，紧接着发出正常退出信号，并区分自然超时的退出码 24。生产代码的 1,500 ms 时限不变。本机连续三轮通过（W/owned7-1.log 至 owned7-3.log），[测试修正后的 6 项 CI](https://github.com/Y-Deng/lumen-terminal/actions/runs/52947869191) 均通过。
- [917c5e4 的 Ubuntu 共享库作业](https://github.com/Y-Deng/lumen-terminal/actions/runs/52948831746/job/163933080142) 返回 101，依赖回退后再启用时得到 registry.writer 忙碌提示。未能从 CI 日志确认具体哪个进程持有描述符。4764289 在 Unix 增加主动解锁，对同一文件保留一份重复描述符，断言所有者存活时写入被拒、离开作用域后写锁可用、旧副本关闭后新锁仍生效。Windows 继续采用原有锁行为，W/plugin9.log 中平台库 24 项通过、1 项忽略。[Ubuntu 日志](https://github.com/Y-Deng/lumen-terminal/actions/runs/52949648765/job/163936010434)和 [macOS 日志](https://github.com/Y-Deng/lumen-terminal/actions/runs/52949648765/job/163936010513)都确认原故障测试和新增的 dropping_registry_lock_does_not_wait_for_inherited_descriptors 通过。
- `Get-Counter` 无法打开 GPU 性能计数器，CIM 拒绝访问。系统级 GPU 数据不能替代单进程测量。没有真实 Linux 或 macOS 窗口证据。未做手动拼音候选、长时间压力测试和云端模型调用。
- Windows 测试使用的安装目录与中间装配目录用后回收。W 中留存日志、测试输入、截图和结果摘要供排错，未上传个人路径和原始终端记录。已核对并清理旧测试包、隔离安装和 11 个测量目录中共 13,200 个临时矢量文件，保留原始统计 JSON。Git 仅保留源码、通用夹具和可分享的测量结果。

---

以下为旧任务原始证据。不得将以往版本结果视为 alpha.17 复测。

# Rune 单前端验证 · 2026-12-28

本机 Windows x64、PowerShell 7、Node 24.19.0、Rust 1.91.1 / 1.99.1，离线 Cargo 缓存。下文 W 为 `C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/work/ro1228`。命令名对应 `W/logs/<名称>.log` 和同名 JSON（时间、工作目录、命令、退出码）。运行包、测试目录和日志均在 Git 之外。下文未另列退出码的通过项均为 0。

## RO1 · 分支和边界

- 本地 `refactor/rune-only-20261228` 的父提交 `443b3525c82974b86a26fd12dc6f695a1161ad4a` 属于原整合分支。代码提交 `f56aa4af49b1d8e66d2fabe00c605e96959996e5`，树 `ab950d68a6f13b489a90c4041e176af415aac653`。见 `code-preflight`、`code-commit`。`iced-diff` 对照父提交，`apps/lumen-desktop/src` 两侧树均为 `b98f3245193e21e3a5aec41004be28da650e0e5c`。本地原标签 `rune-v0.1.0-alpha.12` 仍指向 `b8f562eaf434e06b14aafcd1cc57b8b8c516a957`。本轮未查询远程。
- 在 `W/proof` 排除两个历史前端后，原候选 `cargo +1.91.1 metadata --offline --locked --no-deps --format-version 1` 因缺少 Iced 清单退出 101（`baseline-root`）。新树在 `W/clean` 同命令通过（`clean-root`）。旧锁直接复制到独立 Iced 工作区，初次 `--locked` 退出 101（`lock-iced`），离线解析后通过（`lock-iced-resolved`、`manual-iced`）。`lock-audit` 对照包名、版本和来源，根锁 630 → 416，Iced 独立锁与原 630 个包相同。根锁和 Rune 锁的 Iced 包数均为 0。
- `proof-prepare` 用本机 Git 克隆固定框架时 MSYS 初始化被拒，退出 128。改用已校验的 `rune-framework-521264d-shallow.git.zip` 恢复到独立目录。`clean-prepare` 核对框架 `521264d37095fc50112d955e08dfcfebd3f56433` 和输入补丁。未修改原框架。

## RO2 · 自动路径与手动回归

- `W/clean` 由 `git archive` 导出树 `41cfbb28a32b9ea466af6096722600ec5a37534c`，排除 `apps/lumen-desktop` 和 `legacy`。与代码提交仅差 CI 的稀疏检出配置（`code-preflight`）。`npm run check`、`npm run build`、`npm test`、`node tools/check-architecture.mjs --rune` 通过（`clean-check`、`clean-build`、`clean-test`、`clean-arch-ci`）。Rune 32 通过 / 1 忽略，共享 120 通过 / 4 忽略。`guard-neg` 在测试副本向 Rune 锁注入 `iced_core`，架构检查按预期退出 1。
- `W/src` 下 `npm run lint`、两套 `cargo fmt --check`、共享 `cargo check --workspace --all-targets --locked`、`node --test tools/opencode/patches.test.mjs` 通过（`lint`、`fmt-rune`、`fmt-shared`、`check-shared`、`opencode`，后者 2 项）。`pwsh -NoProfile -File apps/lumen-rune/build.ps1 -Offline` 通过（`rune-release`，优化版测试 32 通过 / 1 忽略，第三方 Rune 有编译警告）。
- `npm run test:iced` 40 通过 / 6 忽略（`manual-iced`），单独指定 `widget::grid_text::tests::ascii_runs_retain_each_glyph_at_fractional_zoom` 和 `--exact` 实际通过 1 项（`iced-glyph`）。独立 Iced Clippy 通过（`clippy-iced`）。仅 Windows。
- `ci-final` 用 Bun 解析两个 YAML，断言 Iced 仅 `workflow_dispatch`。临时检出验证首次因本地 Git 对象路径多余 CR 退出 128（`sparse.log`），改用 LF，`sparse-final` 用配置中原样的规则和代码树成功检出，确认无历史目录且架构检查通过。未发起 GitHub Actions。

## RO3 · Windows 装配与运行

- `W/clean` 重建共享启动器（`clean-launchers`）。`node platforms/windows/package.mjs <原版 Rune alpha.12 目录> <W/win-target/release/lumen-rune.exe> <W/accepted>` 完成装配，`clean-stage` 报告复用核验文件 8678 个。原始清单 SHA-256 `83d1fffc474ab193e966f87516d0293abc78c5a6353afd320e9ccd50da882500`。`W/accepted/Lumen-Rune.exe` SHA-256 `d116c37fb16d79dd7c425b4bbed5ecb08d915b780ac48d433457b8d6a69bcd1e`。传入无效的自建 Lcode 文件时按预期退出 1，未产生目标目录（`stage-neg`）。未验证自建 Bun 二进制或全新资源下载。
- 使用装配目录中的 Neovim 执行 `tests/neovim/nvim_rune_*.lua` 的 capabilities、worker、typeset、scroll、sources 五项（`nvim-<名称>`）。`node apps/lumen-rune/test-focus.mjs <W/accepted> <W/focus>` 通过 32 + 69 + 53 项，三份测试文件均未改写（`focus`）。
- `node apps/lumen-rune/typeset-smoke.mjs <W/accepted> <W/gui-lcode>` 通过（`gui-lcode`）。真实 RTX 5060 Ti / DX12 窗口，TeX 预览 8 → 7 → 8，分屏与换行均 16，离线 Lcode 5 个区域，两端退出后无遗留矢量。仅覆盖本地测试服务。

## RO4 · 其他平台验证边界

`scripts` 检查修改的 Node 脚本，`mac-scripts` 解析三个 Python 文件，`mac-fixture` 模拟 macOS 构建命令和两个目标目录。`linux-fixture` 使用 `W/linux-fixture.mjs`、合成运行资源和替代的 Cargo/strip 命令验证装配、哈希及拒绝覆盖，输出在 `W/linux1/dist`，不可运行。`linux-sh` 执行 Git Bash `-n`，MSYS 初始化报 `0xC0000022`，退出 -1073741502。未在 Linux 或 macOS 编译、安装或运行。此前 Ubuntu 的 Iced 失败见下方历史证据。

---

# 历史证据 · Rune 跨平台整合至 443b352

本轮开发标识 `0.1.0-alpha.12.integration.1`。本机根目录 `Z = C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze`，隔离区 `A = Z/work/ri1228`，命令默认在 `A/src` 执行，日志位于 `A/logs`。下表日志名省略后缀。`.log` 记录原始输出，配套 `.json` 记录命令、目录、时间、秒数及进程退出码。`$area` 指 A，最终 `$rt` 为 `A/accepted`。`$old` 指 `Z/outputs/Lumen-Rune-0.1.0-alpha.12-windows-x64`。全部运行文件及日志留在 Git 之外。只以标明的最终日志判定，临时目录 `rt`、`verified`、`candidate` 为中间构建。

## RI1 现场核对和合并

- `Z/outputs/lumen-terminal` 只有 `experimental/rune` 这一条本地分支。起点 HEAD 与其上游均为 R，初始只有这个工作区，没有修改、未跟踪文件或待处理合并、变基。见 `start-status.txt`、`start-worktrees.txt`、`start-local-refs.txt` 和 `start-op.txt`。
- `git ls-remote --symref origin HEAD` 和 `git ls-remote --heads --tags origin` 均返回 0。上游 `Y-Deng/lumen-terminal` 默认 `main`，15 个分支、33 个标签。初始 `origin/main` 为 `6f9a1e6b60176057c2a447cf009f857d6695bdb2`，相对远端为 0/47。首次使用无目标的通配 refspec 失败，`fetch` 返回 128。改用 `git -c fetch.prune=false -c fetch.pruneTags=false fetch --no-prune --no-tags --no-write-fetch-head --refmap= origin`，列出其余 13 个远端头取得对象，仅显式映射 main 和 experimental/rune。`fetch-read` 返回 0。只快进了本地跟踪引用 `origin/main`。见 `before-head`、`before-refs`、`fetched-local-refs.txt`。
- M = `e92568cfe7de93eeafd841face334f029f6fd0ac`，R = `b8f562eaf434e06b14aafcd1cc57b8b8c516a957`。`rune-v0.1.0-alpha.12` 的附注对象 `1fed8077cd093974997a419b8b436a1c7f6681aa` 剥离后为 R。共同祖先 `d757bd67b79487a1f8e0d032fe7f95e38a04cd44`。`git rev-list --left-right --count M...R` 为 2/4。主线独有 `2bb54d9` 和 M，Rune 独有 `d108251`、`b2812d1`、`b801b43` 和 R，完整图见 `fork.txt`。
- 原始 M 的独立对照位于 `A/main`，处于 detached HEAD。`git merge-tree --write-tree M R` 和在新建 `feature/rune-integration-20261228` 工作区执行的 `git merge --no-ff --no-commit R` 都返回 1，均为同三处内容冲突。见 `merge-tree`、`merge`、`unmerged-initial.txt`、`intersection.txt`。初次准备脚本的 PowerShell 变量大小写冲突在创建工作区前中止，修正后重新核验了提交图。
- `git commit` 返回 0，双亲提交 `d6d2537f886affee93c71b178e77358d7277a2a1` 的第一父为 M，第二父为 R。`code-m`、`code-r` 的 `git merge-base --is-ancestor` 各返回 0。`staged`、`unstaged`、`unmerged`、`code-check` 全为 0，未合并列表为空。`merge-parents.txt`、`merge-resolved.diff` 和 `resolved-files.txt` 可核对 46 个文件。`code-scan` 返回 0，8 个二进制和 12 份编辑器资源逐项与构建输出或源码一致。原始根锁文件、Iced 桌面及 legacy 无差异。

## RI2 十个共同修改文件

| 路径 | 合并决定与检查位置 |
| --- | --- |
| `integrations/nvim/lumen.lua` | 冲突。保留局部焦点、颜色、独立引用和缓冲区级开关。`worker.lua` 在平台实际路径检查两个程序的可执行性，`math.lua` 把该判据提供给编辑器。纯栅格与 Iced 不进入矢量工作队列。 |
| `tests/neovim/nvim_rune_typeset.lua` | 冲突。保留 7 行新增排版样例与断言，在当前系统检查两个辅助程序及后缀，缺失即报错。 |
| `apps/lumen-rune/README.md` | 冲突。保留 macOS 入口、Windows SDK、固定源码准备和装配步骤，标明旧标签和本地构建的区别。 |
| `Cargo.toml`、`Cargo.lock`（以下均在 `apps/lumen-rune`） | 自动合并。主线 `runtime/` 路径、`metal-backend` 和共享 crate 保持。嵌套锁文件相对 M 只变更本包版本及两个已有构建依赖的引用。根 `package.json` 同步，架构检查新增版本断言。 |
| `build.ps1`、`stage.mjs` | 自动合并后修正未定义的 `$repo`。同次构建平台启动器及媒体工具。装配时按哈希复用精确 alpha.12 资源或接受 dev.22 基线，重新装入源码和二进制。`tools/prepare_runtime.py` 补齐 Unix 色表，macOS plist 记录完整版本。 |
| `src/main.rs`、`src/surface.rs`、`src/ui.rs` | 自动合并。保留 macOS 运行根目录、原生字体与平台 Shell 文案，保留 Windows 多尺寸图标及预览锚点测试。排版探针隔离外部键盘与 IME，普通交互不受此分支影响。两个测试代码 lint 警告已按原断言修正。 |

## RI3 本机构建与回归

`environment.txt` 记录 Windows x64 10.0.26300，PowerShell 7.7.0，Git 2.56.0，Node 24.19.0，npm 11.18.0，Rust 1.99.1 / 1.91.1，Neovim 0.12.6。Rust 工具链、Cargo、npm 缓存及临时目录均在 A 内。基线、根工作区和 Rune 分别用 `baseline-target`、`iced-target` 和 `target` / `ci`。固定 Rune 依赖 `521264d37095fc50112d955e08dfcfebd3f56433` 从已有备份恢复到新工作区。`git fsck --full --strict --no-dangling` 和 `node apps/lumen-rune/prepare.mjs --offline` 均为 0（`framework-fsck`、`prepare-offline`）。补丁由原准备器导出到独立目录。

| 命令 | 最终结果 | 日志 |
| --- | --- | --- |
| `npm run build`、`npm run check` | 0、0 | `accept-build`、`accept-check` |
| `npm test` | 0，合计 152 通过，5 忽略，覆盖 Rune 和共享库 | `accept-test` |
| `npm run lint` | 0，依赖仍报告警告 | `accept-lint` |
| `cargo +1.99.1 fmt --manifest-path apps/lumen-rune/Cargo.toml --check` | 0 | `accept-rune-fmt` |
| `cargo +1.99.1 test --locked --manifest-path apps/lumen-rune/Cargo.toml`、同参数 `build` | 0、0，32 通过，1 项 CPU 基准忽略 | `accept-ci-test`、`accept-ci-build` |
| `cargo +1.91.1 fmt --all --check` | 0 | `root-fmt-final` |
| `node tools/check-architecture.mjs`、带 `--rune` | 0、0，新增 CI 步骤也用 `RUSTUP_TOOLCHAIN=1.99.1` 本地执行 | `arch-latest`、`arch-ci` |
| `cargo +1.91.1 check --workspace --all-targets --locked` | 0 | `workspace-check-final` |
| `cargo +1.91.1 test --workspace --locked` | 0，160 通过，10 忽略，含 Iced | `workspace-test-final` |
| `cargo +1.91.1 clippy --workspace --all-targets --locked -- -D warnings` | 0 | `workspace-lint-final` |
| `node --test tools/opencode/patches.test.mjs` | 0，2 通过 | `patches-latest` |

以上套件有重叠，不能相加。根工作区忽略项为 2 项性能测试、3 项真实 Shell、3 项 Iced 探针、Poppler 及 Yazi。仅 Yazi 的该项另行执行。初次根格式检查 `root-fmt` 返回 1，修复 `math.rs` 导入顺序。`rune-fmt-2` 和 `pdf-fmt` 各返回 1，调整 Rust 初始化及匹配分支格式后重跑通过。未关闭 CI 或放宽断言。

---

## RI4 Windows 运行证据

`pwsh -NoProfile -File apps/lumen-rune/build.ps1 -Offline` 返回 0，release 测试 32 通过、1 忽略。`node apps/lumen-rune/stage.mjs $old "$area/target/release/lumen-rune.exe" $rt "$old/opencode/opencode.exe"` 返回 0，按原清单复用 8679 份运行文件，重建二进制、插件索引与声明（`accept-windows`、`accept-stage`）。最终 `A/accepted/Lumen-Rune.exe` 的 SHA-256 为 `9ce6c07152aa09e08b5e89f6f126d87ccd7435789865981f28b61e30e1ff684f`。其他哈希见 `accepted-sha256.txt`。下列脚本位于 `apps/lumen-rune`，命令和参数见同名 JSON 及[构建说明](apps/lumen-rune/README.md#源码复现)。

| 检查 | 退出码及实际范围 | 日志或证据 |
| --- | --- | --- |
| `test-icon.ps1` | 0，Win32 读取 16–256 px 的 10 个独立资源及 32/128 px 窗口图标。产品版本和构建标识一致 | `accept-icons` |
| `measure-ime.ps1` | 0，只向新进程发送英文键、WM_CHAR、WM_IME_CHAR，PTY 收到 `a b中文测试人人𠀋c d`。`nativeCompositionSelection=false`，不代表真人选词 | `accept-ime` |
| `test-focus.mjs` | 0，安装目录的启动器和 LazyVim，32 + 69 + 53 项。`中文 test $u+1$ see~\eqref{eq:n} and $v+2$ end.` 逐个移入移出，重复 `$d^2$` 两处单独展开，普通和 Snacks Zen 分别检查。校验缓冲区变更、颜色及三个磁盘文件原文 | `focus-accept`、`A/accept-focus/*.json` |
| `typeset-smoke.mjs --focus`、`--editor-only` | 均 0。RTX 5060 Ti，DX12。焦点样例 Markdown 6 处，TeX 8 → 7 → 8，分屏和换行后各 16。退出后清空，源文件核对通过 | `accept-gui-focus`、`accept-gui-editor`，`A/accept-gui-focus/tex-restored.png` |
| `typeset-smoke.mjs --pdf` | 0，真实 Neovim 在窗口中渲染两页，PageDown、两次 viewer 检查、退出清理。查看了红色第 1 页与绿色第 2 页截图 | `accept-gui-pdf`，`A/accept-gui-pdf/pdf-1.png`、`pdf-2.png` |
| `typeset-smoke.mjs` | 0，使用隔离的本地服务完成回复，Lcode 5 个矢量区域、1744 个标记，两个 TUI 退出后无残留。未连接个人账户 | `accept-gui-lcode`，`A/accept-gui-lcode/lcode.png` |
| `cargo +1.91.1 test -p lumen-platform --test yazi_shell --locked q_changes_parent_shell_directory_and_uppercase_q_keeps_it -- --ignored --exact --nocapture` | 0，设置 `LUMEN_TEST_RUNTIME=A/accepted`，实际 1 项。真实 ConPTY 及 Yazi 的 q/Q、中文与特殊字符目录、状态及临时文件清理 | `accept-yazi` |

`LUMEN_HOME=A/accepted`，`LUMEN_IMAGE_FIXTURES=A/fixtures`。在源码根运行 `$rt/nvim/bin/nvim.exe -u NONE -i NONE -n --headless -l tests/neovim/nvim_<名称>.lua`。下列 9 项分别返回 0，日志 `nv-<名称>-accept`，其中 XDG 和预览缓存均隔离。PDF 来自 `crates/lumen-media/tests/preview.pdf.b64`，PNG/GIF 为之前 Windows 自动化样例的独立副本，见 `fixtures.txt`。

- `rune_capabilities`、`rune_worker`、`rune_typeset`、`rune_sources` 检查缺失工具、真实媒体回退、矢量队列取消与复用、排版命中与拒绝、模块索引和本地覆盖优先级。Windows 没有执行 Unix chmod 分支。
- `rune_scroll`、`layout`、`rich`、`media_splits` 检查反向快速滚动、同缓冲区分屏切换 `:LumenProse` 两次、锚点、侧栏、浮层、九图同时可见、单图更新与清理。
- `pdf` 检查翻页、快速切页、同大小改写自动刷新、重开缓存、Space 前缀、GIF 和退出后回收。仅改动临时副本。

失败与修正保留原始日志。`nv-media_splits` 返回 1，计数包装器漏传新增的第四个返回值。转发真实 helper 后 `nv-media_splits-2` 与最终测试通过。`focus` 返回 1，Zen 的窗口断言失败，改为直接检查浮窗 ID、相对位置和同缓冲区，`focus-2` 及最终验收通过。`candidate-gui-editor` 返回 1，阶段 81 记录的命令前混入了额外字符。排版探针隔离外部键盘和 IME，保留 Escape，`accept-gui-editor` 及其他三组 GUI 通过。不推断额外字符的具体来源。

## RI5 Linux 失败对照与平台缺口

[Ubuntu 24.04 旧日志](https://github.com/Y-Deng/lumen-terminal/actions/runs/51257498215/job/158331368772) 的 `ci-history.txt` 摘录显示 2026-12-23 在 `grid_text.rs:288` 以 `scale 1` 失败，退出 101。两棵树分别运行以下命令，Windows 同系统同工具链、不同构建目录。`m-iced` 与 `i-iced-final` 均为 0，各 1 通过、0 忽略、45 过滤。

~~~sh
cargo +1.91.1 test --locked -p lumen-iced --bin lumen-iced widget::grid_text::tests::ascii_runs_retain_each_glyph_at_fractional_zoom -- --exact --nocapture
~~~

`widget.rs::glyph_font` 对默认单元选平台等宽字体，Windows 请求 Cascadia Mono，Linux 请求 Noto Sans Mono CJK SC。`grid_text.rs::shape` 对 `Lumen 012  xyz` 检查字符与字形数、逐字基线、物理 x/y、cache_key。缩放依次为 1、1.15、1.25、1.5、2。测试通过只说明 Windows 的这些条件满足。未取得失败环境实际字体匹配或首个不同字形，未改动 Iced 或断言。

`wsl.exe --list --verbose` 返回 -1（Wsl/E_ACCESSDENIED，原输出有编码问题），`docker version` 返回 1（引擎管道不存在），现有 `wsl-codex` SSH 返回 255（连接超时）。见 `wsl`、`docker`、`ssh-wsl`。用户要求限现有环境。无 macOS 入口。系统 `python.exe` 别名未能启动，未产生 Python 退出码，改用本机 CPython 3.12.13 解析 `tools/prepare_runtime.py`、`platforms/macos/package.py` 和 `verify.py`，`py-runtime312` 为 0。未实际执行 Apple 打包或 Ubuntu 测试。

## RI6 远端、历史与本地恢复

`git rev-list --left-right --count M...分支` 输出顺序为落后、领先，下表转换成领先、落后。依据 `before-refs`、`branches.json`、GitHub PR 查询 `prs.json` 和代码提交后复核的 `after-code-head`、`after-code-refs`（均 0，内容与起点相同）。横线表示在本次查询中未见对应来源分支的 PR。[#1](https://github.com/Y-Deng/lumen-terminal/pull/1) 为草稿，[#2](https://github.com/Y-Deng/lumen-terminal/pull/2) 已合并。11 个候选只代表提交已可达，清理需另行评估和授权。

| 远端分支 | 远端提交 | 领先 | 落后 | PR | 建议 |
| --- | --- | ---: | ---: | --- | --- |
| `deprecated-tauri` | `9a3a172cc64a9f8c9887d676355b9e6095139f1a` | 1 | 67 | — | 保留历史 |
| `experimental/rune` | `b8f562eaf434e06b14aafcd1cc57b8b8c516a957` | 4 | 2 | — | 保留，合并后冻结功能开发 |
| `feature/macos-dev` | `c82d9cb3a7538cc6e0ac2eb3d06d7ad92ff0c254` | 0 | 14 | — | 可达，待人工复核 |
| `feature/macos-runtime` | `2bb54d9c8b1a6d7ed2b14e85005c91ff0f8211a2` | 0 | 46 | — | 可达，待人工复核 |
| `fix/display-clarity` | `157bdab85634e6ac8fea0bb25123e378d8362fd6` | 0 | 27 | — | 可达，待人工复核 |
| `fix/lcode-alt-n` | `d7fc35ca87bcfe12d4445338216461c242a6febd` | 0 | 18 | — | 可达，待人工复核 |
| `iced-linux` | `94e28369c5f63d67c2d2d75aa54665433ac21538` | 8 | 59 | #1 Draft | 保留，不混入本次 |
| `iced-native` | `c184f22461a493236f8b27b1042d9df60e5bf192` | 0 | 60 | — | 可达，待人工复核 |
| `main` | `e92568cfe7de93eeafd841face334f029f6fd0ac` | 0 | 0 | — | 保留，默认分支 |
| `refactor/shared-platform-workspace` | `6b5f2f92a2f5eaee4b8b5d7dedfb7496b4b9cc12` | 0 | 48 | #2 已合并 | 可达，待人工复核 |
| `windows-0.7.7` | `a5ec0af29280ec3176d47fdd8f88e9cb7468f15a` | 0 | 58 | — | 可达，待人工复核 |
| `windows-0.7.8` | `b2717312a0a0694cf48ed3e21f3dec5c8ea2464b` | 0 | 57 | — | 可达，待人工复核 |
| `windows-0.7.9` | `59b5e4c51b844df959a3d432adc2fba425a4f6cc` | 0 | 56 | — | 可达，待人工复核 |
| `windows-0.8.1` | `c2f41ba857760275aab45c6006bc48031b7b7e50` | 0 | 53 | — | 可达，待人工复核 |
| `windows-inline-lineheight` | `e7a130490a4abf1577d64b1a3a430605f98876bc` | 0 | 55 | — | 可达，待人工复核 |

原工作区 `after-code-source.txt` 与起点一致。本次仅创建本地候选及基线 worktree。`Z/outputs/backups/lumen-terminal-0.1.0-alpha.12-b8f562e` 中原 bundle 校验为 0，49 个引用，含 M、R 和历史，原清单哈希全部匹配（`backup-bundle`、`archive-check`）。原 alpha.12 ZIP 的 SHA-256 为 `90c6f9bf53aae8127b6cefb64dd87b9e571757ade43967a1544e22e130f5088d`，内部清单与解压目录一致。Git 备份不含运行包、生成依赖、个人设置、未跟踪文件和 GitHub 发行附件。

最终文档提交不自引 SHA。交付时在 A 下以 `receipt.json` 记录最终 HEAD、完整差异、备份和校验哈希。最终命令日志以 `final-` 开头，验收时须核对实际文件，不能用合并提交的检查代替最终检查。

---

# Rune 主线合并验证（历史记录，本轮未重跑旧版 Apple Silicon 验收）

Apple Silicon 本地验收，原始日志位于忽略目录 `work/rune-main/`。以下记录对应 `d757bd6` 和 `2bb54d9` 合并后的源码。后面的日期、分支和发布状态按当时记录保留。

## 合并与回归

- Rune 的滚动测试在第 475 步删除部分行后出现 10 行偏移和 9 行历史记录。共享核心现在将超出历史的偏移限制到顶部，新增最小复现和 2,800 步视口检查。见 `dirty-2.log` 和 `rune-test-4.log`。
- Iced 的空标签测试在异步清理尚未完成时就断言结果。等待清理线程后再验证，见 `tests.log` 与 `tests-final.log`。
- `cargo +1.99.1 test --locked --offline --manifest-path apps/lumen-rune/Cargo.toml` 通过 30 项、忽略 1 项。根 `cargo test --workspace --locked --offline --no-fail-fast` 通过 160 项、忽略 3 项。两个工作区格式检查、根工作区 Clippy、架构检查和 OpenCode 的两项补丁测试通过。上游 Rune 构建有编译警告。

## macOS Rune 桌面包

- `python3.12 platforms/macos/package.py 'work/rune-main/build1/Lumen Rune.app'` 生成 arm64 本地签名应用。主程序 SHA-256 为 `40c1fcd92000bc420132eb719d820accfda3d76d0dfcc39b351f8fcef55d8d9e`。移动到 `dist/Lumen Rune.app` 后再次验证签名通过。
- `platforms/macos/verify.py` 检查启动器、LazyVim、worker 重启与取消、排版、滚动及缓存。通过系统启动服务打开测试窗口，清空区域设置并让独立的 .zshrc 把另一个 nvim 排到 PATH 首位。用普通命令打开两页测试 PDF 和中文 Markdown，确认 7 个矢量预览，第二个窗格运行 Yazi。退出后两个 shell 均已结束。
- 查验 `gui1/gui/` 的中文 shell、两页 PDF、公式截图。红绿测试页的主要色块覆盖预期区域，中文文件名及公式正常。这里使用仓库中的 PDF 测试样本。程序输入未覆盖物理输入法，未进行 Windows 和 Linux 实机验收。

# 历史记录 · macOS Iced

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

# EVIDENCE — GitHub 源码备份与 Mac 交接

2026-12-01，Asia/Shanghai；Windows x64，本次没有 Mac 执行环境。M 系列是本轮核验；下方 K/I 等为历史，除明确写明重算哈希外未重新运行。

## M1 — 起点与远端

- 起点 fix/lcode-alt-n，HEAD d7fc35ca87bcfe12d4445338216461c242a6febd，git status 干净。新建 feature/macos-dev，无应用代码修改。
- GitHub 连接器核验 Y-Deng/lumen-terminal：private，default_branch=main，有 push 权限。使用 Windows 原生 OpenSSH 后 ls-remote/fetch 均 exit0。
- 远端 main=6f9a1e6b60176057c2a447cf009f857d6695bdb2，deprecated-tauri=9a3a172cc64a9f8c9887d676355b9e6095139f1a，均保留。fix/display-clarity=157bdab85634e6ac8fea0bb25123e378d8362fd6，本地起点领先其 9 个提交，dev.12–15 标签尚未上传。
- 首次用 GIT_SSH_COMMAND='ssh -o ...'，Git for Windows 的 sh.exe 报 NtCreateDirectoryObject 0xC0000022，exit1；改用 GIT_SSH=C:/Windows/System32/OpenSSH/ssh.exe、GIT_SSH_VARIANT=ssh 和 git -c core.sshCommand=C:/Windows/System32/OpenSSH/ssh.exe 后成功。不是 GitHub 登录失败，未输出凭据。

## M2 — 修改前源码备份及旧包身份

- node tools/backup-source.mjs HEAD exit0：../backups/Lumen-source-d7fc35ca87bc-2026-12-01T12-46-19-814Z；源码 ZIP SHA256=46d2baa7a17c36800e3d00d23d08e2c621a38f53d41cc691952c1edee1de234d，bundle SHA256=7948559d4661cb32fead4b774ff3fe8d1112f45c92809c9ad95e6ae5affe2d0e。
- node ../../work/verify-macos-transfer.mjs backup ../../work/macos-source-baseline-backup.json ../../work/macos-transfer-baseline-restore.git fix/lcode-alt-n ../../work/macos-transfer-baseline-restore.json exit0：独立 clone --mirror、fsck --full --strict、分支和稳定/当前标签匹配；源码 ZIP/bundle 哈希通过。脚本/恢复镜像为本地辅助文件，不是 Mac 必需源码。
- 本次重算 Windows 0.8.1 EXE=16edb23cd5f90d3b5c5e3e2ff03e2c097c5bc1418b0ac9cac470c6012e47272c，dev.15 EXE=1bc0b45f0b84aaab8d06368b4474ad39f650d59f3cb5a7bb921062da6a68fb99，dev.15 ZIP=5fb83350cec8a19747763cdf30b55349c9399e1b3cfeff5eecf60b4639c4192e，与历史一致。记录 ../../work/macos-transfer-preserved.json。只证明资产身份未变，不是重新 GUI 验收。

## M3 — 本轮检查范围

- 设置 RUSTUP_TOOLCHAIN=stable、CARGO_NET_OFFLINE=true 后 node tools/check-architecture.mjs exit0，日志 ../../work/macos-transfer-architecture.log；五包依赖、轻量契约、核心无 GUI/GPU 和无旧代码导入检查通过。
- node --test tools/opencode/patches.test.mjs exit0，2/2 通过，日志 ../../work/macos-transfer-patches.log。只覆盖补丁失败路径，不是完整 Lcode/上游测试。
- 已读取 K3 对应 verification.json 及最终身份记录；本轮未重跑编译、完整 Windows GUI、Mac/Linux、物理键鼠/IME 或真实模型账户。
- macOS 源码检查：crates/lumen-platform/src/macos/mod.rs 的 PDF 函数明确返回未实现错误；platforms/macos 只有 README，没有已验证的运行时组装/签名入口。

## M4 — 本次提交、推送及最终恢复

- 交接提交 `24b2024d8d78d863e072dca97b723b2b817737c9`，tree=`3744a2b1460c793fd6c4f828af643988abca73f7`；注释标签 `macos-dev-base-2026-12-01` 固定于该提交。本次 diff 只有 8 份 Markdown 文档，未改变 Rust/Lua/TypeScript、Cargo 锁文件或工作流。
- `git push --atomic --set-upstream origin refs/heads/feature/macos-dev:refs/heads/feature/macos-dev refs/heads/fix/lcode-alt-n:refs/heads/fix/lcode-alt-n refs/tags/iced-v0.9.0-dev.12 refs/tags/iced-v0.9.0-dev.13 refs/tags/iced-v0.9.0-dev.14 refs/tags/iced-v0.9.0-dev.15 refs/tags/macos-dev-base-2026-12-01` exit0（使用 M1 的原生 SSH 配置），日志 ../../work/macos-transfer-push.log。原 fix/lcode-alt-n 分支为 d7fc35c，历史提交全部随分支上传；没有强推或发布二进制附件。
- `node ../../work/verify-macos-transfer.mjs remote HEAD ../../work/macos-transfer-github-checkpoint.git feature/macos-dev ../../work/macos-transfer-github-checkpoint.json` exit0：全新 GitHub mirror 克隆、fsck --full --strict、检查点提交和源码树相等；dev.12/13/14/15 指向 65c634d/6ff4244/57b91d6/4648c8e；0.8.1 仍为 a0b15ef；远端 main/deprecated-tauri 与 M1 相同。此为源码备份验证，不是 Mac 构建/GUI 通过。
- `node tools/backup-source.mjs HEAD` 及独立恢复脚本均 exit0：../backups/Lumen-source-24b2024d8d78-2026-12-01T12-50-58-229Z；bundle SHA256=e50de1428c1a79f486677ca65684cfaacb893ce2448095f16d8298cb7cbbbefa，source.zip SHA256=355e7a75939aa31ecf7ae4256e5de899af6c685b1ae14c90a6c942293da8fc89。恢复记录 ../../work/macos-transfer-checkpoint-restore.json。
- 检查点提交后 git status --short 为空。之后补记本段证据的纯文档提交不移动固定标签；最终 HEAD、远端核验及补充源码备份以本机 ../../work/macos-transfer-final-identity.json 为准。该身份记录不属于 Mac 构建依赖；完整备份和验证过的固定检查点已由上述记录定位。
- 上传后的 GitHub Actions 不属于本次验收完成声明；即使 CI 编译通过，也不能替代实际 Mac 桌面、运行时和签名验证。

## 历史：Windows dev.15 Alt+N 任务（以下“不推送”仅描述当时任务）

# EVIDENCE — Lcode Alt+N 新建终端

2026-12-01，Asia/Shanghai；fix/lcode-alt-n；Windows x64、Rust1.91.1、Node24.19.0、Bun1.4.4。相对路径基于仓库；K为本轮，I/F等为历史。

## K1 — 原因、修复与单测

- app.rs旧Alt+N分支位于!(locked ^ application_keys)内部；Lcode capture_keys=true、locked=false时该分支不运行。现将Alt+N作为Lumen保留键，在设置/确认弹窗之后、捕获判断之前处理；沿用NewPane和Workspace::insert，浮窗仍创建浮窗。
- cargo test --locked --offline -p lumen-iced alt_n_ -j4：lcode-alt-n-before-r2.log，exit101、1通过/1失败；application=true、locked=false断言应有2窗格实际1。更早before日志还复现标签模式拦截Alt+N。
- 新增真实GUI验收第一次编译读取App私有locked字段，exit101（lcode-alt-n-unit.log）；移除该无须访问的测试断言，仍通过真实未按Ctrl+G的测试输入验证。
- lcode-alt-n-unit-r2.log：exit0、2项通过（0.12秒）。涵盖应用捕获/透传组合、平铺/浮动、模式和最大化清理、设置/确认弹窗、Ctrl/Logo额外修饰及Ctrl+P保留。此时只证明单测，不代表真实GUI或物理键盘通过。

## K2 — 构建、真实运行和交付

- cargo build --release --locked --offline --workspace -j4：最终lcode-alt-n-build-r2.log exit0、16.93秒；EXE SHA256=1bc0b45f0b84aaab8d06368b4474ad39f650d59f3cb5a7bb921062da6a68fb99。r1生产修复相同，r2只调整验收视口等待。
- 首轮lcode-alt-n-own真实运行已通过11项，包括Alt+N新建两种布局、真实echo执行；随后验收失败exit1，内部application exitStatus=0不代表通过。原因是小浮窗内长草稿开头滚出可视区，测试误将可见网格当作完整输入。result.json及lcode-alt-n-floating.png保留。自测调整为退出后先恢复原平铺视口、等待重绘，再验证草稿两端；最终是否完整通过另记。
- node tools/test-opencode.mjs UPSTREAM BUN RENDERER MEDIA ../../work/lcode-alt-n-adapter：exit0，100次富媒体组件、40次编辑器桥接、TypeScript通过。node tools/test-rich-quality.mjs RENDERER ../../work/lcode-alt-n-corpus：exit0，36/36。worker SHA256=76182dfbb1852a31c67a03b1618f3a088aeaa0960bb81e684da9766f116b2a05。
- 本轮不修改或重建OpenCode skin，复用2.4.3-lumen.6及lcode-inline-notices-r1；实际inputsSha256与旧来源一致。本轮不声明重新网络安装上游依赖。
- node tools/check-architecture.mjs、cargo fmt --all -- --check、git diff --check均exit0。
- lcode-alt-n-preserved.json：重算0.8.1和dev.14 EXE、dev.14 ZIP均匹配旧值；旧发行物保留，历史标签未移动。
- package.mjs最终组装exit0：../Lumen-Iced-0.9.0-dev.15-windows-x64-r2，9286载荷文件；源码指纹5677b20d48bd41adbb79f8f80972025b988ad27b0ec4ac0acabad4e63e6f4518与实际重算一致。无r2后缀为测试视口修正前的中间版本，不交付。
- lcode-alt-n-own-r2/result.json：最终EXE，34项exit0、failure=null；包括新增5项Alt+N平铺/浮窗、真实Shell命令、退出后原进程/草稿恢复；完整原草稿/选区/后续问题在主动Enter后由本机provider核验。
- lcode-alt-n-shared-r2：34项exit0、failure=null；config-parity.json另6项通过，serviceSurvived=true。复用服务也验证两种Alt+N终端、草稿保留和退出不停止共享服务。
- LUMEN_LCODE_INLINE_CHECK=1的lcode-alt-n-inline-r2：20项exit0、failure=null，包含新增Alt+N流程及原生行内正文/公式、宽窄/120%/200%/浮窗滚动。
- 最终完整GUI/verify见K3，ZIP另记K4。

## K3 — 最终完整验证

- node platforms/windows/smoke.mjs EXE RUNTIME ../../work/lcode-alt-n-gui-r2：exit0、138项、failure=null。LUMEN_DISPLAY_CLARITY=1的clarity-r2：exit0、4项。内部应用输入事件、实际ConPTY/wgpu，不是OS物理键盘/IME验证。
- 设置LUMEN_LCODE_EVIDENCE=own-r2、LUMEN_LCODE_SHARED_EVIDENCE=shared-r2、LUMEN_LCODE_ADAPTER_EVIDENCE=adapter、LUMEN_RICH_EVIDENCE=corpus、LUMEN_CLARITY_EVIDENCE=clarity-r2、LUMEN_INLINE_EVIDENCE=inline-r2为lcode-alt-n对应完整路径后，node platforms/windows/verify.mjs FINAL_EXE FINAL_RUNTIME ../../work/lcode-alt-n-gui-r2：exit0。日志lcode-alt-n-verify.log和gui-r2/verification.{json,log}。
- 131项Rust、Clippy、Lua/LazyVim、14项编辑器选区、60次Shell启动压力通过；split/float/last退出60.1119/49.183/49.3065ms。altNInApplication=true、altNSharedService=true、opencodeChecks=34、inlineProseChecks=20、opencodeSharedConfigChecks=6、opencodeAdapterTests=100、editorAdapterTests=40、opencodeMathCases=36。
- 最终EXE SHA256=1bc0b45f0b84aaab8d06368b4474ad39f650d59f3cb5a7bb921062da6a68fb99，源码指纹5677b20d48bd41adbb79f8f80972025b988ad27b0ec4ac0acabad4e63e6f4518与正式r2包匹配。GUI/Lcode使用新EXE和首个dev.15组装目录中的运行文件，最终verify逐项哈希核对与正式r2一致；没有声称在新路径重新执行全部GUI。
- opencodeTui=false仅表示未另跑独立官方TUI探测；两条Lcode路径已验证。Linux/macOS、物理键盘/IME、真实模型账户未验收。
- seal与ZIP逐文件核验已通过，见K4。

## K4 — 运行包封装与核验

- node platforms/windows/seal.mjs ../Lumen-Iced-0.9.0-dev.15-windows-x64-r2 ../../work/lcode-alt-n-gui-r2：exit0，日志lcode-alt-n-seal.log，已包含本轮test-evidence。
- ../../work/verify-editor-archive.ps1 -Archive ZIP -Report ../../work/lcode-alt-n-archive-verification.json：exit0；9601个载荷文件逐一SHA256匹配，extraFiles=0。
- 运行程序：../Lumen-Iced-0.9.0-dev.15-windows-x64-r2/Lumen-Iced.exe（EXE身份见K3）。便携ZIP同名加.zip，237272245字节，SHA256=5fb83350cec8a19747763cdf30b55349c9399e1b3cfeff5eecf60b4639c4192e，另有.sha256。
- 原dev.14/0.8.1保持不变；须启动新版Lumen，旧进程不会热更新。当前不含r2的dev.15目录为中间产物，未交付。

## K5 — 本地版本控制与源码备份

- 分支fix/lcode-alt-n；功能提交4648c8ed09e884c6d2b83687802543c51f23669a，tree=d89724f32ea805c49fa4c4b823c027ed2acb8bd7；本地注释标签iced-v0.9.0-dev.15指向该提交。旧标签未移动，本轮未推送GitHub。
- node tools/backup-source.mjs HEAD：exit0，../backups/Lumen-source-4648c8ed09e8-2026-12-01T09-05-28-283Z；source.zip SHA256=4e19469d24b966db09f364f7bc689d0455461e17e2f7b15ee9a633fd8a6250c3；全引用bundle SHA256=604225911ec862c59daa2765de21d36388d02827ba4770b540ac3f512589e2ac。
- ../../work/verify-alt-n-backup.ps1 -Backup BACKUP -Restore ../../work/lcode-alt-n-source-restore.git -Report ../../work/lcode-alt-n-source-restore.json：exit0。备份哈希匹配；独立clone --mirror、fsck --full --strict通过；分支/发行标签恢复到相同提交，dev.14与0.8.1标签未变。此备份仅源码/Git历史，运行资产另见K4。
- 后续纯文档提交和补充备份的最终HEAD、独立恢复报告、实际工作区状态见../../work/lcode-alt-n-final-identity.json；发行标签不移动。

## 历史记录（以下不是dev.15本轮结果）

# EVIDENCE — Lcode 原生正文与行内公式排版

2026-12-01，Asia/Shanghai；fix/lcode-inline-layout；Windows x64，Rust1.91.1、Node24.19.0、Bun1.4.4。路径相对仓库；I 为本轮真实证据，F/N 等均为历史。只有标明通过的范围才已验收。

## I1 — 实际复现与原因

- 旧路径 integrations/opencode/lumen-markdown.ts 将含行内公式的整个段落/标题转为 PNG，普通回复保留原生字形。Typst 段落的字体、比例字宽与终端单元格不同，行内高公式还可能被段落自身行高截断。可在旧 dev.13 实际窗口复现，不是据截图推断用户视力。
- LUMEN_LCODE_INLINE_CHECK=1 node platforms/windows/lcode-smoke.mjs EXE OLD_DEV13_RUNTIME ../../work/lcode-inline-before：包装器 exit1，7项预备检查后原生正文断言失败。应用内部 exitStatus=0 不代表验收成功。inline-100.png 已查看：RICH_MATCH 字体紧凑而普通正文宽格；高分式上下墨迹被裁。inline-layout.json nativeBody=false。
- 保留旧运行时，只用新自测驱动读取旧渲染结果，未改旧发行物。

## I2 — 组件、公式与构建

- 新 lumen-inline.ts：OpenTUI 自身解析和字宽测量，原生 StyledText/TextRenderable 正文；仅公式图片。段落/标题、列表/引用保留正文；图像基线来自与 Neovim 共用的 math::render_measured_scaled，按升部/降部预留整行，再填充到准确格尺寸。公式透明像素合成至 Markdown 背景。
- cargo test --locked --offline -p lumen-media inline_output -j4：lcode-inline-unit-r2.log，exit0、1新增测试。检查 x^2 与含求和/积分的分式相对 Neovim 墨迹边界和基线误差 <1.5逻辑像素，3倍密度、全不透明背景、真实高公式高度 >20。既有默认 Neovim1.5倍率保持。
- node tools/test-opencode.mjs UPSTREAM BUN RENDERER MEDIA ../../work/lcode-inline-adapter-final：exit0，100次富媒体组件（10用例×10）、40次桥接、TypeScript通过。覆盖宽100/38再缩窄、完整尾部、英文空格、列表/引用、错误源码与其他有效公式、中文设置切换。不是完整上游测试套件。
- node tools/test-rich-quality.mjs RENDERER ../../work/lcode-inline-corpus-final：exit0、36/36。
- skin重建2.4.3-lumen.6，Bun1.4.4，固定上游4e517ca4987fd57daffef1b47dd16c31c165b114，packages/cli/lumen-inline-dist-r2/cli-windows-x64/bin/opencode.exe。SHA256=e89ec140212c9851ef7c3ae7bacda3cde4a4167629f8772a1c66030b0a54c83a；provenance lcode-inline-notices-r1/build.json，inputsSha256=a0ac5897ce8f8807220a2ec58c3213bdb9544fb60af12d2fecad6101b08103fe。
- cargo build --release --locked --offline --workspace -j4 最终r5日志exit0（22.39秒）。最终EXE SHA256=815501d4898fd783d4796d42987c64bcd77fc01fa4d9d852d0c8c54d912da0a6；worker SHA256=b78f95951216506ee6233a9a292b81d79c0539bd81420fe5d136b22ca0d24358。
- r5只修正自测档位：前一测试将110/210%错误命名为120/200%。已改为真正120/200并加入精确缩放断言；前轮15项通过不能冒充最终指定档位通过。

## I3 — 实际窗口与像素观察

- lcode-inline-after-final：旧自测档位代码，15项exit0；真实窗口nativeBody=true、高公式占3行、文字/段落尾部完整，截图inline-100、split已查看。此轮实际110/210%，名称有误，最终r2替代其缩放声明。
- lcode-inline-prose-pixels.json：该截图100%下，两段相同中英文前缀31格×20像素=5580像素，802个明亮字形像素，DifferentPixels=0。实际坐标依据终端网格：普通正文row11、含公式正文row13，origin=(6,42)、cell=(9,20)。这只证明该截图/前缀字形一致，不是所有字体/DPI的客观清晰度评分。
- lcode-inline-own：修正缩放自测前的生产代码，标准Lcode29项通过exit0；图片/表格/公式、字体切换、Ctrl+T、浮窗隐藏选区、草稿/主动发送、退出清理均通过。最终代码只改自测档位；最终EXE重跑结果见I5/I6。
- 最终after-r2、own-r2、shared-r2、gui-r2、clarity及verify/ZIP结果见I5/I6。

## I4 — 失败、纠正与旧版保护

- 初次从上游根运行组件测试被上游脚本拒绝；改在tui包运行后10项通过，但PATH调用到Bun1.3.14，不作最终证据。正式tools/test-opencode入口固定Bun1.4.4，100+40通过。
- skin build r1缺少 --tsconfig-override lumen.tsconfig.json，无法解析@opencode/script，exit1；r2补齐并使用新outdir后exit0。递归删除目标已确认位于固定上游packages/cli下且当时不存在。
- Rust build r2 自测使用Picture.col不存在，exit101；改column后r3通过。r4增加透明背景合成后通过；r5纠正自测缩放档位后通过。
- 首次check-architecture未设RUSTUP_TOOLCHAIN=stable，rustup尝试同步并因tmp拒绝访问失败；设置现有stable工具链后exit0。不是下载新工具链成功。
- shared r1版本断言仍期待lumen.5，实际lumen.6，exit1；更新固定版本断言后重跑shared-r2。未读取真实用户配置/数据库。
- 截图像素探测最初调用WindowsApps python别名失败；第一次System.Drawing构造使用PathInfo误匹配重载失败，产生的计数无效。改用.Path并ErrorActionPreference=Stop后成功，证据为I3的最终JSON。
- lcode-inline-preserved.json重算0.8.1/dev.12/dev.13 EXE、dev.13 ZIP全部与历史相同。稳定标签a0b15efe5b1ae86e584fa762beb252d87bb86067、dev.13标签6ff4244d3c7defe974124440b9223daf394fafa8未移动。未重新测试历史运行包的所有功能。

## I5 — 最终 EXE 与运行时专项验收

- 最终 EXE 为 I2 的815501d4...；lcode-inline-package-r2.log exit0，正式目录 ../Lumen-Iced-0.9.0-dev.14-windows-x64-r2，9286载荷文件。manifest.sourceSha256=7b4d85318968a43b8b002ce01c30928e458c714c9b3014985d4db00c41704580，与实际源码重算一致。
- lcode-inline-after-r2/result.json：exit0、15项、failure=null；实际120/200%缩放有代码断言，100/120/split/200/floating-scroll截图保留。inline-120.png已查看，分式升降部完整。测试驱动EXE与正式r2目录一致，运行文件与前一dev.14组装目录相同，最终verify逐一绑定。
- ../../work/verify-inline-prose.ps1 -Evidence ../../work/lcode-inline-after-r2：exit0；1440×920真实截图中同样中英文前缀5580像素完全一致（字形802像素），记录prose-pixels.json，截图SHA256=707ede03ac7f845b19a3b6085b737db76095953f3c67734e6cb981e96270b15b。脚本最初误把窗口高度断言为928而失败，改为实际边界检查后通过；不是“全屏空白像素相同”。
- lcode-inline-own-r2：最终EXE和正式r2运行目录，29项exit0。lcode-inline-shared-r2：最终EXE/等同运行文件，29项exit0，config-parity.json另有6项通过，serviceSurvived=true；只使用隔离本机服务/模拟模型，真实用户配置不变。
- LUMEN_DISPLAY_CLARITY=1 node platforms/windows/smoke.mjs FINAL_EXE FINAL_RUNTIME ../../work/lcode-inline-clarity：exit0，4项，100/120/150/200%实际缩放参数验证。不是多显示器或用户视力评估。
- 最终 GUI、完整verify及封包见I6；源码备份见后续身份记录。

## I6 — 最终完整验收与交付

- node platforms/windows/smoke.mjs FINAL_R2_EXE FINAL_R2_RUNTIME ../../work/lcode-inline-gui-r2：exit0、138项、failure=null；实际ConPTY/wgpu及内部输入事件，不是物理键鼠/IME。
- 设置LUMEN_LCODE_EVIDENCE=own-r2、LUMEN_LCODE_SHARED_EVIDENCE=shared-r2、LUMEN_LCODE_ADAPTER_EVIDENCE=adapter-final、LUMEN_RICH_EVIDENCE=corpus-final、LUMEN_CLARITY_EVIDENCE=clarity、LUMEN_INLINE_EVIDENCE=after-r2完整路径后，node platforms/windows/verify.mjs FINAL_R2_EXE FINAL_R2_RUNTIME ../../work/lcode-inline-gui-r2：exit0，日志lcode-inline-verify.log、gui-r2/verification.{json,log}。129项Rust、Clippy、Lua/LazyVim、14选区检查、60次真实Shell启动压力通过；split/float/last退出60.5752/43.6261/55.1387ms。
- verification.json：inlineNativeProse=true、inlineProseChecks=15、opencodeAdapterTests=100、editorAdapterTests=40、opencodeChecks=29、opencodeSharedConfigChecks=6、opencodeMathCases=36、displayClarity=true。源码和EXE指纹与正式r2包相同，专项/shared使用的早一组装目录对应运行文件哈希逐项匹配。
- opencodeTui=false表示没有另跑独立官方TUI探测；自有与共享Lcode真实TUI均已测。Linux/macOS、真实模型账户及多显示器未验收。
- node platforms/windows/seal.mjs FINAL_R2_RUNTIME ../../work/lcode-inline-gui-r2：exit0，日志lcode-inline-seal.log。../../work/verify-editor-archive.ps1 -Archive ZIP -Report ../../work/lcode-inline-archive-verification.json：exit0，9595载荷文件SHA256全部匹配，extraFiles=0。ZIP大小237112308字节，SHA256=67f32e59ed99a890373854620781d315e5d142527f2181023c04d2885aa714c9，另有.sha256文件。交付路径为 ../Lumen-Iced-0.9.0-dev.14-windows-x64-r2/Lumen-Iced.exe，无r2后缀目录和candidate为中间产物，不交付。

## I7 — 本地版本控制与可恢复备份

- 功能提交57b91d6dd8f78eb74fb975bb59ec4b1d4f4ba989，分支fix/lcode-inline-layout，tree=c335de33bc400f49fc75df272c9bd005088cb3d3。本地注释标签iced-v0.9.0-dev.14指向该提交；旧标签未移动，本轮未推送GitHub。
- node tools/backup-source.mjs HEAD：exit0，../backups/Lumen-source-57b91d6dd8f7-2026-12-01T08-40-05-802Z。source.zip SHA256=0cc28ae0d163fbeb9f56a9b39b3bf3c2780395750f5f64f1878c793e0334b198；lumen-terminal.bundle SHA256=2088c1c14d18b4bba232946094689997c37ddaeb0e6cebb77783058f1a17d012。
- ../../work/verify-lcode-inline-backup.ps1 -Backup BACKUP -Restore ../../work/lcode-inline-source-restore.git -Report ../../work/lcode-inline-source-restore.json：exit0，ZIP/bundle哈希重算一致，独立clone --mirror后fsck --full --strict通过，分支和dev.14标签恢复到相同提交，0.8.1/dev.13标签未变。
- 源码备份不含运行资产；运行包已另行保留并核验（I6）。后续纯文档提交及补充备份的最终HEAD、恢复报告和实际工作区状态写入 ../../work/lcode-inline-final-identity.json；发行标签不移动。

## 历史记录（以下不是 dev.14 本轮结果）

# EVIDENCE — Lcode 标签切换与浮窗选区联动修复

2026-12-01，Asia/Shanghai；fix/lcode-tabs-and-discovery；Windows x64；Rust 1.91.1、Node 24.19.0、Bun 1.4.4。路径相对仓库根目录。F 为本轮实际证据，N/D/G/R/Y/S/A/Q 均为历史，不以历史记录替代本轮验收。

## F1 — 原因与实际只读探测

- 用户反馈 Neovim “当前目录没有可用的 lcode”。旧 integrations/nvim/lcode.lua 在 fs_scandir 时累计所有条目，到 4096 就停。真实 OS Temp 的 libuv 遍历有 14917 个条目，第一个 Lumen 目录在第 11089 项；有效且新鲜的同目录描述符存在。
- ../../work/lcode-fix-temp-probe-final.json：旧算法 targets=0、新算法 targets=1，合计扫描约12.18ms；只读注册元数据，没有读取用户文档/消息或向真实 Lcode 发送测试信息。
- 此 Codex 只读探测中 uv.kill(pid,0) 返回 EPERM，不能据此宣称进程不存在；增加新鲜心跳配合 EPERM 的处理，ESRCH 仍拒绝。未观察用户实际 Neovim 的进程探测返回值，不能把它写成用户环境已证实的第二根因。
- app.rs 旧 Ctrl+T 位于 !(locked ^ application_keys) 内，Lcode capture_keys=true 时被送入 TUI。现将标签模式路由移到捕获判断之前，设置/确认弹窗仍优先，Ctrl+P/Alt+F/Ctrl+G 保持职责。

## F2 — 局部回归与构建

- 隔离 Temp 放置4200个 aaa-unrelated 文件，再注册两个目标。旧 dev.12 Lua 运行新回归 exit1；最终新插件14项通过 exit0，覆盖选区、反向/块选区、Unicode、大小、心跳、EPERM/ESRCH。日志 lcode-fix-discovery-before.log、lcode-fix-discovery-final.{log,json}；comparison.json 中 after 13 项属于加 EPERM 前中间结果，不替代最终14项。
- cargo test --locked --offline -p lumen-iced ctrl_t：两个新增键路由测试通过，lcode-fix-key-tests-r2.log，exit0。
- cargo build --release --locked --workspace -j4：lcode-fix-build.log，exit0。EXE SHA256=393ef3d4d3b94cd3fff9f4278dec30859871c0714f9291f4acdbe468ca4e01cc。
- node tools/check-architecture.mjs、cargo fmt --all -- --check、git diff --check、新改Node脚本语法检查均exit0；架构保持五个共享包、单向依赖。
- node tools/test-opencode.mjs UPSTREAM BUN RENDERER MEDIA ../../work/lcode-fix-adapter：exit0，70次富媒体/40次桥接及TypeScript适配层检查，不是完整上游测试。result.json绑定worker与源指纹。
- node tools/test-rich-quality.mjs RENDERER ../../work/lcode-fix-corpus：exit0，36/36。
- 本轮不改 TypeScript 生产适配器，复用 2.4.3-lumen.5。skin SHA256=942f83c6374316be35b651352f6bdee642c4d339092a0a806cf9c0b4b9545598；未重新声明干净依赖安装已通过。

## F3 — 真实窗口与交付验收进度

- node platforms/windows/lcode-smoke.mjs EXE CANDIDATE ../../work/lcode-fix-own-r3：exit0、29项、failure=null。真实随包LazyVim平铺先启动、浮窗Lcode后启动；Alt+F隐藏浮窗后实际Visual Space c o c送达；Ctrl+T l/h跨工作区返回原进程；Enter前无模型请求，Enter后原草稿/位置/未保存内容/FOLLOWUP_QUESTION完整；退出移除描述符和inbox。
- lcode-editor-draft.png已实际查看：LUMEN_RICH_ACCEPTANCE、中文文件路径、L1:C1–L1:C24与UNSAVED_CONTEXT均在原输入框。editor-context.json记录diskUnchanged=true、modified=true、realPane=true、unrelatedEntries=4200。
- node platforms/windows/smoke.mjs EXE CANDIDATE ../../work/lcode-fix-gui：exit0、138项、failure=null；真实ConPTY/wgpu，内部事件，不是OS键盘/IME验证。
- LUMEN_DISPLAY_CLARITY=1单独smoke：lcode-fix-clarity/result.json，exit0、4项（应用100/120/150/200%缩放）；不代表跨显示器DPI验证。
- package.mjs OLD_RUNTIME FINAL_RUNTIME EXE PLUGINS SKIN NOTICES：lcode-fix-package-final.log，exit0，9286载荷文件，新目录../Lumen-Iced-0.9.0-dev.13-windows-x64。候选和最终EXE相同；完整源/运行文件绑定由verify完成后另记。
- 复用官方服务：lcode-fix-shared/result.json，exit0、29项、failure=null；config-parity.json另有6项通过，serviceSurvived=true。真实CLIs/隔离服务/本机模拟模型；没有访问用户真实数据库。
- 完整verify结果见F5；最终ZIP另记封包核验结果。

## F4 — 失败与纠正

- 首次新增Rust验收引用App私有方法，编译exit101（lcode-fix-key-tests.log）；改用公开消息和工作区状态，r2单测/release通过。
- lcode-fix-own-r1/r2：实际Neovim发送已成功，但测试夹具覆写vim.notify后收到Noice警告，警告包含nvim_lcode_pane.lua文件名。宽泛lcode子串过滤误当失败回执，驱动先退出，原生验收stage60超时；两轮checks=3、failure非空，包装器exit1，不能按内部application exitStatus=0声称成功。
- r2增加editor-driver-error.json定位上述错误；修正为桥接专用消息前缀后r3完整29项通过。失败报告与真实PTY记录保留；未修改用户Noice配置。一次事后手动探测夹具时目录已清理，主动Ctrl+C退出1，不算验收。
- 一个四文档apply_patch同时Delete/Add同路径被工具拒绝，未应用；改为Update成功。这不影响生产构建/验收。

## F5 — 完整验收与旧版保留

- node platforms/windows/verify.mjs FINAL_EXE FINAL_RUNTIME ../../work/lcode-fix-gui：exit0，lcode-fix-verify.log和lcode-fix-gui/verification.{json,log}。128项Rust、Clippy、Lua/LazyVim、60次Shell启动压力通过；split/float/last退出60.22/43.69/49.22ms。
- sourceSha256=d68b2fdb705ab1f8f7022dc0a758e3c65f466e14eb9ee60f461d1942903170af；与最终包manifest相同。GUI/两条Lcode/清晰度实际使用候选目录，最终包EXE、插件、启动器/worker/skin等验证所依赖运行文件哈希全部一致；没有声称另在最终路径重跑GUI。
- editorFloatingAndTabs=true、editorSelectionChecks=14、editorAdapterTests=40、opencodeChecks=29、opencodeSharedConfigChecks=6、opencodeMathCases=36。独立官方TUI probe未重跑（opencodeTui=false），实际Lcode两路径已测；旧Companion/Native模式也未测试。
- ../../work/lcode-fix-preserved.json重新计算0.8.1/dev.11/dev.12 EXE、dev.11/dev.12 ZIP及三个旧标签。哈希与N5相同，旧标签仍分别指向a0b15efe5b1ae86e584fa762beb252d87bb86067、c14aad131a03ac9e2c782ee7de7bdcdd0746913a、65c634d92028699a06ce07e167e7bbcadcfa7b38；旧版未重新执行测试。

## F6 — 交付目录和 ZIP

- node platforms/windows/seal.mjs ../Lumen-Iced-0.9.0-dev.13-windows-x64 ../../work/lcode-fix-gui：exit0，lcode-fix-seal.log；包内包含实际 test-evidence。源码指纹和EXE身份见F2/F5。
- 启动程序：../Lumen-Iced-0.9.0-dev.13-windows-x64/Lumen-Iced.exe；EXE SHA256=393ef3d4d3b94cd3fff9f4278dec30859871c0714f9291f4acdbe468ca4e01cc。
- 便携ZIP：../Lumen-Iced-0.9.0-dev.13-windows-x64.zip，232398102字节；SHA256=3fb85d76c7f5beaffb3f39548c9a38a6a4305204c57a52c7b9a9fcf2603f3f4c，另有同名.sha256文件。
- ../../work/verify-editor-archive.ps1 -Archive ZIP -Report ../../work/lcode-fix-archive-verification.json：exit0，9579个载荷文件逐一哈希匹配，extraFiles=0。
- 升级必须从新目录启动并重新打开Neovim/Lcode；旧运行窗口不会自动更新。候选目录保留为中间输入，不能冒充最终封包。

## F7 — 本地提交、标签和独立恢复备份

- 分支fix/lcode-tabs-and-discovery；修复提交6ff4244d3c7defe974124440b9223daf394fafa8，tree=241bf1edad5251b04d6cd72f5934d1d5584d9a82；本地注释标签iced-v0.9.0-dev.13指向该提交。旧标签未移动。本轮没有GitHub推送。
- node tools/backup-source.mjs HEAD：exit0，../backups/Lumen-source-6ff4244d3c7d-2026-12-01T07-55-56-645Z。source.zip SHA256=68049f45b2fca9dfa93bf5ccf90f866d1dca5cd45b5eecafaa2026794318b29b；lumen-terminal.bundle SHA256=4f206129302c67d20365892317224fadc75cafd2cadab143fbe04213261a7672。
- ../../work/verify-lcode-fix-backup.ps1：exit0。两文件哈希重算一致；独立git clone --mirror到../../work/lcode-fix-source-restore.git，git fsck --full --strict通过，修复分支/发行标签读回同一提交，0.8.1/dev.12标签不变。报告lcode-fix-source-restore.json。
- 该备份包含源码和Git历史，不包含运行资产；资产身份见F6。后续纯文档提交和额外备份的实际HEAD/恢复身份在../../work/lcode-fix-final-identity.json记录，发行标签不移动。最终git状态也在那里记录，未提交/未跟踪文件不得从旧聊天推断。

## 历史记录（以下不是 dev.13 本轮结果）

# EVIDENCE — Neovim 与 Lcode 联动

2026-12-01，Asia/Shanghai；feature/nvim-lcode-context；Windows x64；Rust 1.91.1、Node 24.19.0、Bun 1.4.4。路径相对仓库根目录；N 是本轮结果，后续 D/G/R/Y/S/A/Q 均为历史记录。

## N1 — 实现与复现范围

- integrations/nvim/lcode.lua 与 bootstrap.lua：真实缓冲区选区、文件/行列、同目录目标、快捷键/命令。
- integrations/opencode/lumen-editor.ts + tools/opencode/patches.mjs：每个 TUI 自有 inbox、过期/大小/目录/模式校验、ack 和重复请求保护；原生 PromptRef 追加，不替换输入框。
- lcode 2.4.3-lumen.5，仅在 Lumen 内启用。所有端到端测试使用隔离 XDG/临时目录和本机 provider，不调用真实账户。

## N2 — 已通过的局部检查

- Neovim --headless -u NONE -n -i NONE -l tests/neovim/nvim_lcode.lua：退出0、12项通过。../../work/lcode-context-neovim-r3.{log,json}。
- node tools/test-opencode.mjs UPSTREAM BUN RENDERER MEDIA ../../work/context-adapter：退出0。70次原有富媒体组件测试、40次新桥接测试、TypeScript适配层检查；result.json 绑定源文件/二进制哈希。不是整个上游测试。
- node tools/test-rich-quality.mjs RENDERER ../../work/context-corpus：退出0，36/36公式实际worker栅格化通过。
- node --test tools/opencode/patches.test.mjs：退出0、2项通过；context-patch-unit.log。15个补丁/8个上游文件的往返及幂等通过，context-patch-roundtrip/result.json；不是干净环境依赖安装。
- node tools/check-architecture.mjs：退出0，context-architecture.log。
- cargo build --release --locked --workspace -j 4：context-build-r6.log 退出0。当前测试 EXE SHA256 14bdf74150d2dc4400486cbe42499f975953149119e4621faedce7ab0d78724e。
- Bun 从现有固定上游依赖构建：context-opencode-build.log 退出0，context-notices/build.json 绑定实际 skin/适配器/锁文件；没有声称 fresh install 通过。

## N3 — 实际联动与完整验收进度

真实 Neovim Visual 模式按映射键 coc，向实际 ConPTY/OpenCode 草稿发送中文路径、行列、未保存内容。context-lcode-r1/lcode-editor-draft.png 已人工查看；原草稿、快照、文件位置完整，Enter前provider日志无请求；Enter后请求含FOLLOWUP_QUESTION。文件仍为original disk content。该局部成功不代表完整回归通过。

最终 context-lcode-r5 与 context-shared 各26项全部通过，failure=null、exitStatus=0。两条路径都验证了原草稿保留、Enter前无请求、主动Enter后完整内容+FOLLOWUP_QUESTION进入provider，以及TUI退出后descriptor/inbox消失。shared/config-parity.json另有6项通过，serviceSurvived=true。正式包中Lua插件、bootstrap、launcher、worker、skin的manifest哈希与实际联动测试输入一致；GUI EXE哈希与最终包一致。

## N4 — 失败与纠正记录

- lcode-context-neovim-r1：结束中文字符的字节列是末字节，旧断言及Unicode列换算不正确；修正为getregionpos字节范围与charidx码点列。
- r2：Tab块选区断言误把屏幕宽度当字节数；实际getregion正确输出alpha 中 / beta+Tab，纠正测试。r3十二项通过。
- 首次架构检查遗漏RUSTUP_TOOLCHAIN=stable，rustup写临时文件被拒绝；设置后通过。没有改变系统Rust配置。
- context-lcode-r1/r2：完整回归stage15超时，选区已送达；缩放视口被长用户消息占满。
- r3补充lcode-zoom-search-1.png，实际截图确认视口在用户消息，向上滚动方向错误；人工终止该测试。r4改为向下滚动后缩放图片已实际显示（lcode-06-zoom.png），但后续PageUp需先回到回复末尾；该轮人工终止，未记为通过。
- context-build-r4：测试EXE仍占用时构建失败（os error 5）；终止自有测试会话后r5/r6重建通过。
- 所有失败/中断证据保留在work，不把启动命令、截图存在或部分通过写作整体完成。
- 中断测试后的CIM监听进程查询受沙箱限制失败；改用本机HTTP直接探测，r3/r4测试模型端口均ECONNREFUSED，见context-interrupted-fixture-cleanup.json；未声称全系统进程枚举成功。

## N5 — 最终包验收，2026-12-01

- node platforms/windows/smoke.mjs EXE RUNTIME ../../work/context-gui：退出0，138项检查、failure=null；内部事件+真实ConPTY/wgpu截图，不是OS键鼠输入验收。
- LUMEN_DISPLAY_CLARITY=1单独运行smoke：context-clarity/result.json退出0、4项通过；100/120/150/200%应用缩放，不代表跨显示器DPI已验证。
- node platforms/windows/verify.mjs FINAL_EXE FINAL_RUNTIME ../../work/context-gui：退出0；verification.json/log绑定sourceSha256=77d407793170e1f79af261d10c1885f5e08fb9d02a7b92516cea6b846f465011与当前EXE。126项Rust、Clippy、Lua/LazyVim、60次Shell启动压力通过；split/float/last退出65.77/49.52/49.78ms。独立官方TUI probe未重跑（opencodeTui=false）；实际Lcode两路径已测。
- 随包bin/nvim.exe在全新隔离LazyVim配置中加载bootstrap，normal/visual映射与:LcodeSend存在，实际Visual按键派发产生预期无目标提示，磁盘内容未改变；context-lazyvim-shortcut.{lua,json,log}退出0。headless不等于物理键盘。
- cargo fmt --all -- --check、git diff --check、Node验证/封包脚本语法检查退出0。补丁最终往返报告context-patch-roundtrip-final/result.json：15补丁/8文件、幂等与原文恢复通过。
- node platforms/windows/package.mjs ...：context-package-final.log退出0。node platforms/windows/seal.mjs FINAL_RUNTIME ../../work/context-gui：context-seal.log退出0。
- ../../work/verify-editor-archive.ps1：退出0，context-archive-verification.json中9529个载荷文件哈希全匹配、extraFiles=0。
- 程序：../Lumen-Iced-0.9.0-dev.12-windows-x64/Lumen-Iced.exe；SHA256=14bdf74150d2dc4400486cbe42499f975953149119e4621faedce7ab0d78724e。
- ZIP：../Lumen-Iced-0.9.0-dev.12-windows-x64.zip；SHA256=95772b5de79e9b0b55518a47e2af577bed59cf9e15cab3f34d4335d8c664ad10，232142695字节。候选目录不作为交付包。
- 旧0.8.1 EXE SHA256=16edb23cd5f90d3b5c5e3e2ff03e2c097c5bc1418b0ac9cac470c6012e47272c；dev.11 EXE=aec7cae3a106309dc76d8c146e9234923820b28e1904f6586d1b99eca01315f2；dev.11 ZIP=872e415cff6b901bc0a2e046e68ff1e74aca456e45d9e91c6f74d5f76756d42d，均与历史记录相同。

## 历史结果（本轮不据此宣称通过）

## N6 — 本地版本控制与可恢复备份

- 功能提交65c634d92028699a06ce07e167e7bbcadcfa7b38，分支feature/nvim-lcode-context，本地注释标签iced-v0.9.0-dev.12指向该提交。本轮没有push，不声称GitHub已包含此功能。
- node tools/backup-source.mjs HEAD退出0：../backups/Lumen-source-65c634d92028-2026-12-01T07-24-00-059Z；source.zip SHA256=0a8641f806c45755ca9a29ea5c859fa4245e812dac6cb7773e9facb33ff9c766，lumen-terminal.bundle SHA256=fc68b84a4cf3f5b6ba233d031af6c981fa77c11b509859969c8598792a5f2fd9。分别重算匹配。
- 独立git clone --bare到../../work/context-source-restore.git后git fsck --full退出0；HEAD和发行标签都读回相同功能提交。报告context-source-restore.json，日志context-source-restore.log。
- 此备份包含源码及完整Git历史，不含运行时；运行包和ZIP身份见N5。后续纯文档提交与其额外备份另记../../work/context-final-identity.json，发行标签不移动。

## 历史清晰度及更早记录

# EVIDENCE — 界面显示清晰度

2026-12-01，Asia/Shanghai；fix/display-clarity；0.9.0-dev.11；Windows x64，Rust 1.91.1，Node 24.19.0，Bun 1.4.4。
以下路径相对仓库根目录。后面的 R/Y/S/A/Q 是历史结果，不代替 D 系列本轮验证。

## G — 备份后续任务，2026-12-01

实际推送/readback 退出 0，源提交 c14aad131a03ac9e2c782ee7de7bdcdd0746913a，八个 dev.4–dev.11 标签逐一核验，所有原有远端引用不变。详见 [G1–G3](docs/ICED_0.9.0_DEV11_GITHUB_BACKUP.md)；最终本地完整备份和恢复报告为 ../../work/clarity-github-backup-20261201/final.json。

本次只备份和上传源码，不重跑 D 系列运行测试。CLI 401 和 Git 自带 SSH/sh 失败记录在 G3；原生 Windows OpenSSH 成功。按用户明确选择，运行包只保留本地，不上传 Release 附件。以下 D 系列为清晰度实现阶段的历史验证。

## D1 — 原因与实现

- Cargo.toml 禁用 Iced 默认功能时漏掉 web-colors/crisp。实际本地 Iced 0.14 源码中：iced_graphics/src/color.rs 在缺少 web-colors 时走线性空间混合；renderer::Quad 默认 snap 取决于 crisp。现恢复与 Iced 默认一致的 UI 配置。
- 这会改变深色背景上的半透明字形边缘亮度；普通文字原先也按实际窗口分辨率栅格化，未发现全窗口低分辨率纹理拉伸的证据。
- display::snap_text_origin 只把字形原点对齐物理像素，最大移动半个物理像素；不改变字符宽高、字号或公式定位。App 跟踪窗口 Opened/Rescaled，并计入用户缩放。
- 新增两个 Rust 回归：实际颜色打包/Quad 配置，以及 9 档组合缩放下 400 列不累积位置误差。相关文件 apps/lumen-desktop/src/{display,app,widget}.rs。
- acceptance/clarity.rs 仅由显式 --self-test + LUMEN_DISPLAY_CLARITY 进入，使用隔离的确定性测试内容。

## D2 — 本轮实际通过

- cargo check --offline --workspace -j 2：退出 0，../../work/clarity-check.log。
- cargo build --locked --offline --release --workspace -j 2：退出 0，../../work/clarity-release.log。
- cargo test --locked --offline --workspace -j 2：退出 0，126 passed，../../work/clarity-unit.log。
- node tools/check-architecture.mjs：退出 0，../../work/clarity-architecture.log。
- 前后同内容截图：../../work/clarity-before 和 clarity-after，各 4 项、failure=null、退出 0。前者是 dev.10 绘制配置加同一个测试入口，未覆盖旧发行 EXE；后者为交付 EXE。看 clarity-120.png 可见笔画边缘变化。不是显示器主观质量的通用量化结论。
- after/clarity-120.json：monitorScale=1，interfaceScale=1.2，pixelScale=1.2，font=14，cell=9×20。其余 100/150/200 同样保留字体与格子。
- node platforms/windows/smoke.mjs <dev.11 EXE> <dev.11 runtime> ../../work/clarity-gui：退出 0，138 项、failure=null，覆盖 Neovim、Yazi、Kitty/SIXEL、位置/裁剪、鼠标内部事件、浮窗及退出。不是物理键鼠/IME 测试。
- lcode-smoke.mjs 两条路径：../../work/clarity-lcode 和 clarity-shared，各 22 项、failure=null、退出 0；后者 config-parity.json 6 项，独立官方服务保持运行。全部使用隔离 XDG/temp 与本机模拟模型，不连接用户后台服务。
- tools/test-opencode.mjs：../../work/clarity-adapter-r2/result.json，70 次组件、类型检查通过；tools/test-rich-quality.mjs：../../work/clarity-corpus/result.json，36/36。
- platforms/windows/verify.mjs：../../work/clarity-gui/verification.json、verification.log；完成全部校验并生成通过报告，原命令退出码未单独留存。Clippy -D warnings、Lua/LazyVim、60 次 Shell 启动压力、退出等子检查通过。引用 LUMEN_CLARITY_EVIDENCE=clarity-after、LUMEN_LCODE_EVIDENCE=clarity-lcode、LUMEN_LCODE_SHARED_EVIDENCE=clarity-shared、LUMEN_LCODE_ADAPTER_EVIDENCE=clarity-adapter-r2、LUMEN_RICH_EVIDENCE=clarity-corpus（均为 work 下绝对路径）。
- 生产源码指纹：af008e6809b2739c13166c1cfac536f724f3bfa8287b716119c2413d11be4d33；EXE SHA256：aec7cae3a106309dc76d8c146e9234923820b28e1904f6586d1b99eca01315f2。

## D3 — 产物、版本与备份

- ../Lumen-Iced-0.9.0-dev.11-windows-x64/Lumen-Iced.exe；需完整目录。
- ../Lumen-Iced-0.9.0-dev.11-windows-x64.zip：SHA256 872e415cff6b901bc0a2e046e68ff1e74aca456e45d9e91c6f74d5f76756d42d。
- ../../work/clarity-archive-verification.json：9519 个载荷逐一核验，extraFiles=0；seal 日志 clarity-seal.log。
- 旧 Windows 0.8.1、dev.10 的 EXE，以及旧标签核验范围见 ../../work/clarity-final-identity.json；没有声称逐文件复测所有历史发行物。
- 起点的已验证备份见 ../../work/render-boundaries-final-identity.json。当前本地提交、标签、最终源码 bundle/zip 的哈希与恢复检查由 ../../work/clarity-final-identity.json 索引，避免自引用提交哈希。
- 清晰度实现阶段未推送 GitHub；后续源码推送见 G1。本次完整本地备份另含运行包，不包含私人 OpenCode 数据库。

## D4 — 失败与验证边界

- 首次 backup-source.mjs 因测试入口已修改导致工作区不干净而退出 1，未生成备份；沿用起点已独立恢复的历史备份。
- 首次架构检查未设置 RUSTUP_TOOLCHAIN=stable，rustup 更新临时文件被拒绝，退出 1；使用已安装 stable 后退出 0。
- clarity-package.log：首轮打包参数顺序错误，把现有 EXE 当作目标目录；防覆盖检查退出 1，没有覆写。改正顺序后 clarity-package-r2.log 退出 0。
- clarity-adapter/tui.log：测试媒体目录未创建，60 pass/10 fail，ENOENT；创建隔离目录后同一二进制在 clarity-adapter-r2 70 pass/0 fail。失败记录保留。
- 基线截图使用单显示器，未切换系统 DPI；Linux/macOS、ClearType、真实模型、用户论文、任意插件和全部竞态均没有本轮验证结论。

---

# 历史 EVIDENCE — 显示与应用适配边界收敛

本轮 R 系列：2026-12-01，Asia/Shanghai；分支 refactor/render-boundaries，版本 0.9.0-dev.10。
起点 21053772dafee3701d9dd791fcf5abe1b44f6146。以下路径相对项目根目录；历史 Y/S/A/Q 报告不代替本轮验证。
环境实测：Windows NT 10.0.26200.0 x64；rustc/cargo 1.91.1；Node v24.19.0；Bun 1.4.4。

## R1 — 实现与边界

- integrations/display-metrics.json 为单一显示契约，lumen-protocol/build.rs 生成 Rust 常量，Neovim metrics.lua 和 Lcode 读取/嵌入同一份数据。
- lumen-core/preview_layout.rs 统一最终基线、缩放、平移、背景和裁剪矩形；Iced widget 仅转换类型和绘制。
- presentation.rs 归一化通用控制消息和旧 OpenCode 标记；键位捕获与图片密度独立，退出 alternate screen、reset、stop 复位。
- 原 opencode.rs 归档到 legacy/opencode-api/client.rs，仓库无活跃调用；两个常规旧 API 单测退出活跃集合，新增两个控制协议测试。124 是本轮实跑结果，非复用旧数字。
- formula/legacy.rs 隔离 v1/v2 解码/排版，保留兼容；core 仍依赖媒体库，未宣称移除 Typst。
- tools/opencode/{patches,patch-engine}.mjs 分组和验证补丁；打包/验证来源哈希包含导入的补丁模块与共享显示参数。

## R2 — 实际命令和结果

工作目录 outputs/lumen-terminal。Rust 命令环境：RUSTUP_TOOLCHAIN=stable、CARGO_NET_OFFLINE=true、CARGO_INCREMENTAL=0、
CARGO_TARGET_DIR 指向 native/target；TEMP/TMP 指向 ../../work/workspace-test-temp。

| 命令/对象 | 本轮结果 | 日志/报告 |
| --- | --- | --- |
| cargo check --workspace --offline -j 4 | 退出 0 | ../../work/render-boundaries-check-initial.log |
| cargo fmt --all --check；git diff --check | 通过（无格式错误；README 换行提示不影响退出） | 本轮命令输出 |
| node tools/check-architecture.mjs | 退出 0；五包单向依赖、轻量契约、无 GUI 的布局核心 | ../../work/render-boundaries-architecture.log |
| cargo test --locked --workspace --offline -j 4 | 退出 0；124 passed；完整 verify 再次通过 | ../../work/render-boundaries-unit.log |
| cargo clippy --locked --workspace --all-targets --offline -j 4 -- -D warnings | 退出 0 | ../../work/render-boundaries-clippy.log |
| cargo build --locked --workspace --release --offline -j 4 | 退出 0 | ../../work/render-boundaries-release.log |
| node --test tools/opencode/patches.test.mjs | 退出 0；2 项，包含后置失配不写入 | ../../work/render-boundaries-patch-unit.log |
| node tools/test-opencode-patches.mjs UPSTREAM ../../work/render-boundaries-patches | 退出 0；11 处补丁，真实 7 文件往返和幂等 | ../../work/render-boundaries-patches/result.json |
| node tools/test-opencode.mjs … | 退出 0；70 次真实 OpenTUI 组件测试和限定范围类型检查 | ../../work/render-boundaries-adapter/result.json |
| node tools/test-rich-quality.mjs … | 退出 0；36/36 公式 | ../../work/render-boundaries-corpus/result.json |
| node platforms/windows/smoke.mjs EXE RUNTIME ../../work/render-boundaries-gui | 退出 0；138 GUI 检查 | ../../work/render-boundaries-gui/result.json |
| node platforms/windows/lcode-smoke.mjs EXE RUNTIME ../../work/render-boundaries-lcode-r2 | 退出 0；22 检查，使用自有后台 | ../../work/render-boundaries-lcode-r2/result.json |
| 同命令、evidence 为 render-boundaries-shared，附官方 CLI 参数 | 退出 0；22 检查、6 项配置共享，服务保留 | ../../work/render-boundaries-shared/config-parity.json |
| node platforms/windows/verify.mjs EXE RUNTIME ../../work/render-boundaries-gui | 退出 0；Lua/LazyVim、60 次启动压力、协议/显示/退出回归 | ../../work/render-boundaries-gui/verification.json、verification.log |

EXE=../Lumen-Iced-0.9.0-dev.10-windows-x64/Lumen-Iced.exe；RUNTIME 为其目录。
UPSTREAM=../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114。
OpenCode 2.4.3-lumen.4/latest 用 Bun 1.4.4 构建：从上游根执行 --tsconfig-override ./lumen.tsconfig.json
packages/cli/script/build.ts --single --skip-install --skip-web-ui --outdir=lumen-refactor-dist；设置 OPENCODE_VERSION、OPENCODE_CHANNEL、OPENCODE_TARGET=windows-x64。
已先检查输出路径位于该临时源目录且不存在，未覆盖旧构建目录。退出 0，日志 ../../work/render-boundaries-opencode-build.log。
来源清单 ../../work/render-boundaries-notices/build.json；不等于干净机器依赖安装或整个上游类型检查通过。

verify 设置 LUMEN_LCODE_EVIDENCE/LUMEN_LCODE_SHARED_EVIDENCE/LUMEN_LCODE_ADAPTER_EVIDENCE/LUMEN_RICH_EVIDENCE，
分别指向上述 lcode-r2、shared、adapter、corpus 目录的绝对路径。
verification 中 opencodePane=true 是当前 Lcode 路径；opencodeCompanion/opencodeNative=false 是已退休的旧实验，
opencodeTui=false 表示未额外运行原版 CLI 专用可选探针，不代表 Lcode 窗口未测。
三个独立 Shell 退出样本：split 60.3623 ms、float 49.4612 ms、last 49.7149 ms（exit-latency.json），不是统计性能保证。
已查看截图 58-baseline-wrap-split.png、85-yazi-floating-text-clear.png，以及 lcode-r2/lcode-02-reply.png；基线、清理与原位置富媒体可见。

## R3 — 运行产物与保留范围

- 独立运行目录 ../Lumen-Iced-0.9.0-dev.10-windows-x64；EXE SHA256：c7a2a6c84ee7be5d70ffda6d5c54b1e63697d615991ac82f6388e68fc85256be。
- seal.mjs 和 ../../work/verify-editor-archive.ps1 均退出 0；ZIP 9510 个载荷哈希全部一致、无额外文件。
- ZIP：../Lumen-Iced-0.9.0-dev.10-windows-x64.zip；SHA256：316b33ebfa118aae511f9c6a9ffb1bff89e691ed51ff7e56d1f01d47efe04a12。
- 报告 ../../work/render-boundaries-archive-verification.json，封包日志 ../../work/render-boundaries-seal.log。
- 保留核验 ../../work/render-boundaries-preservation.json：0.8.1 EXE、dev.9 EXE/ZIP 哈希未变，0.8.1 与 dev.9 标签与修改前 bundle 一致。
- 修改前完整 Git bundle 和源码 ZIP：../backups/Lumen-source-21053772dafe-2026-12-01T01-55-04-371Z；bundle verify 退出 0。
- 实现 checkpoint：4b13493ae1981a2a45e69e8f60d502cde122f91b，树 600c52c63b0d7b63083b9c6c70eda157a3f85479；该 checkpoint 核验时工作树干净。
- 源码备份 ../backups/Lumen-source-4b13493ae198-2026-12-01T02-26-31-591Z：bundle SHA256 44dbbcd813f5daf466e0e75e14fe4d8a5670b20b8acf8016232a7f7ddcd22393；source.zip SHA256 bf79a41ea69ce871bfae4e387eb1805e3db006a668f12dc689cb9963a059f4d5。
- node tools/backup-source.mjs HEAD、git clone --bare、git fsck --full --no-reflogs 均退出 0；独立恢复树与 checkpoint 一致。
- 恢复报告 ../../work/render-boundaries-code-identity.json；范围为 Git 对象和源树完整性，未在恢复目录重新编译，不包含运行二进制。
- 最终文档提交、开发标签和完整文档备份的身份由独立索引 ../../work/render-boundaries-final-identity.json 记录，避免源码文档自引用；以该索引和实际 git status 核对最后状态。
- 本轮未推送或合并 GitHub。源码 bundle、源码 ZIP、Windows 运行 ZIP 是不同产物。

## R4 — 失败、解除条件和未验证

- 首次 Lcode 测试 ../../work/render-boundaries-lcode/result.json：0 检查、stage 1 超时；测试脚本退出 1（应用本身退出 0，不作通过依据）。
  私有日志 ../../work/render-boundaries-lcode-fixture/data/opencode/log/opencode.log 显示本机服务连接 EACCES；PTY 已返回 DSR。
  申请并获得本会话网络权限后，同一个 EXE 和运行包在新目录 r2 中通过 22 项，未为该环境限制修改程序代码。
- 未隔离的官方 CLI --version 探针因用户日志目录 PermissionDenied 未成功；组合命令未独立保存其退出码，不能据此声称通过。
  后续 config-parity 在隔离目录中成功读取官方 2.4.3 和 skin 2.4.3-lumen.4，并通过共享验证。
- 开发阶段系统 python.exe 别名不可执行（退出 1），改用已有 Node 完成文件处理；不依赖新增 Python 安装。
- 不涉及真实模型账户、用户论文、任意第三方配置、物理键鼠/IME、Linux/macOS 桌面；这些未验证。
- 未迁移 Neovim UI/RPC，未根治所有潜在布局竞态；上游退出 finalizer 兜底和 LaTeX 兼容限制保持。
- 本轮没有运行整个 OpenCode 上游检查；旧报告中的依赖安装/整仓类型检查失败仍为历史结果。

<!-- HISTORICAL-EVIDENCE -->

# 以下为历史结果，本轮不以其代替验证

# EVIDENCE — Yazi 预览残留修复

## Y1 — 真实复现、修复和核心测试

2026-11-30，Windows x64，分支 feature/pane-opencode-tui；起点 dev.8 / 3283ad1ab088696fe85a2a568859eea0dcde24af。
环境：RUSTUP_TOOLCHAIN=stable（Rust 1.91.1），CARGO_NET_OFFLINE=true，CARGO_INCREMENTAL=0，
CARGO_TARGET_DIR=native/target 的绝对路径；TEMP/TMP=../../work/workspace-test-temp 的绝对路径。

- `cargo test --locked --offline -p lumen-iced yazi_image_to_text_cleanup -j4 -- --ignored --nocapture`，
  LUMEN_PROBE_RUNTIME 指向 dev.8 完整运行包，LUMEN_YAZI_PROBE_DIR 指向全新隔离目录。
- 修复前退出 101：../../work/yazi-clear-before.log；yazi-clear-before/result.json 中 before=1、after=1，
  已显示 LUMEN_YAZI_TEXT_PREVIEW。stream.bin 是本次测试专用文件的真实 PTY 输出，不含用户文档。
- 捕获包含 SIXEL 1657 bytes；切换时输出定位到预览区域的空格行，没有图片删除序列。
  [Yazi 上游对应清理方式](https://github.com/sxyazi/yazi/pull/309)。不是接收层丢失协议字节。
- 修复后同命令退出 0：../../work/yazi-clear-after.log；yazi-clear-after/result.json 中 before=1、after=0、graphicsErrors=0。
- `cargo test --locked --offline -p lumen-core -j4` 退出 0：../../work/yazi-clear-core.log，65 项通过。
  三项新增测试覆盖真实空格序列、精确区域擦除、中文/换行/不换行和保留 Kitty。
- 初次 GUI 验收退出 1：../../work/yazi-clear-regression/result.json，57 项通过后阶段 235 超时。
  文本已切换，仍有 1 个图片对象。扩展真实 PTY 探针复现退出 101：yazi-clear-resize-before.log。
  result.json 显示旧 SIXEL 位于 row=-14，afterResize=1、afterEnlarge=1；说明缩小后的屏幕外对象仍被保留。
- 增补 alternate-screen resize 的 SIXEL 裁剪；Kitty 仍保留独立生命周期。
  yazi-clear-resize-after.log 退出 0，before=1、after=0、afterResize=0、afterEnlarge=0、graphicsErrors=0。
  最终 yazi-clear-core-final.log：66 项核心测试通过（新增四项），退出 0。

## Y2 — 最终构建与回归

- 首次 Clippy 退出 101：../../work/yazi-clear-clippy-preflight.log，测试闭包显式 drop 被 drop_non_drop 拒绝。
  移除多余 drop 后 `cargo clippy --locked --offline --workspace --all-targets -j4 -- -D warnings` 退出 0，
  ../../work/yazi-clear-clippy.log。未禁用 lint。
- `cargo build --release --locked --offline --workspace -j4` 退出 0：../../work/yazi-clear-build.log。
- 最终 release 构建退出 0：yazi-clear-build-r3.log；Clippy 退出 0：yazi-clear-clippy-final.log。
  组装 yazi-clear-package-r3.log 退出 0，最终 EXE SHA256 为
  `73e0eb740329dbed628bedd7e5c5e47b14460f2440250410be7f2c24f31c4aa0`。
- 最终 Lcode yazi-clear-lcode-final / yazi-clear-shared-final 两条路径各 22 项通过、failure=null、exitStatus=0，
  共享路径 config-parity.json 的 6 项通过；对应两个 *-final.log 退出 0。隔离 XDG、本地假模型，不是实际模型账户验收。
- yazi-clear-adapter/result.json：70 次 OpenTUI 组件测试及限定类型检查通过；yazi-clear-corpus/result.json：36/36 公式通过，命令均退出 0。
  helper SHA256 为 `5f3aa7f11fa36a9ed6c8ee61800ca376fc06e9f9f2a3ddf02cd6c0ee6ef74cb7`，最终 verify 会核对其匹配。
- 已查看最终 GUI 的 85-yazi-floating-text-clear.png 和 86-yazi-directory-clear.png；右侧分别为 No image here / contents.txt，没有旧图覆盖。
- `node tools/check-architecture.mjs` 退出 0：../../work/yazi-clear-architecture.log，四包单向依赖边界通过。
- 最终 `node platforms/windows/smoke.mjs <EXE> <runtime> ../../work/yazi-clear-regression-final` 退出 0，
  result.json：138 项通过、failure=null、exitStatus=0，EXE 哈希同上。
  覆盖四项新增清理场景及既有 Neovim/Kitty/SIXEL/公式/PDF/浮窗/退出回归；media-pane/split 退出采样 60/80 ms。
  测试使用内部输入事件、真实 ConPTY 与 wgpu 截图，不代表物理键鼠/IME 验收。
- 最终 `node platforms/windows/verify.mjs <EXE> <runtime> ../../work/yazi-clear-regression-final` 退出 0，
  yazi-clear-verify-final.log、yazi-clear-regression-final/verification.json / verification.log。
  124 项 Rust、Clippy、60 次 Shell 启动压力、Lua/LazyVim、退出延迟和上述 Lcode/公式证据均核验通过，yaziCleanup=true。
  源指纹 `5c9d71180457313940f10e138b210bc0f039e4b4204805c3c00d90ca3f2224ed`。
  真实 Shell 退出采样 split/float/last 为 82.799/60.3387/71.5815 ms，不代表所有场景的上界。
  环境另设 LUMEN_LCODE_EVIDENCE=yazi-clear-lcode-final、LUMEN_LCODE_SHARED_EVIDENCE=yazi-clear-shared-final、
  LUMEN_LCODE_ADAPTER_EVIDENCE=yazi-clear-adapter、LUMEN_RICH_EVIDENCE=yazi-clear-corpus 的绝对路径。
- 首次 Lcode 两条路径因沙箱阻止本机服务连接失败：yazi-clear-lcode.log（阶段 1 超时）、yazi-clear-shared.log（EACCES），退出均为 1。
  获得网络权限后共享路径 yazi-clear-shared-r2 通过 22 项和 6 项配置共享检查；此为中间二进制结果，最终需重跑。
- yazi-clear-lcode-r2.log 退出 1：截图时窗口尺寸为零；没有放宽或跳过截图断言，后续另用新目录重跑。
- 先前两次未交付组装保存在 ../../work/yazi-clear-package-initial、yazi-clear-package-r2。
  初次候选在审阅中修正测试阶段编号，第二次发现上述缩放残留；最终交付以 Y3 为准。

## Y3 — 封包、版本与备份

- 实现提交 `b2a8f010b489abba86b6f66204578608bd1e5d9f`，feature/pane-opencode-tui。
- `node tools/backup-source.mjs HEAD` 退出 0，../../work/yazi-clear-code-backup.json。
  源码备份 ../backups/Lumen-source-b2a8f010b489-2026-11-30T14-01-25-359Z。
- `../../work/verify-lcode-backup.ps1 -Backup <上项路径> -Restore ../../work/yazi-clear-code-restore.git -Report ../../work/yazi-clear-code-restore.json`
  退出 0：两个备份文件哈希一致，独立 mirror clone 和 git fsck --full --strict 通过；恢复分支等于实现提交，0.8.1 标签未变。
- ../../work/yazi-clear-preservation.json：dev.8 EXE/ZIP 与旧交付哈希相同；0.8.1 EXE/标签相同、ZIP 保留（0.8.1 ZIP 本轮未重算哈希）。
- `node platforms/windows/seal.mjs ../Lumen-Iced-0.9.0-dev.9-windows-x64 ../../work/yazi-clear-regression-final` 退出 0，
  ../../work/yazi-clear-seal.log；新程序 ../Lumen-Iced-0.9.0-dev.9-windows-x64/Lumen-Iced.exe。
- 同名 ZIP 为 231887451 字节，SHA256 `a5d46f2c2a4c03f9638c98166dd8b5af9ddc2f3b5db68671eca6bd714a62b379`。
  `../../work/verify-editor-archive.ps1 -Archive ../Lumen-Iced-0.9.0-dev.9-windows-x64.zip -Report ../../work/yazi-clear-archive-verification.json`
  退出 0：9509 个载荷逐项通过 SHA256，额外文件 0。包内 test-evidence 含本轮最终截图与回归记录。
- 最终文档 checkpoint、iced-v0.9.0-dev.9 标签、完整源码备份/独立恢复与清洁工作树的核验索引：
  ../../work/yazi-clear-final-identity.json；备份详情 yazi-clear-final-backup.json，恢复详情 yazi-clear-final-restore.json。
  索引通过实际 Git/文件/哈希断言生成，不依赖自引用提交号；以文件中的实测字段为准。
- 本轮未推送 GitHub。物理键鼠/IME、用户原始论文、自定义 Yazi 插件、Linux/macOS 未验证；没有声称完整上游类型检查通过。

## 历史：dev.8 OpenCode 配置共享与深色界面（S 系列）

以下为上次任务保存的结果，本轮是否重跑以 Y 系列为准。

2026-11-30，Windows x64，Rust stable 1.91.1、Bun 1.4.4、Node 24.19.0。
路径相对仓库。起点 dacfe37a8064af77d30febf2a345b911b2446026 / iced-v0.9.0-dev.7。
下方 A/Q 系列为保留的历史记录，不替代本轮证明。

## S1 — 实现与构建

- 旧通道 lumen 使 database-path.ts、service-config.ts 和 TUI storage.tsx 使用分开的数据路径；启动器还强制 standalone。
- 新版本通道 latest，共用官方路径；已有服务不因皮肤版本后缀替换，无服务时自有后端继承保存的 service.env。
- 修改位于 tools/prepare-opencode.mjs、crates/lumen-platform/src/bin/lumen-opencode.rs；界面位于 apps/lumen-desktop/src/chrome.rs 和 app.rs。
- cargo build --release --locked --offline --workspace -j4 初次通过；最终界面调整后 cargo build --release --locked --offline -p lumen-iced -j4 退出 0。
  日志 ../../work/shared-ui-build.log、shared-ui-build-r4.log。最终候选 EXE SHA256 2038d40d105669eba70ef40fe24444b51e1feab4abf613d2d24fe0f6a9614bb9。
- 上游实际生成 2.4.3-lumen.3 / latest 二进制，实际 --version 已验证；SHA256 356d1b752f3450ea67459340bf08afdf473c3b14e6fd8f7fc264ac8eb5c8882d。
  构建日志 shared-ui-opencode-build.log；来源、脚本、依赖锁与许可哈希见 shared-ui-notices/build.json。
- Cargo.lock 仅四个工作区包由 dev.7 改为 dev.8，未变更第三方 Rust 依赖。

## S2 — 实际测试

- node platforms/windows/lcode-smoke.mjs native/target/release/lumen-iced.exe ../Lumen-Iced-0.9.0-dev.8-windows-x64 ../../work/shared-ui-lcode-final：退出 0，22 项通过，failure=null。
  无服务路径使用 canonicalOwnedFallback=true，保存 service.env 的测试凭据确实到达本地模型；无持久守护服务和 lumen 数据库。
- 同一命令的证据目录改为 shared-ui-shared-final，并附加本机官方 @opencode/cli/bin/opencode.exe：退出 0，22 项通过，配置共享另 6 项通过。
  config-parity.json 证明官方 2.4.3/皮肤的配置和显式覆盖路径相同、官方会话可读、官方 CLI 读到 Lcode 回复、原服务 PID/注册 ID 未变且退出后存活、TUI 状态在 latest/tui。
- 两条路径均使用隔离 XDG、本地假模型、实际 ConPTY/wgpu 与内部按键事件；不接触个人模型账户，不代表物理键鼠/IME 验收。
- 已查看 shared-ui-shared-final/lcode-settings.png、lcode-05-floating.png；设置和浮窗内容完整，低饱和深色与边界正确。设置不改变终端行列数、Esc 在 Lcode 内关闭设置通过。
- shared-ui-adapter/result.json：70 次真实 OpenTUI Markdown/ImageRenderable 组件测试与适配器限定类型检查通过，退出 0。
- shared-ui-corpus/result.json：36/36 公式语料通过，退出 0，最终 helper SHA256 0a493893a345e3668bd3428d453c73f279b8587be2a8db44ee114e7633c55a0a。
- 最终 shared-ui-regression-final/result.json：134 项 GUI 通过，failure=null、exitStatus=0，EXE SHA256 与 S1 最终构建相同。
  media-pane/split 退出分别为 46/63 ms（本次采样，非所有场景上界）。
- 最终 platforms/windows/verify.mjs 退出 0：120 项 Rust、Clippy、60 次 Shell 启动输入压力、退出延迟、Lua/LazyVim 验证通过。
  日志 ../../work/shared-ui-verify-final.log、shared-ui-regression-final/verification.log；汇总 verification.json。
  传入 LUMEN_LCODE_EVIDENCE=shared-ui-lcode-final、LUMEN_LCODE_SHARED_EVIDENCE=shared-ui-shared-final、LUMEN_LCODE_ADAPTER_EVIDENCE=shared-ui-adapter、LUMEN_RICH_EVIDENCE=shared-ui-corpus 的绝对路径。

## S3 — 失败与边界

- shared-ui-check.log：首次 cargo check 退出 101，footer 借用局部 mode 字符串；改为拥有文本后 shared-ui-check-r2.log 退出 0。
- shared-ui-package.log：首次封包遗漏 RUSTUP_TOOLCHAIN=stable，rustup 临时目录拒绝访问，退出 1；失败新目录保存在 shared-ui-package-incomplete。
  正确环境重试退出 0；初版和 r3 候选保留在 work/shared-ui-package-initial、shared-ui-package-r3，最终产物见 S4。
- shared-ui-shared-run.log、shared-ui-shared-r2-run.log：新测试误认为 --version 无前缀、session API 无 data 包装，分别退出 1；修正断言后 shared-ui-shared-final 完整通过。
- shared-ui-lcode/result.json：200% 固定窗口高度未产生预期裁剪，测试失败；改为主动滚动到源裁剪边界，最终两条路径通过，未删减裁剪断言。
- shared-ui-upstream-check.log：bun run check 退出 1，缺 @opencode/plugin、@opencode/script/pack、@cloudflare/workers-types 等工作区依赖；全上游检查未通过。
- 最初直接执行 --version 被用户日志目录权限阻止；后续 CLI 全部在隔离 XDG 环境验证，不申请访问个人日志。
- 首次 verify 在 Clippy 阶段退出 1（shared-ui-verify.log）：两个 opaque 已返回 Element，多余 .into() 被拒绝。
  移除转换后 shared-ui-clippy-r2.log 退出 0；重建最终二进制并重新执行两条 TUI 和完整 GUI 验收。
- 架构检查首次遗漏 stable 环境同样触发 rustup 权限错误；正确环境下 shared-ui-architecture.log 退出 0，四包依赖边界通过。
- macOS/Linux、真实模型、物理键鼠、任意未来 OpenCode 服务 API 本轮未验证；旧 lumen 数据不自动合并，已有 LaTeX/Markdown/退出 finalizer 限制保持。

## S4 — 最终运行包和旧版保留

- 最终组装日志 ../../work/shared-ui-package-release.log；新候选在 shared-ui-release 构建，测试完成后移动到 ../Lumen-Iced-0.9.0-dev.8-windows-x64，未覆盖旧发行物。
- node platforms/windows/seal.mjs ../Lumen-Iced-0.9.0-dev.8-windows-x64 ../../work/shared-ui-regression-final 退出 0。
  日志 ../../work/shared-ui-seal.log，源码指纹 7489cf1554cd8fb8941964e95bdedca42cdb35ea64861a9b67eba0115af96e88。
- EXE：../Lumen-Iced-0.9.0-dev.8-windows-x64/Lumen-Iced.exe，SHA256 2038d40d105669eba70ef40fe24444b51e1feab4abf613d2d24fe0f6a9614bb9。
- ZIP：../Lumen-Iced-0.9.0-dev.8-windows-x64.zip，SHA256 13e7bb5f5b0cd6c6ed3e292247008b6932d5c33083247151c8f084dfde800dcf。
- ../../work/verify-editor-archive.ps1 退出 0：9505 个载荷逐项哈希通过、额外文件 0；报告 ../../work/shared-ui-archive-verification.json。
  包内 test-evidence 包含最终 GUI、Lcode 两条路径、6 项配置共享、组件和公式语料证据。
- ../../work/shared-ui-preservation.json：dev.7 EXE/ZIP 哈希与上次交付一致；0.8.1 标签不变、EXE 与其清单相同、ZIP 保留（0.8.1 ZIP 未重算哈希）。

## S5 — 源码 checkpoint 和恢复

- 实现提交 c15c5f7f29bf63e7b93463edec788ab126a36788，分支 feature/pane-opencode-tui。该 checkpoint 的文档仍记录验收进行中。
- node tools/backup-source.mjs HEAD 退出 0；../../work/shared-ui-code-backup.json 记录源码 ZIP 和完整 Git bundle 的 SHA256。
  备份目录 ../backups/Lumen-source-c15c5f7f29bf-2026-11-30T12-35-44-721Z。
- ../../work/verify-lcode-backup.ps1 退出 0：哈希匹配、独立 clone --mirror、fsck --full --strict、分支提交和 0.8.1 标签一致。
  恢复报告 ../../work/shared-ui-code-restore.json。运行资产不在源码 bundle 内；本轮未推送 GitHub。
- 最终交付身份索引：../../work/shared-ui-final-identity.json，记录最终文档 checkpoint、dev.8 标签、完整备份、恢复标签核验和工作树状态。

## 历史记录：Alt+F 修复（A 系列）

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
