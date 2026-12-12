# Lumen 不变量与回归覆盖

起点为 `5a07b8a51c14987896a9053511d604ae4eb32b8a`。这里记录可从代码推导的性质、
实际反例和相应测试。实现、平台和历史覆盖按所列范围判定。

## 公式位置与裁剪

设 `M` 是 `Formulas::placements` 按锚点建立的映射，`P` 是按原顺序加入结果的绝对位置预览。
旧算法只有在查到 `M` 的条目后才会从网格追加位置。因此 `M = ∅` 时，其输出恒等于 `P`，
直接返回 `P` 与扫描网格等价。若 `M ≠ ∅`，设 `a` 为最小键。对字符值 `v < a`，
`v & !127 ≤ v < a`，所以该字符必然无法找到锚点，可以跳过查找。

一段被换行切开的锚点，若片段首单元格位于网格列 `c`，其码位相对锚点的偏移为 `d`，
则完整图像的列为 `c − d`。裁剪矩形仅与当前片段和视口求交。对于带测量基线的行内公式，
纵向放置满足 `图像顶部 + 缩放后的基线 = 正文基线 + 光学校正`，裁剪方程不含这几项。

`absolute_placements_do_not_depend_on_terminal_cell_contents` 使用空列表、绝对位置列表、
中文与私有区字符验证第一条性质。`wrapped_slot_fragments_keep_their_alignment_when_clipped`
覆盖 168 种窗口宽度、锚点区间和断行位置的组合，检查两个片段的确切位置及裁剪前后图像边界。

## 分屏矩形

旧版每层先按比例分配长度，再从两侧各减 2。长度 1000 且连续八次按一半拆分时，
其中一个叶子的长度为 `1004 / 2⁸ − 4 = −0.078125`。
`nested_pane_rectangles_are_nonnegative_and_stay_inside_the_root` 首次运行也在零尺寸输入上
得到宽度 `−2`，退出码为 101。

设父矩形在分割方向上的长度为 `L ≥ 0`，`k ∈ [0.15, 0.85]`，`a = Lk`，`b = L − a`，
半间距 `g = min(2, a/2, b/2)`。以父矩形起点为零，两段分别为 `[0, a − g]` 与 `[a + g, L]`。
由 `0 ≤ g ≤ min(a/2, b/2)` 可得 `0 ≤ a − g ≤ a + g ≤ L`。另一方向沿用父区间。
叶子直接返回其矩形。由树结构归纳，所有叶子都包含在根矩形中，两侧子树的内部互不重叠。
这个推导使用实数。实际 `f32` 实现通过 384 组有限尺寸与嵌套布局测试，
端点比较允许 0.001 逻辑像素的舍入误差。Iced 窗格自身的最小尺寸另有约束。

## SIXEL 写入与 Kitty 生命周期

`sixel_overwrites_at_the_slice_limit_keep_every_kitty_placement` 使用实际图形指令建立
56 个 Kitty 放置项及 8 张相互重叠的 SIXEL 图像。旧代码在列索引为 52 的位置执行普通文字覆盖时，
将 Kitty 放置项从 56 个减到 48 个。复现测试退出码为 101。

令 `K` 为文字覆盖后暂存列表里的 Kitty 数量，`S` 为 SIXEL 切片数量，`M` 为切片上限。
文字路径让 Kitty 原样进入暂存列表，随后只从 SIXEL 中删除 `max(0, K + S − M)` 个切片。
只要 `K ≤ M`，需要删除的数量至多为 `S`。稳定过滤保留 Kitty 的内容、图像身份、坐标和顺序，
并保证结果数不超过 `M`。`sixel_coverage_only_shrinks_on_resize_and_yazi_blank_overwrites`
另外用 150 组原始尺寸与裁剪尺寸核对视口缩回、放大以及按行覆盖空格后的单元格覆盖范围。

## 键盘与终端流

- 在没有模态窗口、使用纯 Ctrl+T 和允许的方向键时，左移与右移相互抵消。
  `((i + 1) mod N + N − 1) mod N = i` 对 `0 ≤ i < N` 且 `N > 0` 成立。
  `ctrl_t_switches_workspaces_while_application_keys_are_captured_or_locked` 验证 1–16 个工作区的每个起点，
  覆盖 Shell 与应用按键模式、锁定与解锁，并检查返回时的活动窗格身份。
- `mixed_terminal_output_preserves_replies_and_placements_across_chunk_boundaries` 对 9 组坐标枚举报文的每一个单切点，
  另测试逐字节输入。用例包含 UTF-8 宽字符、Kitty、SIXEL、应用报告像素尺寸和 DSR/DA 回复顺序，
  并检查离开备用屏幕后清理。该用例的报文范围不包含同步输出的超时路径。

## 历史修复的核对范围

以下索引以当前分支可见的修复提交和现有用例为依据。路径表示用例入口，单独的用例结果以运行记录为准。

| 版本或提交 | 对应覆盖 | 范围 |
| --- | --- | --- |
| `4648c8e` Lcode Alt+N 与 `819dee9` Alt+F | `app.rs` 的 Alt+N/Alt+F 用例 | 已有有限状态组合，覆盖应用捕获、锁定、浮窗、保留原窗格 |
| `6ff4244` Ctrl+T、隐藏浮窗发现 | 上述 Ctrl+T 循环性质，[编辑器探测用例](../tests/neovim/nvim_lcode.lua) | 工作区导航已扩展，编辑器发现仍依赖集成样本 |
| `57b91d6` 原生正文、`cb1c535` LaTeX 兼容 | [OpenTUI 用例](../tests/opencode/lumen-markdown.test.ts) 和 [TeX 语料](../tests/opencode/math-corpus.json) | 样本覆盖正文、窄屏、列表、引用与错误处理，整体排版仍需要视觉验收 |
| `b2a8f01` Yazi 残影 | `terminal_properties.rs` 的尺寸、覆盖和切片容量用例 | 已扩展为多尺寸性质，覆盖混用 Kitty/SIXEL 的新增反例 |
| `59b5e4c` 重复公式、`a0b15ef` 稀疏行、`e7a1304` 行高 | 上述锚点片段测试，[实际 TUI 回流](../tests/neovim/nvim_reflow_ui.lua)、[行高用例](../tests/neovim/nvim_lineheight_ui.lua) | Rust 侧裁剪已有性质，Neovim 生产端仍用固定 UI 过程 |
| `c14aad1` 字体清晰度、`051dde4` 预览操作、`b271731` 交互 | [Windows 验收入口](../platforms/windows/smoke.mjs) | 真实窗口和输入路径的场景验收，字体视觉质量未形式化 |
| `6b5f2f9` 跨平台解码器接口、`e3504c4` ConPTY 选择 | [CI](../.github/workflows/ci.yml)、Windows 真实 PTY 验收 | 平台对应的编译或运行证据，不能由共享模型直接推导 |

历史发行提交包含合并修复，早期 Tauri 仍可从归档回看。本表没有穷举所有版本的缺陷或不变量。

## 性能、体积和复现

2026-12-11，Windows x64，Intel Core i5-14600KF，Rust 1.91.1。基准构造固定网格并直接调用
`Formulas::placements`。每个结果取七次独立计时的中位数，每次至少 80 毫秒。
端到端窗口帧时间没有用这组数据估计。

| 网格 | 空预览前 → 后 | 一个绝对位置预览前 → 后 | 一个行内锚点前 → 后 |
| --- | ---: | ---: | ---: |
| 80×24 | 1450.43 → 7.48 ns | 1485.90 → 37.68 ns | 11372.17 → 1607.18 ns |
| 160×48 | 5263.54 → 7.44 ns | 5350.02 → 38.11 ns | 44281.98 → 5606.33 ns |
| 240×80 | 13045.08 → 7.44 ns | 13180.14 → 37.51 ns | 109052.60 → 13576.04 ns |

可用下列命令重新运行。基线和候选程序使用相同基准代码。表格取最终候选实测
`placement-final.log` 和随后复测的原始基线二进制 `placement-before-repeat.log`。

```powershell
$env:RUSTUP_TOOLCHAIN='stable'
cargo test --locked --offline --release -p lumen-core --lib placement_scan_benchmark -- --ignored --nocapture
cargo test --locked --offline --workspace
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
node tools/check-architecture.mjs
```

按 Rust、Lua、TypeScript、JavaScript、构建脚本、CSS 和 HTML 的物理行数计，包含测试，
从基线的 40,514 行变为工作区的 22,110 行，减少 45.43%。其中 18,716 行来自两份旧归档的移出。
本轮修改的四个核心实现文件合计净减 76 行生产代码，现役工作区总行数因新增测试而增加。
归档的 182 个文件可从 `macos-dev-base-2026-12-01:legacy` 恢复，目录树对象为
`0e9e5613adb5efd54c220d236e25ad03606be052`。本地 `historical-source.zip` 逐文件对照 Git 对象，
其中 3 个 PowerShell 文件在校验时按 Git 规则归一化了换行。

本机原始日志位于从仓库根目录可达的 `../../work/lumen-ambitious-20261211/`。
基线 131 项 Rust 测试通过，修改后 137 项通过，另有 7 项默认忽略。
`final-cargo-test.log`、`clippy-final.log`、`architecture.log` 分别记录对应退出为 0 的检查结果。
两个反例分别记录于 `counterexample-before.log` 与 `sixel-counterexample-before.log`。
`release-build.log` 记录 Windows Release 构建通过。`windows-gui/result.json` 记录该 EXE
在原 dev.15 运行时中的 138 项真实 ConPTY/Iced 检查，状态为 0，`failure` 为 `null`。
`windows-lcode/result.json` 记录首轮 Lcode 在启动时连接本机服务遇到 `EACCES`，包装器退出为 1。
`windows-lcode-r2/result.json` 记录授权回环连接后的 31 项通过及阶段 20 超时，包装器仍退出为 1。
当时 PTY 已收到备用屏幕退出和展示结束标记，图像数为 0，屏幕上只有一个 PowerShell 提示符，
末行显示 `>`。验收改为核对当前提示符并保留后续实际命令回执检查，适配提示符换行的情况。
只调整该验收条件后重新构建，`windows-lcode-r3/result.json` 记录 34 项通过，包装器退出为 0，
`failure` 为 `null`。检查包含返回相同 PowerShell 进程、执行新命令、清理 Kitty 图片与编辑器临时文件。
通用 Windows 验收的 EXE 哈希以 `windows-gui/result.json` 为准，Lcode 重跑的 EXE 哈希单独记录。
这两次构建的变化仅在显式 `--self-test` 的 Lcode 验收代码。Linux、macOS 与真实模型账号未参与本轮运行。
