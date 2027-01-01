# Lumen GUI SDK · alpha.20

这个 SDK 可单独解压，使用 Python 3.10+ 标准库和随包的 Windows x64 清单检查器。开发与打包不依赖 Lumen 源码、Rust、npm 或网络。运行界面需要 Lumen Rune alpha.20 或更高兼容版本。

## 第一个插件

在 SDK 解压根目录（或 Lumen 安装根目录）打开 PowerShell。示例把工程和发布目录放在用户目录中。两处都必须是新目录。

~~~powershell
python .\sdk\lumen_gui.py init "$HOME\labboard-src"
python .\sdk\lumen_gui.py check "$HOME\labboard-src"
python .\sdk\lumen_gui.py build "$HOME\labboard-src" "$HOME\labboard"
~~~

打开 Lumen，在终端运行下面的命令。

~~~powershell
lumen plugin inspect "$HOME\labboard"
lumen plugin install "$HOME\labboard"
lumen plugin run labboard
~~~

输入 Muon 筛选表格，点击「清除筛选」恢复。Tab、←、→ 切页，Esc 或「关闭」回到 Shell。插件运行时持有版本锁。编辑源目录的 view.gui.json 后，在 plugin.json 中调高 version，用 build 生成新的输出目录。关闭所有该插件的实例后执行下列操作。

~~~powershell
lumen plugin update "$HOME\labboard-v2"
lumen plugin rollback labboard
lumen plugin remove labboard
~~~

## 界面协议 v1

发布目录只含 plugin.json 和 view.gui.json。后者以 .gui.json 结尾，宿主把它作为数据处理。下面的脚本可从自己的数据生成页面。将脚本放在 SDK 根目录，在已初始化工程上执行。

~~~python
from pathlib import Path
import json
from sdk.lumen_gui import Page, view

page = (Page("拟合结果").text("参数摘要")
        .input("按名称筛选")
        .table(["参数", "值"], [["a", "0.92"], ["b", "1.13"]])
        .math(r"f(x)=a x^b").button("重置", "reset"))
# page.image(Path("plot.png").read_bytes())
doc = view("我的数据", page, Page("说明").list(["内部示例数据"]))
path = Path.home() / "labboard-src" / "view.gui.json"
path.write_text(json.dumps(doc, ensure_ascii=False), encoding="utf-8")
~~~

- 文档字段为 v（固定 1）、title 和 pages。每页包含 name 和 body 数组。每个元素的 type 和载荷如下。
- text 使用 value。math 使用不带分隔符的单行 tex，走 Rune 数学显示路径。image 使用内嵌 base64 PNG 字符串 png，不加载外部路径。表格用字符串数组 columns 与等宽的二维字符串数组 rows。list 用字符串数组 items。
- input 使用 placeholder，每页最多一个，输入直接筛选当页的表格和列表。Backspace 退格，最多 128 个字符。切页清空筛选。button 使用 label 和 action，允许 next、previous、reset、close。当前版本不执行回调代码。
- JSON 最大 1 MiB，每份最多 8 页、32 个公式、4 张图片，每页 32 个控件、200 行、表格最多 8 列。PNG 最大 384 KiB、1024 × 1024。检查器验证结构及容量，图片完整解码和公式排版在真实界面完成。
- init 可用 --id 改名。清单必须声明 display，pane 默认 current。右分屏和下分屏使用 right、down，需 window.split。浮窗用 float，需 window.float。窗格选择由设置页运行按钮或快捷键启动时执行，Shell 命令始终在当前窗格运行。keybinding 可选，例如 alt+shift+b。

## 在已有进程插件中显示实时数据

已声明并获得 display 的可信 Python 插件可在运行时生成同一种视图。此调用等待用户关闭面板后返回。进程仍按原有信任模型运行，纯 GUI 包不需要 Python。

~~~python
from lumen import display
from lumen_gui import Page, view

display.gui(view("运行结果", Page("统计").table(["项目", "数值"], [["n", 4]])))
~~~

## 权限

GUI 包不执行任何用户脚本，不能请求网络、子进程、文件路径、编辑器或剪贴板写入操作。不要在界面输入敏感内容。开发时的 Python 脚本运行于自己的用户环境，只运行可信脚本。SDK 里的 lumen.py、lumen_editor.py 和 lumen_tui.py 用于兼容原有进程插件。

原生和 Python 进程插件仍拥有当前账号的系统权限。进程插件的宿主接口可用 lumen plugin revoke ID CAPABILITY 撤销，或用 grant 恢复。允许的名称有 display、workspace.read、events、editor.selection、editor.write 和 editor.open。取消 workspace.read 同时使事件订阅不可用。关闭该插件的所有实例后再修改。撤销规则按 ID 持久化，旧宿主不识别该规则。更新和回退不能切换运行类型或扩大清单权限。

从外部 PowerShell 设置 $env:LUMEN_GUI_ONLY='1' 后启动 Lumen，可使插件启动器只允许声明式 GUI。此开关也会阻止经启动器运行的 Yazi、Lcode、Pi 等进程插件。它不限制普通终端命令，不能用作操作系统沙箱。
