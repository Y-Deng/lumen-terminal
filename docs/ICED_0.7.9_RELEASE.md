# Lumen Iced 0.7.9 Windows 验证记录

日期：2026-11-01。分支 `windows-0.7.9`，基线为 `iced-v0.7.8` /
`b2717312a0a0694cf48ed3e21f3dec5c8ea2464b`。本次针对截图中的短下标公式脱离正文及重复公式联动退让。
只编辑程序、测试和文档，没有读取或修改用户论文原文件。

## 原因和修复

- 真实助手返回 `D_g` 的像素尺寸为 30×29，基线 18.44099998474121。
  原来固定逻辑基线计算出两行，即使其实际显示高度只有 19.3333 像素。
  在换行段落中，多出的预留行无法插入软换行之间，于是出现 `[math]` 和段落下方的图片。
- 保持 `2/3` 像素比例和原字号。对于图像本身能完整放入 20 像素行高的公式，
  Neovim 只做不超过 3 个逻辑像素的基线调整，并把调整量交给 Iced。
  `D_g` 实测上移 2.039333343505859 像素，恢复一行，图片宽度不变，无字形裁剪。
- 同一份栅格仍可复用，但各次出现使用独立位置标识。一个副本因换行需要独立预览行时，
  不再把其他原本安全的副本一起移到段落下面。位置池有界，复用后的标识进入布局签名。
- 协议验证限制基线调整在 ±3 像素以内；旧帧未提供该字段时保持零调整。

## 实际验证

以下路径相对于仓库根目录。

- `../../work/iced079-metrics/measurement-regression.json`：使用真实助手指标对比
  `iced-v0.7.8` 与本次代码，旧版 2 行、新版 1 行、均为 3 列、字号比例相同。
- `../../work/iced079-rc4/result.json`：真实 ConPTY/Neovim、内部事件和 Iced/wgpu 截图验收，
  **126 项通过，failure=null，退出码 0**。
- 同目录 `reflow-normal.json`、`reflow-zen.json`、`reflow-split.json` 各 **6 项通过**：
  源码展开/收起、重复操作、短下标、侧栏开关、重复高公式独立退让，原文不变。
  普通/分屏使用真实 Neovim 侧分屏；禅模式使用不夺焦点的侧边浮窗，避免 `:vnew` 本身退出禅模式。
- 三张 `69-compact-subscripts-*.png` 已逐一查看：`D_L`、两个 `D_g` 位于正文行，
  普通/禅模式/双分屏下不再出现这些短下标的 `[math]` 占位或脱落图片。
- `verification.json`、`verification.log`：**93 个 Rust 测试通过**、Clippy `-D warnings`、
  全套 Lua、隔离 LazyVim、PDF 外部更新、图片/动画、位置/弹窗和退出清理检查通过。
  默认忽略的真实 Shell 退出测试另行执行通过；本次未重跑独立 OpenCode TUI 测试，`opencodeTui=false`。
- Lua 密集公式测试增加 3×256 次重复公式布局，位置池回收后标识仍不重复，像素仅复用一份。
- `package-equivalence.json`：正式目录与图形验收 RC4 的 **8,581 个打包文件逐一一致**。
  `verify.mjs` 使用正式运行目录再次执行；图形验收不是换了二进制后沿用旧结果。

正式 EXE SHA-256：`91d054de57e006f77213dd6e4d5fb1e7f876148c2a905b67e30b68cbd2d44e52`。
native 源码指纹（排除 target，不是整个 Git 提交哈希）：
`a52620b545eef0b642051515cc8f77ff5bc026d2e11cfa61d5bd8caeac1a36a6`。

## 未通过的候选和诊断

- `../../work/iced079-rc1/result.json`、`iced079-rc2/result.json`：30 项后测试断言失败。
  RC2 记录的公式坐标前后完全一致；变化的是标签栏 Nerd Font 图标。
  测试误把所有补充私用区字符当成公式，已改为只识别实际公式 extmark 的字符。
- `../../work/iced079-rc3/result.json`：普通模式通过，禅模式测试失败。
  测试中的 `:vnew` 把浮窗转为普通窗口，主动退出 Zen，不能要求窗口坐标仍与 Zen 相同。
  已修正测试操作；没有把该失败伪称为产品定位修复。
- 辅助 `../../work/iced079-metrics/ui.lua` 的 embedded UI 探针发生 RPC 通道关闭，没有产生有效验收；
  正式证据来自真实 ConPTY/Iced 验收，不使用该探针的结果。
- 版本号批量替换曾误改 Cargo.lock 内三个依赖版本，离线构建拒绝解析；已恢复，
  最终锁文件只修改 `lumen-iced` 自身版本，无依赖升级。

候选目录及失败报告保留。正式包不使用失败候选的二进制。

## 边界和产物

- 确实高于一行的公式，在软换行正文中没有安全预留空间时，仍会使用独立预览行。
  本次没有实现 Neovim 软换行之间的任意高度排版，也不声称所有可能的错位都已消除。
- 没有使用用户完整论文复现；使用同类公式和可重复的 scratch fixture。
  没有人工 OS 键鼠/IME、多机、Linux 或 macOS 验收。
- 正式目录：`../Lumen-Iced-0.7.9-windows-x64/`，运行 `Lumen-Iced.exe`。
  ZIP 与 `.sha256` 在同级；需完整解压运行。
- 压缩包逐文件核验：`../../work/iced079-rc4/archive-verification.json`。
  seal 和核验均退出码 0：8,670 个文件通过哈希核对，加 manifest 共 8,671 个条目。
  ZIP SHA-256：`62084f3e4148403842a3fc2a79d4a39e239869b1308037f2fe15ff9040c77bc8`。
- 旧 0.7.8 目录和 ZIP 保留。本次重新核验旧 ZIP SHA-256 仍为
  `2be87848051d6cd9ce0886d42853c6314d37c8109506d9efeddc797a870c3276`。
- 本次未移动 `main`、旧标签或 Linux/Tauri 分支；没有推送 GitHub 或上传 Release 资产。

## 已执行的关键命令

```powershell
cargo build --release --locked --offline --manifest-path native/Cargo.toml -j 4
node native/scripts/package.mjs ../Lumen-0.10.0-windows-x64 ../Lumen-Iced-0.7.9-rc4-windows-x64
node native/scripts/smoke.mjs ../Lumen-Iced-0.7.9-rc4-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.7.9-rc4-windows-x64 ../../work/iced079-rc4
node native/scripts/package.mjs ../Lumen-0.10.0-windows-x64 ../Lumen-Iced-0.7.9-windows-x64
node native/scripts/verify.mjs ../Lumen-Iced-0.7.9-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.7.9-windows-x64 ../../work/iced079-rc4
node native/scripts/seal.mjs ../Lumen-Iced-0.7.9-windows-x64 ../../work/iced079-rc4
& ../../work/iced077-archive-check.ps1 -Archive ../Lumen-Iced-0.7.9-windows-x64.zip -Report ../../work/iced079-rc4/archive-verification.json
```

上述最终构建、两次打包、RC4 smoke、正式目录 verify 均退出码 0。
打包和验收目录必须是新目录，不能覆盖旧产物重跑。
本地源码/运行包备份入口为 `node scripts/backup-native.mjs iced-v0.7.9`；
生成的 `backup.json` 记录精确提交与四个备份文件哈希，备份核验结果另存于验收目录。
