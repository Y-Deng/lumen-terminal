# 在 Lumen 里使用 Pi

[插件源码](../../examples/plugins/pi) · [Pi 官方 RPC](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/rpc.md) · [模型配置](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/models.md) · [编辑器 SDK](editor.md)

## 首次启动

在 Windows 的 Lumen Rune alpha.18 或更新版本里使用。只安装核心组件即可。请准备 Python 3.10 以上、Node.js 22.19 以上及随 Node 提供的 npm。Python 只用标准库。Windows 首选 `LUMEN_PYTHON` 指定的绝对路径，然后查找 PATH 中的 Python，最后尝试 uv 的 3.14 至 3.10 版本链接。

先阅读插件目录中的脚本与权限。在 Lumen 的 PowerShell 执行以下命令。

~~~powershell
$piDir = Join-Path $env:LUMEN_HOME 'examples/plugins/pi'
lumen plugin inspect $piDir
lumen plugin install $piDir
lumen plugin run pi --setup
~~~

`--setup` 仅在明确调用时用 npm ci 安装 `@earendil-works/pi-coding-agent@1.12.0`，锁文件随插件提供。禁用安装脚本、审计和捐赠提示。首次安装依赖需联网或有完整 npm 缓存。下载目录在插件私有数据目录下，安装通过版本检查后改名为 `engine-1.12.0`。重复运行只检查版本。不会替换全局 Pi 或 OpenCode。

已有 Pi 配置可直接在目标工程的 Shell 执行 `lumen plugin run pi`。没有配置时，先执行 `lumen plugin run pi --login` 打开官方交互程序，输入 `/login` 按提示认证，最后用 `/quit` 返回。也可按 Pi 文档配置 `~/.pi/agent/models.json` 或供应商环境变量。设置了 `PI_CODING_AGENT_DIR` 时使用该目录。切勿把密钥写入 Lumen 插件设置。

~~~powershell
lumen plugin run pi
lumen plugin run pi --model provider/model-id
lumen plugin run pi --continue
lumen plugin run pi --no-session
~~~

以上是独立示例。将 `provider/model-id` 换成可用模型。持久指定默认值用 `lumen plugin config pi model provider/model-id`。在单个 PowerShell 窗格可以定义 `function lpi { lumen plugin run pi @args }`，随后用 `lpi` 启动。此命令不改用户 Profile。插件已启用时也可用 `Alt+Shift+P` 在新标签启动。

## 对话和回到编辑器

| 操作 | 方法 |
| --- | --- |
| 发送、换行 | `Enter` 发送，`Shift+Enter` 或 `Ctrl+J` 换行 |
| 编辑 | 左右移动，Home 和 End 前往草稿首尾，`Ctrl+U` 清空 |
| 查看上下文 | 鼠标滚轮、PgUp、PgDn 或上下键。滚回末尾继续跟随 |
| 切换模型 | `/model` 后用上下键选择，Enter 确认，Esc 取消 |
| 取消生成 | `Esc`，等待 Pi 报告本轮结束 |
| 新会话与退出 | `/new` 开始新会话，`/quit` 或 `Ctrl+D` 退出。草稿非空时再次按 Ctrl+D 确认 |
| 追加选区 | 在 Neovim 选中文字再按 `Space c o c`。可继续编辑，确认后自行发送 |
| 跳转与返回 | 在 Pi 按 `Alt+O` 或 `Ctrl+O`，选择引用，按 Enter。回到 Neovim 普通模式按 `Space c o r` |

建议先在 `paper/edit` 启动 Neovim，在 `paper/chat` 启动 Pi。确保 `paper` 有 `.git` 或 `.lumen-root`。在当前可见回复里查找 `edit/report.md:3:5`、`edit/report.md#L3C5` 或带行号的 Markdown 链接。含空格的文件名用反引号包裹。路径优先相对于工程根目录，其次相对于启动目录。只能在同工程的已打开编辑器中定位。多个编辑器或接收端时按列表选择。通过编辑器快捷键启动的进程绑定来源编辑器。请避免将未保存的敏感信息交给模型。

## 权限和限制

- 默认传递工具白名单 `read,grep,find,ls`。执行 `lumen plugin run pi --agent` 才开启 Pi 默认的写入、编辑和 Shell 能力。该模式可能直接执行操作，不会逐次征求确认。仅用于可信工程。白名单不提供系统沙箱。模型可通过读取工具取得本机可访问文件，发送请求可能产生费用。
- 每个客户端独立使用一个 Pi RPC 进程。不会复用 Lcode 服务、账号或会话。为避免加载任意第三方 UI，关闭扩展发现与 MCP，使用 `--offline` 避免 Pi 启动时更新。模型调用仍可联网。扩展对话框请求会被取消。这里只提供文中的命令集，未复刻官方 TUI 的全部扩展、树状会话选择和附件输入。
- 输出流先显示文本，单条助手消息结束后交给 Rune 排版。支持常用 LaTeX、Markdown 表格和独占一行的本地图片引用，如 `![plot](figures/result.png)`。图片路径相对工程根目录，允许 PNG、JPEG、GIF、WebP 与 PDF 首页。禁用远程图片自动下载。代码块保留原文。复杂混排或排版失败时可见文本回退。选区和回复引用不会自动执行命令。
- 草稿最多 128 KiB。默认使用 Pi 自身的会话存储。继续会话显示最近 120 条消息，界面还限制显示块数量和总长度。超过 RPC 单条记录上限 8 MiB 会断开，请启动新会话。`--no-session` 不持久化 Pi 会话，不能阻止远端服务商保留请求。
- `lumen plugin disable pi` 停用，`lumen plugin enable pi` 恢复，`lumen plugin remove pi` 注销并移除插件包。先退出所有 Pi 窗格。插件数据、Pi 引擎、登录凭据和历史会话均保留。

## 开发验证

在仓库根目录运行 `python tests/pi/test_pi.py`。缺少引擎时自动跳过真实 RPC 用例。将环境变量 `LUMEN_PLUGIN_DATA` 指向包含 `engine-1.12.0` 的隔离测试数据目录，重跑可测试回环流式回复、读取临时文件、取消、恢复和新建会话。另用 `LUMEN_TEST_NVIM` 指向实际 Neovim 二进制，执行 `python tests/plugin-editor/test_bridge.py`。

窗口测试请在独立安装中先设置新的绝对路径 `LUMEN_PLUGIN_STATE`，用该安装的 `bin/lumen.exe` 完成插件 install 和 --setup。保持该变量，使用新的结果目录，串行运行以下命令。测试启动本地模拟模型和真实 Pi 进程，使用合成文件，不需要供应商凭据。

~~~powershell
node apps/lumen-rune/typeset-smoke.mjs $runtime $floatResults --pi
node apps/lumen-rune/typeset-smoke.mjs $runtime $tabResults --pi --interactions-tabs
~~~

保留结果中的 `interactions.json`、`offline/provider.jsonl`、`image.png`、`before.png`、`return.png` 和 `draft.png` 供复查。不要提交本机路径、终端记录或任何会话数据。
