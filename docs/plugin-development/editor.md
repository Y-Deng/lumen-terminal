# 用 Python 开发 Lumen 编辑器插件

下面的例子把 Neovim 可视选区交给一个本地 Python 进程，在 Rune 浮窗中显示公式，并将 LaTeX 写回 Neovim 的命名寄存器 `l`。整个过程不保存原文件，不向 AI 服务发送内容。

## 先跑通选区统计

使用安装了 Neovim 组件的 Lumen Rune 和 Python 3.10 或以上版本。插件只用标准库，Lumen 启动时自动提供 SDK。若图形程序找不到 Python，在启动 **Lumen GUI 之前** 为启动进程设置 `LUMEN_PYTHON`，值为可执行文件的绝对路径。Windows 应用商店的占位命令不算解释器。

在 Lumen 的 PowerShell 窗格运行下面的命令。安装前先审阅 [plugin.json](../../examples/plugins/science/plugin.json) 和 [main.py](../../examples/plugins/science/main.py)。

```powershell
$science = Join-Path $env:LUMEN_HOME 'examples/plugins/science'
lumen plugin inspect $science
lumen plugin install $science
lumen plugin list
nvim measurements.tex
```

1. 在新文件空行中输入 `2, 4, 6, 8`，按 `Esc`，再按 `V` 选中该行。无需保存。
2. 保持选区，按 `Alt+Shift+M`。浮窗应显示样本数 4、均值 5 和样本标准差 2.58199。计算使用 `statistics.fmean` 与 `statistics.stdev`，分母是 `n−1`。
3. 按 `Enter` 结束插件，回到原编辑器。按 `Esc` 后可用 `:registers l` 检查结果。只有主动输入 `"lp` 才会粘贴到正文中。

支持 2 至 4096 个有限数值，用空白、英文分号或中英文逗号分隔。没有选区时会提示先选择文本。也可在同一工程的另一个 Shell 窗格运行 `lumen plugin run science`，此时使用该 Shell 窗格。卸载使用 `lumen plugin remove science`，个人数据由宿主保留。

## 独立插件的最小实现

创建一个新目录，放入下面两个 UTF-8 文件，安装时给出目录的绝对路径。命令和快捷键由宿主读取清单注册，插件无需申请全局热键或修改 GUI 代码。

**plugin.json**

```json
{
  "id": "selection-count",
  "name": "选区字符数",
  "version": "1.0.0",
  "api": 1,
  "min_host": "0.1.0-alpha.17",
  "entry": "main.py",
  "command": "selection-count",
  "permissions": ["editor.selection", "editor.write", "display", "window.float"],
  "keybinding": "alt+shift+y",
  "pane": "float"
}
```

**main.py**

```python
import lumen

try:
    selected = lumen.editor.selection()
    tex = f"N={len(selected.text)}"
    lumen.display.math(tex)
    lumen.editor.register(tex, target=selected.target)
    print('已写入 Neovim 的 l 寄存器')
finally:
    input("按 Enter 关闭浮窗")
```

通过 `lumen plugin install <目录绝对路径>` 安装，选中文字后按 `Alt+Shift+Y`。插件退出后宿主清理该窗格与临时媒体。若更改源码，用 `lumen plugin update <目录绝对路径>` 更新已安装副本。需要分屏时将 `pane` 改为 `right` 或 `down`，并将 `window.float` 改成 `window.split`。

## v1 接口与权限

| 入口 | 最小权限 | 行为 |
| --- | --- | --- |
| `lumen.editor.selection()` | `editor.selection` | 返回当前字符、行或块选区，包含尚未保存的修改。普通模式需显式传 `current_line=True` 读取当前行 |
| `lumen.editor.instances()` | `workspace.read` | 返回候选编辑器，每项含 `id`、`root`、`file`。临时缓冲区或无法确认归属的文件名为空 |
| `lumen.workspace.current()` | `workspace.read` | 返回字典，含 `root`、`file`、`line`、`column`、`byteColumn`、`target` |
| `lumen.editor.open("src/note.tex", line=42, column=3)` | `editor.open` | 在已有编辑器中打开工程内的普通文件，定位光标。路径相对工程根目录，或使用工程内绝对路径 |
| `lumen.editor.register(text)` | `editor.write` | 覆盖命名寄存器 `l`，不改剪贴板或正文 |
| `lumen.editor.scratch(text)` | `editor.write` | 普通模式下在编辑器内打开临时文本分屏。禁用 modeline，关闭后释放 |
| `lumen.display.math(tex)`、`markdown(source)`、`table(rows)`、`plot(x, y)` | `display` | 在当前插件窗格内调用 Lumen 的原生显示工具。表格接受二维行序列或 CSV 文本 |
| `lumen.display.image(path)`、`pdf(path, page=2)` | `display` | 读取插件安装目录或私有数据目录中的本地文件。工程内其他文件另外需要 `workspace.read`。媒体解码仍需对应运行组件 |

`Selection` 含 `file`、`text`、`modified`、`target`、`start_line`、`end_line`、`start_column`、`end_column`、`ranges`。行和 Unicode 字符列从 1 开始，选区包含两端。块选区逐行保存 `ranges`，每项含 `text`、`start`、`end` 及 Neovim 给出的 UTF-8 字节列与偏移。文本上限 64 KiB，块选区最多 1024 行。含位置数据的整个请求或回复最多 256 KiB。

### 窗格与工程选择

从 Neovim 触发快捷键时绑定来源窗格，来源关闭后不会转投其他编辑器。通过其他 Shell 启动时只在同一 Lumen 实例内匹配同一工程。从工作目录向上寻找最近的 `.lumen-root` 或 `.git`，支持 Git 工作树的 `.git` 文件。找不到时使用最近的 `.latexmkrc` 或 `latexmkrc`，再回退到工作目录。没有项目标识的两个不同目录可以在共同工程根目录创建一个空的 `.lumen-root`。

候选为零或多于一个时，未指定目标的操作抛出 `LookupError`。有 `workspace.read` 的插件可列出 `editor.instances()`，让用户选择并显式传 `target=实例.id`。读取选区后用 `target=selected.target` 返回结果，避免焦点变化时误写其他窗格。不要持久化实例 ID。请求被拒绝可能产生 `PermissionError` 或 `RuntimeError`。单次请求等待约 3 秒，超时抛出 `TimeoutError`，涉及写操作时先检查执行结果，宿主不会自动重试。

### 实验性事件与 AI 草稿

`events` 与 `workspace.read` 同时授予后可订阅 `editor.opened` 和 `editor.saved`。前者对应 Neovim 进入缓冲区，切回已打开的文件也会触发。后者对应写入完成。事件只传递路径和序号，下面的例子不修改文件。

```python
with lumen.editor.subscribe("editor.saved") as events:
    change = events.next(timeout=10)
    if change:
        print(change["seq"], change["file"])
```

退出 `with` 后取消订阅。每个编辑器最多 8 条订阅，每条租期 60 秒，等待事件期间自动续租。50 毫秒内的通知合并，每条订阅只保留最新事件。消费者较慢时序号可能跳过，不能据此恢复所有历史写入。无订阅时不启动事件轮询。

其他本地 AI 工具可申请 `editor.selection` 和 `workspace.read`，复用与 Lcode 兼容的选区发送协议。

```python
with lumen.editor.draft("本地回复工具") as inbox:
    selected = inbox.receive(timeout=30)
    if selected:
        # 将 selected.text 交给自己的输入框，等用户确认后再提交。
        print(selected.start_line, selected.end_line)
```

在同一工程的 Neovim 中选中文字后按 `Space c o c` 或执行 `:LumenSend`。出现多个接收端时手动选择。每个插件窗格一次只能接收一份草稿流。接收端通过 `receive` 等待时更新存活状态。SDK 仅传选区，不向模型自动提交。原有 `:LcodeSend`、`:LcodeReturn`、`Space c o r` 继续可用。通用 `editor.open` 只在编辑器内定位。从 alpha.18 起，请求过键盘透传的前台 TUI 可用 `ticket = lumen.editor.jump(path, line=3, column=5, target=id)` 申请同时切换焦点，需要 `editor.open`。先保存本地消息锚点，编辑器成功定位后，宿主仅在来源仍是前台窗格时切换焦点。使用 `lumen.editor.returned(ticket)` 轮询匹配的返回通知，消费一次后恢复锚点。跳转成功只代表编辑器已定位，不能据此认定 GUI 一定切换了焦点。每个来源只保存最近一次跳转，不跨客户端重启。新客户端无需持有导航令牌。

`inbox.receive(0, accept=callback)` 可以非阻塞接收。回调成功追加草稿后返回 True，返回 False 时向编辑器报告拒绝。建议定时调用，不要在回调中等待模型响应。可参考 [Pi 插件](pi.md)。

## 安全与验证边界

只安装经过审阅的本地插件。进程仍以当前用户的系统权限运行。清单、独立会话授权、窗格和工程匹配用于约束协作接口，无法隔离故意绕过 SDK 的同账户恶意代码。编辑器不解析终端输出中的插件请求，也不执行插件提供的 Lua、Ex 命令或任意替换选区操作。具备 `editor.open` 的插件在当前 Neovim 配置下打开文件，仍可能触发用户的正常打开文件钩子。

在仓库根目录可运行以下测试，使用独立临时文件和专用测试状态。Windows 脚本要求 PowerShell 7、新建结果目录及具备 Neovim 的测试安装。它向 Rune 的按键处理器送入快捷键事件，不模拟系统键盘。

```powershell
python -B tests/plugin-editor/test_bridge.py
./tests/plugin-editor/windows.ps1 -Runtime $installedRoot -Python $pythonExe -Results $newResults
```

前者用实际 Neovim 无界面进程检查权限、跨目录匹配、选区、定位、草稿、订阅和清理。安装 Node.js 24 或更高版本时，还直接导入 Lcode 的 TypeScript 适配器，检查双向通信并模拟窗口管理器的返回通知。后者额外运行真实 GUI、插件设置页、插件启动器、浮窗、渲染与回写，并核对选区文件哈希、返回窗格和退出后的媒体清理。测试不需要模型账号。
