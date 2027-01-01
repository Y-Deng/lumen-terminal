# Lumen Rune 架构与迁移

**设计目标**　终端和 Neovim 即可完成编辑与本地预览。工具由显式命令、用户设置或快捷键启动，占用各自的进程、终端会话与资源。一个新工具只需要一份插件包，核心无需引入该工具的库。

## 从 alpha.16 到 alpha.17

基线为 Git 提交 3b57f72。下图的箭头表示运行时调用和数据流。

~~~mermaid
flowchart LR
  R[Rune] --> P[PTY / ConPTY]
  P --> S[Shell]
  S --> Y[bin/yazi → 根目录工具]
  S --> L[bin/lcode → 根目录定制 TUI]
  S --> E[可选 Neovim + LazyVim]
  E <-->|专用文件桥| L
  P --> G[终端网格 / Kitty / SIXEL]
  G --> R
  R -->|绘制时读文件并解码| T[回复矢量文件]
  I[安装清单] --> Y & L & E
~~~

~~~mermaid
flowchart LR
  U[Rune 输入 / 工作区] --> P[PTY 与进程组]
  P --> S[Shell]
  S --> E[内置 Neovim + LazyVim]
  U -->|设置或命中快捷键| H
  S -->|lumen plugin / 别名| H[宿主库和独立启动进程]
  H --> M[注册表 / 清单 / 版本锁]
  H --> Y[Yazi 包]
  H --> L[Lcode 包]
  H --> A[本地插件 / SDK]
  A <-->|授权请求与事件| E
  L <-->|兼容草稿与跳转| E
  E & A & L & Y -->|终端输出与窗格票据| G[VT 网格 / 富媒体]
  G --> R[Rune 场景与 GPU]
  V[Typst / 图像 / PDF] --> G
  T[回复文件] --> W[按需异步读取与解码]
  W --> R
~~~

## alpha.20 的实际依赖边界

**GUI 数据包**仅声明界面。插件宿主验证结构、容量、动作和权限，使用当前窗格的临时目录传递内容。终端协议验证会话和固定格式的随机标识，不允许从控制序列选择路径。Rune 在后台读取和解码图片，控件状态绑定到窗格。结束时关闭面板、退出备用屏幕并释放运行锁。开发工具使用与发行版同一份检查器。

**可信进程插件**可以通过同一接口提交 GUI 视图。宿主按插件 ID 持久保存被撤销的接口权限，在获得实例租约后只签发剩余能力。进程本身仍有当前系统用户权限。受限模式 LUMEN_GUI_ONLY=1 禁止进程插件启动。该模式不改变普通终端的操作权限。

箭头代表 Cargo 直接依赖。虚线表示仅在独立媒体命令行入口启用的依赖。Rune 构建关闭 lumen-tools 的默认 feature。运行 `node tools/check-architecture.mjs --rune` 可核对依赖图、版本、应用专用路径与前端隔离。

~~~mermaid
flowchart TD
  Rune --> Core[lumen-core] & Media[lumen-media] & Platform[lumen-platform] & Host[lumen-plugin-host] & Tools[lumen-tools]
  Core --> Media & Wire[lumen-protocol]
  Media --> Platform & Wire
  Platform --> Wire
  Host --> Platform & Wire
  Tools --> Host
  Tools -. media-cli .-> Media
  Adapters[lumen-launchers] --> Platform & Wire
~~~

- [平台库](crates/lumen-platform/src/) 管理 PTY、进程、字体与系统接口。只接收 Shell 或明确的可执行文件、参数、环境变量。平台库、媒体库、终端核心均不依赖插件宿主。旧用户状态目录沿用原名称，升级无需迁移。
- [插件宿主](crates/lumen-plugin-host/src/) 负责清单、依赖冲突、注册表、安装事务、运行锁、进程授权、退出记录、编辑器返回回执和 Windows 目录通知。无常驻插件服务。传入 `Policy::empty(version)` 可以只接受显式安装的本地包。插件进程与用户拥有相同的系统权限。
- [发行装配](apps/lumen-tools/) 读取 [发行清单](extensions/distribution.json)，对目标平台获准自动注册的清单生成 ID 与 SHA-256 配对，并提供保留命令与别名规则。新插件经用户确认安装到独立可写目录，运行、更新、回退和移除都不改安装树。改变下一版默认预装名单仍需重新构建发行策略。不可用扫描任意扩展目录代替审批。
- [应用适配器](integrations/launchers/Cargo.toml) 单独构建。编辑器启动器位于 integrations/launchers，文件管理器和对话客户端启动器随各扩展维护。GUI 不链接这些适配器。平台安装脚本选择要装配的资源和命令名，随包 PowerShell 入口负责加载已知的 Shell 集成。
- [协议](crates/lumen-protocol/src/) 处理显示帧类型及旧版标识，通用终端身份为 `Lumen`。新编辑器端点使用 `editor.json`，新选区接收端使用 `draft.json`，返回使用 `return.json`。内置编辑器同时发布旧描述符并共享同一个收件箱。旧接收端走原回执，宿主只向其中一个端点发布。客户端保留滚动锚点和未提交草稿。旧版协议兼容分支与测试夹具仍保留。应用专有展示与上游补丁不属于公共 API。
- [验收脚本](platforms/windows/test-plugins.ps1) 在创建样例入口前锁定安装目录中的主程序、bin 与 sdk 文件哈希。安装、更新、失败更新、回退、移除后逐轮比较文件集合及每个摘要。核心安装加 `-CoreOnly`，完整安装同时检验随包组件别名。脚本不执行 Cargo。两个安装各自使用新的 Results 目录。
- [终端内核](crates/lumen-core/src/) 保持终端网格、图片协议、动画、预览锚点、布局和选择逻辑。插件包、依赖图、LazyVim 和 OpenCode 配置都留在外部。核心仍通过媒体库间接使用平台库，媒体库仍负责打开和解码本地内容。
- [GUI](apps/lumen-rune/src/extensions.rs) 只持有设置页快照和快捷键索引。Windows 后台等待注册表文件名变化，Unix 在启动、聚焦或刷新设置后更新。未匹配的按键立即交给 PTY。设置操作一次一个，在后台执行，启动进程再检查有效命令和租约。窗格通过已有 Session 和 Workspace 创建。保存布局只保存几何与选中状态，恢复时不执行插件或重放输入。
- [编辑器](integrations/nvim/editor.lua) 统一工程匹配、选区、位置和编辑器收件箱，[Lcode 命令](integrations/nvim/lcode.lua) 保留既有用户入口。[插件 API](integrations/nvim/plugin_api.lua) 检查会话权限。普通文本不进入新的排版路径。OpenCode 的上游 TUI 源码补丁、草稿格式和定位回执仍是专用适配。替换 AI 客户端时可复用编辑器桥和显示协议，要完全复刻其页面、原位回复和返回位置仍需在客户端实现锚点与草稿逻辑。
- [安装器](platforms/windows/) 将 Neovim 固定为核心。可选包在 extensions 下，通用启动器仍占用几个命令名。Yazi 的 q 依赖父 Shell 函数，Q 保持原目录。插件内的 PDF 命令仅覆盖 Yazi 当前使用的单页参数。Lcode 的运行文件与系统 OpenCode 分离，常规启动沿用原用户配置和数据。

## 关键取舍与不变量

| 风险 | 本次处理 | 证据入口 |
| --- | --- | --- |
| 路径同名、重复状态、意外加载 | 只内置构建时绑定的清单。用户注册表用一份原子文件选择版本，进程启动核对 ID。禁止包内链接。 | [管理器测试](crates/lumen-plugin-host/src/plugins/tests.rs) |
| 依赖环、命令冲突、升级中断 | 启用前检查完整依赖图。先锁注册表，再为选中的包取得运行期共享锁。更新保留上一版。 | 同一组 512 个三节点图和运行锁测试 |
| GUI 绘制同步读取回复 | 每个活跃富回复窗格按需使用一个线程，最多 8 个待办、2 个返回，每帧最多构建 3 个画布。缓存按缩放复用，目标预算 48 MiB、384 项，至少留一项。 | [路径缓存](apps/lumen-rune/src/paths.rs)、[回归](apps/lumen-rune/typeset-smoke.mjs) |
| 预览失效或复制缺块 | 回复原文另存最多 128 项，每项上限 32 KiB。退出捕获时丢弃该通道与缓存。显式复制缺失的原文仍可能同步读取。 | 鼠标复制、两种分屏与返回位置检查 |
| 伪造导航、跨窗格写入 | 终端导航必须匹配本窗格随机值和活跃来源。编辑器请求另有调用级授权，不能由普通终端文本注册插件。 | 分片导航单测、[编辑器测试](tests/plugin-editor/) |
| 应用异常退出与关闭竞态 | 正常退出回收临时会话，Windows Job 限定子进程树。异常码保留在本地，拒绝运行中删除。 | [并发及崩溃测试](platforms/windows/test-plugins.ps1) |

## 后续目标

1. 逐步收敛旧版描述符。保持同一编辑器、多个会话间的授权与一次性回执语义，增加语言无关的公开接口示例。
2. 继续测量同版核心安装与完整安装的尾延迟，专门追踪磁盘读取、字体与矢量上传、回复返回时的同步通知。性能数字见[实测记录](docs/performance/README.md)。
3. 扩展能力前先加入可选的系统隔离与签名来源验证。当前完整子进程能访问当前用户资源，不能用于不可信插件。Lua 适合编辑器侧集成，Wasm 等待具体受限工作负载，暂不引入新的 ABI。
4. 分别验收 Unix 打包、前后台信号、目录切换、缩放、输入法与真实编辑器链路。跨平台编译结果与桌面实测分列。

[协议与开发](docs/plugin-api/README.md) · [既有工作区和平台细节](docs/ARCHITECTURE.md) · [验收证据](EVIDENCE.md)
