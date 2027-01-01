# Lumen 本地插件清单与生命周期

API 1 支持[受限 GUI 数据包](../../integrations/sdk/README.md)和可信进程插件。GUI 入口只包含描述数据。进程插件以当前用户身份运行，能够直接访问用户有权访问的文件、进程和网络。权限表只约束 Lumen 提供的接口，无法隔离恶意程序。请先审查整个目录及其依赖，确认来源后再安装或升级。系统不会根据终端输出自动安装或启动插件。

## 运行时选择与授权

- 同一插件升级和回退均不得改变 GUI 与进程类型，也不得新增权限。若确实需要，核对来源及清单后再卸载并重新安装。
- 进程插件可执行 lumen plugin revoke ID CAPABILITY 或 lumen plugin grant ID CAPABILITY。仅限清单中已声明的宿主接口，完整列表见 SDK。规则写入插件状态目录独立的 blocked.json，ID 不变时跨升级和重装保留。不改变旧注册表结构，旧版本不能强制执行新规则。
- 清单的 network、process 供审阅。进程插件使用系统用户身份，不能把清单解释为系统级限制。启动进程时设置 LUMEN_GUI_ONLY=1 可禁止通过插件入口启动进程插件。

## 从选区统计开始

在 Lumen 终端中切到仓库根目录，确认有可用的 Python 3。下面的命令使用 [science 示例](../../examples/plugins/science/main.py)。本地目录请使用绝对路径或带目录分隔符的相对路径。单独的 ID 如 `yazi` 表示安装程序提供的插件。

```powershell
lumen plugin inspect .\examples\plugins\science
lumen plugin install .\examples\plugins\science
lumen plugin list
lumen plugin doctor
```

在 Lumen 中打开 Neovim，选中 `2, 4, 6, 8`，按 **Alt+Shift+M**。示例在浮窗显示样本数、均值和样本标准差，将公式写入 Neovim 的小写 `l` 寄存器。按 Enter 关闭浮窗，回到 Neovim 按 Esc，再输入 `"lp` 即可粘贴。示例接受 2 至 4096 个有限数值，支持空白、逗号或分号分隔。

以下为 [plugin.json 原文](../../examples/plugins/science/plugin.json) 的字段。也可参照 [Windows Yazi](../../extensions/yazi/plugin.json)、[Unix Yazi](../../extensions/yazi/plugin.unix.json) 和 [Windows Lcode](../../extensions/lcode/plugin.json) 查看原生入口和资源声明。

```json
{
  "id": "science",
  "name": "选区统计 · 均值与样本标准差",
  "version": "1.0.0",
  "api": 1,
  "min_host": "0.1.0-alpha.17",
  "platforms": ["windows", "linux", "macos"],
  "command": "science",
  "entry": "main.py",
  "keybinding": "alt+shift+m",
  "pane": "float",
  "permissions": ["editor.selection", "editor.write", "display", "window.float"]
}
```

## 清单规范

每个插件目录直接包含一个 UTF-8 编码的 `plugin.json`，最大 64 KiB。清单采用扁平 JSON 对象，未知字段会导致校验失败。除另有说明外，长度限制均以 UTF-8 字节计。

| 必填字段 | 约束 |
| --- | --- |
| `id` | 长度 1–64，首字符为小写英文字母，其余为小写字母、数字、点或连字符。禁止连续点、末尾点、设备名和 `registry.writer`。跨版本保持一致。 |
| `name` | 非空显示名，最多 128 字节，无控制字符。 |
| `version` | 最多 96 字节的 SemVer 版本，例如 `1.2.0` 或 `1.2.0-beta.1`。 |
| `api` | 整数 `1`。 |
| `command` | 遵守 ID 格式且不能含点。保留 `lumen`、`lumen-media`、`lumen-preview`、`lumen-rich`、`nvim`、`opencode`、`powershell`、`pwsh`、`cmd`。`yazi` 和 `lcode` 的命令与 ID 必须一一同名。 |
| `entry` | 包内普通文件的相对路径，使用 `/` 分隔。GUI 入口以 .gui.json 结尾。Windows 的进程插件支持 `.exe` 和 `.py`，Unix 上非 Python 入口要求执行位。 |

| 可选字段 | 默认值与约束 |
| --- | --- |
| `min_host` | 最低 Lumen SemVer 版本，与构建时 [package.json](../../package.json) 的版本比较。省略时不限制。 |
| `platforms` | 系统名数组，可包含 `windows`、`linux`、`macos`。省略或空数组允许所有系统，声明不代表已实测。 |
| `args` | 最多 128 个不含 NUL 的字符串，排在用户传入的参数前。宿主直接启动程序，不解析 Shell 语法。 |
| `resources` | 最多 128 个必需的包内相对文件路径，发现插件时检查是否存在。安装会复制整个目录，包括未列出的资源。 |
| `keybinding` | 可选的 `alt+shift+小写英文字母`。保留 `n f d z h j k l`。每个插件最多一个。 |
| `pane` | 默认为 `current`。`float` 需声明 `window.float`，`right` 和 `down` 需声明 `window.split`。 |
| `permissions` | 默认空数组。仅支持下表名称，禁止重复。 |
| `dependencies` | 最多 64 项的插件 ID 到 Rust `semver::VersionReq` 字符串的映射，例如 `{"tools":"^1.2","reader":">=2.0.0, <3.0.0"}`。禁止依赖自身。预发布依赖需显式指定对应预发布版本。 |
| `settings` | 字符串到字符串的默认配置，例如 `{"units":"SI"}`。键长 1–64，限 ASCII 字母、数字、下划线、点和连字符。值最多 4096 字节且不含控制字符。配置以明文保存，避免放入密钥。 |

请将插件文件单独放入干净目录，包含子目录在内共不超过 16384 项、1 GiB、32 层。文件名使用 UTF-8，同目录内忽略大小写后须唯一。禁止以点开头、以空格或点结尾的名称、Windows 设备名、控制字符、路径分隔符及 `: * ? " < > |`。程序拒绝符号链接、Windows 重解析点（含目录联接）和特殊文件。避免在安装或更新时改动源目录。

## 权限与运行环境

| 能力 | 作用 |
| --- | --- |
| `editor.selection` | 读取关联 Neovim 的选区或当前行。 |
| `editor.write` | 写入受支持的编辑器目标，如寄存器和临时缓冲区。 |
| `editor.open` | 请求编辑器打开工程范围内的文件。 |
| `workspace.read` | 读取工作区上下文。 |
| `events` | 订阅 `editor.opened`、`editor.saved`，同时要求 `workspace.read`。 |
| `display` | 使用宿主富媒体显示接口。显示插件包或数据目录之外的图片、PDF 还需 `workspace.read`，并限制在工程范围内。 |
| `window.float`、`window.split` | 允许宿主用浮窗、分屏承载命令。 |
| `network`、`process` | 声明联网、启动子进程的意图，供安装者审查，不提供操作系统级访问控制。 |

- `lumen plugin run COMMAND [ARGS...]` 在当前终端运行，退出后回到 Shell。Rune 菜单或快捷键按 `pane` 安排窗口。为避免向已有程序注入按键，菜单或快捷键启动 `current` 命令时会新建终端标签。
- `.py` 入口优先使用绝对路径 `LUMEN_PYTHON`，再搜索 PATH 的绝对目录中的 `python3` 或 `python`。Windows 跳过 WindowsApps 占位程序。宿主传入 `-B -s`、UTF-8 环境以及指向安装目录 `sdk` 的 `PYTHONPATH`。需自行准备解释器及第三方依赖。
- 子进程收到 `LUMEN_HOME`、`LUMEN_PLUGIN_ID`、`LUMEN_PLUGIN_DIR`、`LUMEN_PLUGIN_DATA`、`LUMEN_PLUGIN_SETTINGS`（合并默认值后的 JSON）和 `LUMEN_PLUGIN_PERMISSIONS`（逗号分隔）。包目录只作读取，缓存与用户文件写入 `LUMEN_PLUGIN_DATA`。
- 在关联的 Lumen 窗格中，宿主按声明为单次调用建立会话，编辑器联动使用来源窗格。请通过 [Python SDK](../../integrations/sdk/lumen.py) 使用宿主接口。独立 Shell 缺少窗格上下文时无法提供编辑器联动。进程退出后会话授权失效。

## 管理与故障恢复

以下命令统一加前缀 `lumen plugin`。`ID` 代表清单的 `id`，`COMMAND` 代表 `command`。安装和升级均只读取本机目录，不联网下载依赖。

| 命令 | 行为 |
| --- | --- |
| `inspect DIR` | 检查清单和声明的文件，列出版本、权限、命令及依赖，不执行插件。安装时还会校验整包与依赖关系。 |
| `list`、`doctor` | 列出启停状态、来源和问题。`doctor` 还检查已选本地包的完整内容摘要，有错误时返回非零状态。正常完成时可显示最近一次运行的退出码。 |
| `install DIR` | 安装经过检查的本地副本，保留源目录。ID 已安装时使用 `update`。 |
| `update DIR` | 覆盖同一 ID 的当前版本，包括安装程序提供的版本。要求 SemVer 优先级严格提高，单改构建元数据无效。保持启停状态和设置。 |
| `rollback ID` | 互换当前版本和上一版。只保留一个回滚位置。回滚到随安装程序提供的版本时读取现有安装文件，需仍装有该组件。 |
| `enable ID`、`disable ID` | 注册或停用命令与快捷键。先停用依赖方，再停用被依赖的插件。 |
| `config ID`、`config ID KEY VALUE` | 查看合并后的配置，或覆盖清单中已声明的一项。例如声明了 `units` 才能执行 `lumen plugin config ID units SI`。 |
| `remove ID` | 注销插件、移除受管本地版本和回滚记录，保留设置、数据与开发源目录。若存在安装程序提供的同名组件，会在当前用户下隐藏该组件。可用安装程序取消选装以回收安装文件。 |
| `install yazi`、`install lcode` | 恢复已隐藏且安装文件仍在的组件。文件缺失时重新运行安装程序选装。 |

从图形界面安装或更新本地目录时，管理器会记录预览清单和整包的摘要。确认后若清单或目录内容改变，操作中止，请重新检查再确认。命令行的 `inspect` 是独立的只读操作，直接执行 `install DIR` 或 `update DIR` 表示信任操作时的目录内容。

管理器串行提交变更。运行时先持有注册表共享锁，解析一次命令并取得对应插件的共享锁，再释放注册表锁。这样不同实例可以同时运行，管理器也可以修改其他插件。更新或移除正在运行的插件前，请先退出它的全部实例。宿主不会强行中断运行。

启用时要求所有依赖已启用、版本匹配且无循环。重复的命令或快捷键不会按扫描顺序抢占，冲突项会收到诊断。会破坏其他正常启用插件的管理操作将被拒绝。

### 存储与诊断边界

用 `LUMEN_PLUGIN_STATE` 可指定独立的绝对状态目录，不含 `..`。默认位置沿用宿主的用户数据根目录。

| 平台 | 默认位置 |
| --- | --- |
| Windows | `%LOCALAPPDATA%\LumenIced\plugins-v1` |
| Linux | `$XDG_STATE_HOME/lumen-iced/plugins-v1`，未设置时使用 `~/.local/state/lumen-iced/plugins-v1` |
| macOS | `~/Library/Application Support/LumenIced/plugins-v1` |

- 安装程序在 `extensions/<id>/plugin.json` 放置官方清单。自动注册只识别本次构建中登记的插件和逐字节一致的清单。Windows 登记 Yazi 和 Lcode，Unix 登记 Yazi。额外复制到该目录的第三方包不会自动获得命令、快捷键或权限。清单不匹配时请用安装程序修复。通过 `update DIR` 明确批准的本地更新存放在用户目录中，按本地包校验，仍可回滚。
- 本地包按 SHA-256 内容摘要存入 `packages/<id>/<摘要>`。`registry.json` 最多 4 MiB，目录容量上限为 256 个插件。用户数据在 `data/<id>`，`last/<id>` 记录最近一次运行的时间和退出码。
- 安装程序提供的文件以安装来源为信任基础。发现本地插件会核对其清单摘要和声明的资源路径。执行 `doctor` 会额外校验本地文件内容。摘要用于检测更改，无法验证发布者身份。
- 安装或升级先暂存并检查新包，再发布目录、原子替换注册文件，最后清理淘汰的版本。替换前失败时沿用原注册状态。意外终止可能留下未引用的文件，清理失败时程序会报告已生效的操作。请先备份并核对注册信息，避免直接清空整个状态目录。
- 当待清理的本地包内容与原摘要不符时，操作会中止以保护改动。先备份改动，将运行数据移到 `data/<id>` 并恢复原包内容，再重试。修改源码请在开发目录中进行，递增版本后使用 `update DIR`。

实现入口见 [管理器](../../crates/lumen-platform/src/plugins.rs)、[清单和依赖校验](../../crates/lumen-platform/src/plugins/manifest.rs)、[目录校验](../../crates/lumen-platform/src/plugins/package.rs) 和 [启动逻辑](../../crates/lumen-platform/src/activation.rs)。
