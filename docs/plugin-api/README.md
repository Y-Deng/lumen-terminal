# Lumen 插件接口 v1

这是面向本地进程的接口。宿主识别 `plugin.json` 的 `api: 1` 和 `min_host`。未知版本或字段会报错。兼容性以本版清单、示例和测试为准，尚未承诺跨所有预发布版本的二进制 ABI。

- [清单、生命周期、命令和权限](manifest.md)
- [从零开发 Python 插件](../plugin-development/editor.md)
- [可直接安装的选区统计](../../examples/plugins/science/)
- [共享 SDK](../../integrations/sdk/)

- [声明式 GUI 协议与独立 SDK](../../integrations/sdk/README.md)

## 能力范围

| 成熟度 | 使用范围 |
| --- | --- |
| GUI v1 | 仅解释界面数据，支持分页、输入筛选、文本、公式、内嵌图片、列表、表格和按钮。进程插件也可通过 display.gui() 提交同样的界面。 |
| v1 主接口 | 可信目录安装、显式更新回退、依赖约束、进程执行、声明命令与键位、设置、独立数据目录。声明 current、float、right、down 选择承载方式。 |
| v1 编辑与显示 | 按实例获取选区、打开工程内文件、写入指定寄存器或临时缓冲区、工程信息。Python 调用 math、markdown、table、image、pdf、plot，复用 Lumen 的进程和显示票据。 |
| 实验 | 有时限的 editor.saved 订阅、AI 草稿收件箱、通用返回票据及旧版兼容回执。上游回复的矢量适配由应用提供。 |
| 留待后续 | 进程暂停和恢复、通用窗口句柄及任意跨窗格控制、任意修改选区、主题或任务事件总线、通用动态画布 API、在线市场、系统沙箱。 |

### 使用显示接口

下面的代码可以放在声明了 `display` 的 Python 插件入口中。图片和 PDF 可以来自包内或插件自己的数据目录。访问工程文件另需 `workspace.read`，SDK 会核实工程根。显示接口以当前窗格为目标，按终端滚动和裁剪规则显示。公式使用 LaTeX 输入，转换能力受 MiTeX 和 Typst 支持范围限制。表格接受二维行列表或支持 to_csv 的对象。

~~~python
import lumen

lumen.display.math(r"\int_0^1 x^2\,dx=\frac{1}{3}")
lumen.display.markdown("**采样结果**")
lumen.display.table([["x", "y"], [1, 2], [2, 4]])
lumen.display.plot([1, 2, 3], [1, 4, 9])
input("Enter 关闭")
~~~

Python 包不依赖 pip，需外部 Python 3.10+。原生可执行入口不要求 Python。其他语言可按同一清单启动，调用安装目录内的 lumen 命令，或按 [SDK 实现](../../integrations/sdk/lumen_editor.py) 读写结构化请求。Lua 在 Neovim 内处理请求。没有另行提供完整的 Rust、Lua 或 C++ 编辑器 SDK。

### 进程和数据边界

1. 用户安装时明确授权整个目录。GUI 先计算摘要，确认后再核对清单和所有包文件。官方清单的固定摘要不能证明可执行文件来自可信发行方。CLI 的 inspect 仅供检查。
2. 命令行 run 使用已有终端，不自动打开新窗格。菜单和快捷键为声明的布局新建 PTY。current 从设置页启动时打开独立标签，避免向用户正在运行的应用写入命令。没有插件时不需要启动插件进程。
3. 入口继承终端标准流和经过筛选的环境。宿主提供 LUMEN_HOME、LUMEN_PLUGIN_ID、LUMEN_PLUGIN_DIR、LUMEN_PLUGIN_DATA、LUMEN_PLUGIN_SETTINGS、LUMEN_PLUGIN_PERMISSIONS。目录和设置都可能包含个人信息，不应记录到日志。不要转发会话令牌。
4. 编辑器授权与窗格绑定，按请求检查来源、目标、工程和权限。事件订阅有租期并合并高频事件。大图和矢量数据保留在媒体文件中，终端传递窗格内的引用。Python 显示请求有 30 秒超时。不要把终端输出用作命令、文件路径或授权凭据。
5. 正常退出、启动失败和已运行插件的异常退出释放租约与授权文件。每个插件保存最后一次退出码。强制终止整个宿主、断电等情况可能遗留临时文件。不要将本地子进程视为权限隔离。它仍可使用当前账户的本地文件、网络和其他继承环境。
