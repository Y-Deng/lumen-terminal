# Lumen Rune 0.1.0-alpha.11 · Neovim 逐元素预览验证

2026-12-26 在 Windows x64、RTX 5060 Ti、wgpu DX12 和内置 Neovim 0.12.6 上测试。所有操作都使用独立样例。打开 `test-evidence/focus/fixture.md` 或 `fixture.tex` 后按 `4G`，再用 `h`、`l` 移动，便可复现截图里的操作。

| 范围 | 结果 | 随包记录 |
|---|---|---|
| Rune 实际窗口，Markdown 第 4 行 | 进入粗体时只显示这对星号。斜体、删除线、代码、链接和行内公式保持预览。6 个矢量区域不变 | `test-evidence/focus/preview.png`、`editing.png` |
| Rune 实际窗口，TeX 第 4 行 | 插入模式展开橙色命令，同行斜体和蓝色文字保持预览。下一行中文保留样式。嵌入蓝色文字的公式继承颜色 | `test-evidence/focus/tex-insert.png`、`tex-restored.png` |
| 两套实际窗口样例 | TeX 的矢量区域数在进入公式和移出时为 8 → 7 → 8，左右分屏和换行后共 16 个。退出 Neovim 后无残留。两个样例目录的源文件均未变化 | `test-evidence/gui.txt`、`focus/`、`after/` |
| 内置 LazyVim，读取实际单元格与预览消息 | 共 132 次屏幕检查。无公式 Markdown 32 次，混合 Markdown 69 次，TeX 31 次。覆盖起止标记、同一行、嵌套、代码块、引用、图注、移动、输入、撤销与重新启用。未手工强制重绘，三个文件内容保持不变 | `test-evidence/checks/` |
| 支持的公式和非法输入 | 55 个正例全部生成有效矢量文件，12 个反例均被拒绝。另由 Rust 单测直接比较图层 RGBA，检查颜色切换与分组恢复 | `test-evidence/latex.json`、`tests.txt` |
| Rust 和 Neovim 回归 | Rust release 131 项通过。另有 16 组 Neovim 脚本和 1 组长文档脚本通过，涵盖分屏、反向滚动、密集公式、PNG、GIF、PDF、TikZ、弹窗及缓存清理 | `test-evidence/tests.txt`、`long-check.txt` |

长文档使用内置 Neovim、真实预览进程和无界面传输，检查了 2,402 行、1,200 处公式、240 个图片引用。依次跳转至第 3、1803、2393、703、3 行，分别核对相邻公式和图片。普通正文没有生成整段预览。计数用于验证显示内容，本次没有评估输入延迟、帧率、其他系统或真实 Lcode 会话。

开发过程中发现并修正了 Markdown 解析器加载过早、`\verb` 后的字节偏移和代码块收起后正文偏移一行。回归脚本曾漏计常驻进程的解码请求，把阅读器的空目录误判为 TikZ 缓存，还把补全建议当成原文。已分别检查解码请求、目录内容及缓冲区实际字节。原有 64 条请求上限保持不变，公式批测分批发送。新增混排样例比常规样例多一处行内公式，两者分别校验 6 和 5 个 Markdown 区域。

从仓库根目录设置好 `$app` 与 `$dest` 后，用以下命令复测。各输出目录须为新目录。

~~~powershell
node "$app/test-focus.mjs" $dest ../focus-check
node "$app/typeset-smoke.mjs" $dest ../focus-gui --focus
node "$app/typeset-smoke.mjs" $dest ../editor-gui --editor-only
node "$app/measure-latex.mjs" $dest ../latex-check
cargo test --release --offline --locked --manifest-path "$app/Cargo.toml" -- --include-ignored
cargo test --release --offline --locked --lib -p lumen-media -p lumen-core -- --include-ignored
~~~

运行包复用了已校验的 alpha.10 压缩包中的未改动依赖。主程序、矢量排版进程和备用媒体组件均由本次源码重新编译。没有从空白环境重装所有第三方工具。完整文件清单及本地源码提交见 `manifest.json`。

---

以下是历史记录，测试与证据路径对应各自版本的运行包。

# 历史记录 · Lumen Rune 0.1.0-alpha.10 · Neovim 局部预览验证

2026-12-23 在 Windows x64、RTX 5060 Ti、wgpu DX12 和内置 Neovim 上验证。使用与 alpha.9 相同的独立样例，不涉及用户的论文。可用 `nvim test-evidence/after/fixture.tex` 打开样例。把光标从第一行移到第二行的文字，再移入 `$J=1$`，观察同一行的另一处公式。

| 操作 | 实测 | 随包记录 |
|---|---|---|
| 对照 alpha.9 的同一 TeX 文件 | 旧版整段排版有 12 个矢量区域。新版只绘制 5 个行内公式、1 个标题、1 个独立公式和 1 个表格。引用用 Neovim 原生文字显示 | `test-evidence/before/latex.png` 和 `test-evidence/after/latex.png` |
| 在普通行进入插入模式，再移到含公式句子的正文中 | 两步均保留全部 8 个矢量区域 | `test-evidence/after/tex-insert.png` 和 `test-evidence/after/tex-mixed.png` |
| 进入第一个行内公式，再移出 | 8 → 7 → 8，仅该公式展开为源码 | `test-evidence/after/tex-formula.png` 和 `test-evidence/after/tex-restored.png` |
| 左右分屏，关闭和开启自动换行 | 两个窗口各 8 个区域 | `test-evidence/after/tex-split.png` 和 `test-evidence/after/tex-wrapped.png` |
| Markdown 光标从空行移到混排行正文 | 5 个区域不变。退出编辑器后预览清空。两份样例源码均逐字节未变 | `test-evidence/gui.txt` |

运行 `node apps/lumen-rune/typeset-smoke.mjs <运行目录> <新测试目录> --editor-only` 复测 GUI。alpha.9 的对照截图来自原包，本次未重跑旧版。计数用于确认哪些区域受影响，不代表帧率或耗时。公式展开后宽度不同仍会触发正常换行。未测试实际论文、Lcode 对话及其他系统。

Rust 1.99.1 离线 release 测试共通过 129 项，执行命令与下文 alpha.9 相同。Neovim 的 7 组测试通过，包括 `:LumenProse` 切换、反向滚动、源码保护和清理。新增的引用标记测试最初发现首次移动光标会重建其他引用。在首帧记录窗口宽度后，连续 6 次复测通过。日志见 `test-evidence/tests.txt`。用 measure-latex.mjs 复核了 50 个公式正例和 8 个反例，见 `test-evidence/latex.json`。

长文档检查使用内置 Neovim 的无界面模式、实际预览进程和 2,402 行的 long.md。共识别 1,200 处公式和 240 个图片引用。往返跳转后在第 3、1803、2393、703、3 行开头的各组核对两处行内公式、一处独立公式及一张图片的预览消息。全篇未出现整段排版对象，原文不变。脚本与记录见 `test-evidence/long-test.lua` 和 `test-evidence/long-check.txt`。此项不测 GPU 绘制时间。

---

以下是历史验证记录，测试与证据路径均对应各自版本的运行包。

# 历史记录 · Lumen Rune 0.1.0-alpha.9 · LaTeX 排版验证

2026-12-23 在 Windows x64、RTX 5060 Ti、wgpu DX12 和内置 Neovim 上验证。基线为 alpha.8（d757bd6）。本次使用按问题截图构造的独立样例，未读取或修改论文。解压后在 Lumen 中运行 `nvim test-evidence/after/fixture.tex`，按 `gg0` 查看开头，按 `3G0i` 查看原始引用，再按 `Esc`、`0` 回到排版。

## 实测结果

| 场景 | 观察结果 | 随包证据 |
|---|---|---|
| alpha.8，普通模式 | 7 个矢量区域。行首光标、引用、缩进和标题会导致整行使用源码字体 | `test-evidence/before/latex.png` |
| alpha.9，同一文件 | 12 个矢量区域。正文与行内公式统一排版，标题单独加粗，光标显示在左边距 | `test-evidence/after/latex.png` |
| 光标进入第三行的插入模式，再回到普通模式行首 | 12 → 11 → 12，仅当前段落切换至源码 | `test-evidence/after/tex-insert.png`、`tex-restored.png` |
| 左右分屏 | 关闭和开启自动换行都显示 24 个区域，两个窗口各 12 个 | `test-evidence/after/tex-split.png`、`tex-wrapped.png` |
| 编辑器退出 | 预览清理通过，Markdown 和 TeX 样例内容逐字节未变 | `test-evidence/after/returned.txt`、`test-evidence/gui.txt` |

计数包含段落、标题、公式及表格，按区域统计。截图对比使用相同的 fixture.tex 和 fixture.aux。上述编号来自示例的同名 .aux 文件。若编号缺失、复杂或位于另一个主文件中，仅显示引用键。交叉引用不会触发编译。行内精确定位、选区和输入仍需显示真实源码列。超出预览限制或含不支持命令的内容可能回到源码。

## 复测范围

- 在仓库根目录使用 Rust 1.99.1 运行 `cargo test --release --offline --locked --manifest-path apps/lumen-rune/Cargo.toml -- --include-ignored` 和 `cargo test --release --offline --locked --lib -p lumen-media -p lumen-core -- --include-ignored`。共通过 129 项。
- 使用本版 Neovim 运行 7 组脚本，覆盖 TeX 解析和原文、预览进程、插件加载、滚动、布局、行高和定位。见 `test-evidence/tests.txt`。单独运行 measure-latex.mjs，50 个公式正例返回矢量结果，8 个反例均被拒绝。详见 `test-evidence/latex.json`。
- 使用 `node apps/lumen-rune/typeset-smoke.mjs <解压目录> <新的测试输出目录> --editor-only` 运行图形测试。首轮发现窄分屏中源代码行末不可见导致段落丢失，另有一次 Markdown 截图早于预览就绪。修复定位并增加等待条件后通过。旧版对照在完成编辑器截图后因本地回环连接被拒（EACCES）停在 Lcode 启动阶段。本版只验证了编辑器，未复测 Lcode 对话、其他操作系统或实际论文工程。

---

# 历史记录 · Lumen Rune 0.1.0-alpha.8 · Windows 实测

2026-12-21，Windows x64，NVIDIA GeForce RTX 5060 Ti，wgpu DX12，Rust 1.99.1，Typst 0.14.2。对照版本为 Rune alpha.7（13958e46），各自使用对应的宿主、Neovim 集成和排版程序。下文路径相对于解压目录，测试脚本在源码的 `apps/lumen-rune` 下。运行包对应的提交和文件哈希在 manifest.json。

**结论**　中文首批排版明显加快，长时间处理不同公式的辅助进程占用下降。快速往返测试中的最长停顿缩短，但持续滚入新内容仍有少数慢帧。按键到屏幕的完整延迟、其他电脑和生产论文未经本组实验验证。

## Typst 排版和内存

`measure-typeset.mjs` 在两种字体场景中各交替启动六对新进程。每批包含行内分式、编号积分、含公式的表格和标题。计时从进程创建后的首条请求到排版程序发布文件并返回结果，包含排版、序列化和文件写入，不含打开编辑器及 GPU 绘制。下表为中位数，每个版本每种字体有 6 个首批样本，另有 144 批更改内容和 144 批重复内容。

| 每批耗时（毫秒） | alpha.7 | alpha.8 |
|---|---:|---:|
| 默认 Microsoft YaHei UI，中文标题和表格，首批 | 116.584 | 38.488 |
| 同上，更改内容 | 5.950 | 3.696 |
| 同上，重复内容 | 3.217 | 2.556 |
| 英文，未指定字体，首批 | 30.550 | 17.801 |
| 英文，更改内容 | 5.883 | 4.060 |
| 英文，重复内容 | 3.213 | 2.713 |

中文首批减少约 67%，英文减少约 42%。中文首批矢量输出均为 21,731 字节。英文用内置字体后字形轮廓有所变化，输出由 21,642 变为 23,991 字节。原始记录见 `test-evidence/typesetting-cjk.json` 和 `typesetting.json`。

`measure-residency.ps1` 在每版一个独立的排版进程中连续输入 75 批、每批 16 个不同的带编号积分，在完成每批后读取 Windows PrivateMemorySize64。新版复用 Typst 定义、字体及标准库，定期清理早期布局缓存。

| 累计不同公式数 | alpha.7 私有内存（MiB） | alpha.8 私有内存（MiB） |
|---:|---:|---:|
| 16 | 73.3 | 5.6 |
| 400 | 128.8 | 12.2 |
| 800 | 183.0 | 12.3 |
| 1,200 | 239.3 | 12.5 |

末次采样下降约 95%。这组数据只覆盖公式辅助进程，不能推算应用总内存、峰值或显存。见 `test-evidence/residency-alpha7.json` 和 `residency-alpha8.json`。

## 实际 Neovim 长文档滚动

在两个版本的 Windows 窗口分别运行内置 Neovim。测试文档 `test-evidence/long/long.md` 有 2,402 行、240 组内容、1,200 处公式和 240 处图片引用。公式有重复，图片复用 24 张 720 × 216 PNG。18 轮均使用相同文件和图片。可输入 `nvim test-evidence/long/long.md`，再按 `1803Gzt` 检查远处的行内分式、积分及图表。

每种场景每版各三轮，每轮新启动窗口，按脚本发送 36 次预滚、288 次连续滚动和最后的下滚、上滚各 24 次。每版均收到 3,348 次滚轮输入。往返组每 24 次反向。间隔是目标值。旧版数据在调优期间采集，最终版单独复测，运行顺序未严格交替。

观察 Neovim 在 WinScrolled 事件中改变的标记颜色，测量连续滚动期间窗口画面可见更新的间隔。P95 和 P99 分别取三轮各自百分位的中位数，最长取三轮最大值，超过 25 毫秒的间隔按三轮合计。该指标受屏幕采样和事件合并影响，不能换算为 GPU 帧率或单次滚轮延迟。

| 场景，旧版 → 新版 | P95 毫秒 | P99 毫秒 | 最长毫秒 | 超过 25 毫秒次数 |
|---|---:|---:|---:|---:|
| 5 毫秒，持续向下 | 16.73 → 16.19 | 28.66 → 32.66 | 56.41 → 39.87 | 6 → 8 |
| 5 毫秒，快速往返 | 11.29 → 11.44 | 16.76 → 16.62 | 29.41 → 22.94 | 1 → 0 |
| 10 毫秒，往返 | 15.70 → 12.51 | 17.05 → 17.67 | 445.32 → 22.48 | 2 → 0 |

- 10 毫秒组的旧版最长值来自一次异常停顿，样本有限。5 毫秒组包含反向动作的可见更新间隔中位数从 5.88 增至 10.62 毫秒，10 毫秒组为 11.17 → 11.14 毫秒。快速反向的典型响应和持续向下的尾部耗时仍需改善。
- 从 Neovim 启动到首次发出图文混排结果，9 轮中位数估计为 535–536 → 523–524 毫秒，最慢一轮约 1.01 → 1.83 秒。包含编辑器和插件启动，存在明显波动。远跳到第 1,803 行后首次观察到图文混排的中位数为 57.11 → 59.01 毫秒，最慢为 119.72 → 64.61 毫秒。
- 各轮远跳均测到 12 个矢量区域和 2 张图片，未记录预览错误，退出后无存活的测试辅助进程。快速经过的新内容可能短暂保留源码，停滚后按当前视口补齐。记录和每组首轮截图见 `test-evidence/scroll`。line、burst、normal 对应上表三行，7 和 8f 对应两个版本。用 `summarize-flow.mjs` 汇总各轮 rich.json 和 startup.log。

## LaTeX 与界面回归

- `measure-latex.mjs` 的 50 个选定正例中，能生成有效矢量结果的数量从 32 增至 50。两个版本都拒绝了 8 个无效样例。检查了文件标记、尺寸、基线与非空路径等，未逐条比对 TeX 字形。样例和结果在 `test-evidence/latex-alpha7.json` 与 `latex-alpha8.json`。
- 新增或改善了狄拉克记号、迹、绝对值、范数、算子、箭头和多行公式等组合。`\slashed` 采用斜线近似，双线体和多行对齐与特定宏包可能不同。单公式仍限 4,096 字节，支持一个顶层编号。
- 实际运行 `typeset-smoke.mjs`，Neovim Markdown 检出 6 个矢量区域，TeX 的编号公式及表格等共 5 个区域，Lcode 回复 3 个矢量区域。检查了缩放、移入源码、菜单和退出清理。Lcode 使用本机回环服务的固定回复，未调用在线模型。见 `test-evidence/after` 的样例、布局记录和截图。
- Rust 四组共 129 项及 7 组 Neovim 脚本通过，见 `test-evidence/tests.txt`。最终包目录执行一轮 `benchmark.ps1`，覆盖分屏、三浮窗、工作区退出、Kitty/SIXEL、缩放、设置、布局恢复及中文输入回调。中文输入验证限于回调和提交，不含实体输入法候选选择。见 `test-evidence/smoke-ok.txt`、`ime-result.json` 和对应截图。
- 开发中一次 Rust 构建因 E0282 中止，补全类型后构建通过。两次图形测试在截图阶段停住，测试脚本改为保持独立探测窗口可绘制后复测通过。早期把图片和公式一起限速的版本持续向下 P95 为 28.27 毫秒，最终版拆分了图片复用和新公式排版。以上中间版本未进入对比表。
