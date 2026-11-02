# Lumen Iced 0.8.0 Windows — 行内公式行高

日期：2026-11-02。开发分支 `windows-inline-lineheight`，基线提交
`59b5e4c51b844df959a3d432adc2fba425a4f6cc`（Windows Iced 0.7.9）。
本次只修改程序、测试和文档；未读取或修改用户论文文件。

## 行为与实现

- 删除高公式/软换行公式退让到段落下方、原位置变成 `[math]` 的路径。
  行内公式保持在前后正文之间，宽度不足时作为完整公式换到下一显示行。
- Neovim 为含公式的显示行预留上下空间。缓冲区首尾用虚拟行，软换行之间用
  窗口局部的行内虚拟留白；正文、光标和鼠标仍使用 Neovim 自己的网格。
  同一文件的不同窗口分别计算换行位置，不向源文件添加空格、换行或公式副本。
- 根据同一显示行中公式的最大上伸/下伸预留空间。维持 `2/3` 栅格比例和统一字号，
  紧凑公式原有的最多 3px 基线微调不变。增加行高不会放大公式。
- 缓存相关文本、公式指标、窗口宽度、换行设置及 extmark 坐标。
  进入/离开公式、窗口变化或标记被缓冲区替换移动时重算；菜单更新不重建留白。
  这不是重新渲染整个文件的所有公式图片。
- `lineheight.lua` 集中处理窗口局部排版。移出窗口、关闭预览时清理对应留白。
  使用打包 Neovim 的 `nvim__ns_set` 窗口范围 API；升级 Neovim 时需重跑真实 TUI 回归。

## 验证记录

以下路径相对于仓库根目录。

- `../../work/iced080-rc4/result.json`：**129 项真实 ConPTY/内部应用事件/wgpu
  图形验收通过**，`failure=null`，进程退出码 0。
- 同目录 `lineheight-normal.json`、`lineheight-zen.json`、`lineheight-split.json`：
  各 **8 项通过**。检查实际组合屏幕中每个公式的完整连续占位、上下预留行、
  非公式正文不进入留白，以及展开/收起、同内容替换、wrap 切换和滚动返回。
  新 GUI 检查还验证普通/禅模式的五张图片及分屏的十个完整原生绘制位置，字号不变。
- 三张 `67-lineheight-*.png` 已逐一查看：公式留在前后正文中；分式分母、积分上下限
  有足够空间，不再在段落尾出现 `[math]` 替代预览。
- `package-equivalence.json`：正式目录与 RC4 的 **8,582 个打包文件逐一核对一致**。
  正式 EXE SHA-256：`8b8c4426c9ef6edc78cd740b1253f117ece2f524c65f3696c35a5d5e9e29007b`。
  native 源码指纹：`73b69541fef0e2c9454281fadadf21ef5600a8e8e6344b2510bc54f14e006a40`。
- `verification.json` 与 `verification.log`：正式运行目录上 **93 个 Rust 测试通过**，
  Clippy `-D warnings`、Lua 全套、隔离 LazyVim、真实 ConPTY 退出延迟均通过。
  PDF 更新/翻页/Space leader、图片/动画、公式密度/大小、弹窗/which-key、窗口切换和退出清理
  的既有回归也通过。本次没有重跑独立 OpenCode TUI 测试，`opencodeTui=false`。

- `../../work/lineheight-prototypes/integration4/report.json`：原生 ConPTY、裸 Neovim，
  7 项通过；完整行内公式、字符换行、showbreak、进入/离开源码、同内容替换和 wrap 恢复。
- `../../work/lineheight-prototypes/zen1/report.json` 与 `lazy-split1/report.json`：
  真实隔离 LazyVim，各 8 项通过，增加滚动返回；分屏宽度为 43/56 列。
  这些是定向网格测试，不替代 Iced/wgpu 图形验收。
- `../../work/lineheight-prototypes/wide-split2/report.json`：110/48 列真实 LazyVim
  分屏的 8 项定向测试通过，覆盖中文宽字符恰在软换行边缘的补偿。

## 未通过的候选与修正

- `../../work/lineheight-prototypes/integration1/screen.txt`：原先按最后一行的已用宽度
  计算留白，导致带缩进的中文行在新增空白末尾漏入一个 `w`。修正为完整可用宽度减去续行缩进；
  测试增加对整个扩展行的正文碰撞检查，不只检查公式覆盖的列。
- `integration3/report.json`：公式恰在换行边界时，留白 extmark 排在公式后面。
  调整虚拟文本优先级，使同字节位置的留白先于公式；`integration4` 通过。
- `../../work/iced080-rc1/result.json` 和 `iced080-rc2/result.json`：各 43 项后，
  新增禅模式断言报 `code=9474`。RC1 测试没有区分窗口遮挡；RC2 的终端文本进一步确认
  该字符为 LazyVim 的缩进引导线 `│`。测试现在仅检查各窗口可见区域，并允许缩进区的引导线。
  原文字符进入扩展留白仍会失败；没有放宽公式必须连续且完整显示的检查。
- `../../work/iced080-rc3/result.json`：44 项后，宽窄分屏的字符换行测试在留白末尾发现 `>`。
  `wide-split1` 跟踪到中文双宽字符跨行时前一行有一个不可用单元格；插入单宽留白占用了它，
  必须补偿这个差额。另改为从公式末端计算实际起点，包含自动缩进，防止重复累计换行前缀。
  修复后 `wide-split2` 通过，测试没有放宽对右边缘 `>` 的断言。
  `wide-split1` 辅助日志曾截断一个 UTF-8 字符，Rust JSON 读取因此失败；只用其有效数值跟踪定位，
  不将它作为通过结果。
- 构建准备中系统 `python.exe` 别名无法启动，随后改用已安装 Node 完成文本修改。
  被主动停止的 0.7.9 中间构建不作为本版验证。
- 最后的 `git diff --cached --check` 退出 1：新增 `nvim_lineheight_ui.lua` 末尾有一个
  额外空行，属于测试 fixture 的风格告警；本次保留已验收/封装的文件字节。
  Git 按仓库规则将该文件的 CRLF 规范化为 LF，因此原始 native 工作目录指纹不等同于
  Git 归档字节指纹；代码内容恢复使用 Git 树校验。Rust、Clippy、Lua 和图形验收结果不受影响。

## 范围和边界

- 行高按终端网格行预留（当前基础行高 20 个逻辑像素），不是任意像素的可变高度终端网格。
- 超出窗口宽度或 40 行预览上限的公式保留源码并显示诊断，不使用脱离正文的替代预览。
- 测试使用受控 scratch 文本，不覆盖所有用户文件、插件配置或论文环境。
  未完成 OS 键鼠/IME、多机、Linux/macOS 验收；本次不提高 Kitty/SIXEL 全兼容声明。
- 0.7.9 ZIP 和 EXE 已重新计算哈希，分别仍为
  `62084f3e4148403842a3fc2a79d4a39e239869b1308037f2fe15ff9040c77bc8` 与
  `91d054de57e006f77213dd6e4d5fb1e7f876148c2a905b67e30b68cbd2d44e52`。
  原 `main`、`windows-0.7.9` 和旧标签未移动。

## 复现入口

```powershell
cargo build --release --locked --offline --manifest-path native/Cargo.toml -j 4
node native/scripts/package.mjs ../Lumen-0.10.0-windows-x64 ../../work/NEW-runtime
node native/scripts/smoke.mjs ../../work/NEW-runtime/Lumen-Iced.exe ../../work/NEW-runtime ../../work/NEW-evidence
node native/scripts/verify.mjs ../../work/NEW-runtime/Lumen-Iced.exe ../../work/NEW-runtime ../../work/NEW-evidence
```

候选和证据目录必须使用新名称。`smoke` 是内部应用事件、真实 PTY 与 wgpu 截图，
不是操作系统键盘/IME 自动化。

## 发行产物

- 程序：`../Lumen-Iced-0.8.0-windows-x64/Lumen-Iced.exe`。
- 完整 ZIP：`../Lumen-Iced-0.8.0-windows-x64.zip`，需完整解压，不要只复制 EXE。
- ZIP SHA-256：`7d34ee6af592aac53890d39a0f2c2970da8b1c9fa9d8f9b76c227b261a1a51eb`。
- 包含 8,677 个带哈希文件（包括正式测试证据及截图）；`manifest.json` 为目录索引。
- `../../work/iced080-rc4/archive-verification.json`：ZIP 哈希及全部 8,677 个内容文件
  校验通过。Windows 压缩工具使用反斜杠成员名；首次核验的正斜杠直接查找未命中，
  规范化路径分隔符后逐项读取实际内容验证，无缺失或重复成员。
- 源码保存在独立分支 `windows-inline-lineheight`，本次没有推送 GitHub、移动 `main`
  或覆盖已有标签/安装目录。Linux 分支仍未完成验证。
