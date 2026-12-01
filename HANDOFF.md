# HANDOFF — 在另一台 Mac 继续 Lumen 开发

2026-12-01，Asia/Shanghai。私有仓库 https://github.com/Y-Deng/lumen-terminal，最新入口 feature/macos-dev，固定起点标签 macos-dev-base-2026-12-01；源码基于 Windows dev.15，不是可交付的 Mac 版本。上传/备份核验见 EVIDENCE M 系列。

## 从新机器开始

```sh
git clone --branch feature/macos-dev git@github.com:Y-Deng/lumen-terminal.git
cd lumen-terminal
git status --short
git log -3 --oneline
git switch -c feature/macos-runtime
```

没有配置 GitHub SSH 时可使用 HTTPS 地址和本机凭据管理器，不要把 Token 写进 URL/聊天。这里显式指定分支：main 尚未合入最近的 Windows 迭代。

安装 Xcode Command Line Tools、Rust/rustup、Node 22+。使用仓库锁定的 Rust 1.91.1，记录 sw_vers、uname -m、rustc -Vv 和 node --version，再按 [macOS 入口](platforms/macos/README.md) 执行检查/构建。不要照抄 Windows 的离线/TEMP/CARGO_TARGET_DIR 设置。

## 下一步优先顺序

1. 在实际 Mac 重跑当前工作区 check/test/Clippy，保存日志；先修目标平台编译问题。
2. 组装与 arm64/x86_64 匹配的开发运行时，验证 Shell、分屏、浮窗和退出；当前底层会检查内置 nvim/yazi 启动器，只有 GUI 二进制不足以完整启动。
3. 接入 Neovim/Yazi 原生文件和 Lua 动态扩展，验证公式、图片、缩放/折行/滚动及清理；接入 Lcode 时使用固定上游和共享配置，不改系统 OpenCode。
4. 实现 macOS PDF 与后台子进程清理，再完善 .app、签名公证和真实输入验收。
5. 架构审查的输入路由、启动层、媒体服务、适配器状态/契约、验收清单拆分仍未实施。可独立小步开展，不与整个平台移植混成一次大改。

## 实现所有权与遗留限制

五个 Cargo 包共用一个 Cargo.lock。界面在 apps/lumen-desktop；VT、Kitty/SIXEL、锚点/布局在 lumen-core；媒体/公式在 lumen-media；OS 能力在 lumen-platform/src/macos 与 unix；轻量契约在 lumen-protocol。Lua/TypeScript 集成继续共享，不复制 Windows 核心。

Neovim 负责源码展开、extmarks 和行高；终端负责锚点定位和绘制。Lcode 保留上游 TUI，正文用原生字符、公式用测量后的图片；并非独立聊天客户端。保留 Kitty/SIXEL 不同清理语义和旧协议兼容。

历史 Windows 验证见 EVIDENCE K1–K5。本次没有 Mac 主机执行结果。开发运行时下载/组装尚未有一键 Mac 脚本；Lcode 干净依赖安装及 macOS 上游编译也未验收。原 Windows 工作目录、依赖缓存、运行包和截图不在 GitHub 源码中。

## 下一位 Agent 可直接使用的启动提示词

> 在当前克隆的 Y-Deng/lumen-terminal 仓库开发 macOS 版本。先读 TASK.md、STATUS.md、EVIDENCE.md、HANDOFF.md、platforms/macos/README.md 和 docs/ARCHITECTURE.md，检查 git status、分支与提交。最新交接基于 feature/macos-dev / macos-dev-base-2026-12-01，功能代码为 Windows 0.9.0-dev.15；不要从较旧 main 开始，不把 Windows 或旧 CI 结果称为当前 Mac 验证。创建/复用 feature/macos-* 分支，不覆盖发行标签和旧运行物。
>
> 先确认 Mac 架构、Xcode 命令行工具、Rust 1.91.1、Node 22+，实际执行锁文件约束下的检查、测试和构建，记录退出码。Rust 编译与完整 GUI 启动分别验收。只能使用目标系统/架构的 Neovim、Yazi、Lua 扩展和 OpenCode 二进制；Mac 运行时组装、PDF 后端及稳健子进程清理仍待实现。不要改用户系统 Neovim/OpenCode 配置、凭据或已有服务，用隔离状态测试。
>
> 保留 Iced 和同一套核心，macOS 差异落在 lumen-platform/src/macos 和 platforms/macos，POSIX 通用代码放 unix。先达到基础终端和分屏/浮窗可用，再验证 Neovim 公式/图片和 Lcode 同位置富媒体；补全 PDF、Retina/Metal、中文 IME、剪贴板、快捷键、滚动/退出清理，最后打包。上一轮解耦仅为建议；若实施，单独提交并保持协议兼容。
>
> 持续更新四份文档，明确实现、通过、失败、阻塞和未验证。以真实失败重现和运行结果支持结论；不把构建成功当作桌面功能通过。未经新要求不发布稳定版、不移动 Windows 0.8.1/dev.15 标签，不上传运行包或个人秘密。
