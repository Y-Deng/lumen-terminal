# STATUS — 界面显示清晰度

2026-12-01；fix/display-clarity；Windows 0.9.0-dev.11。

## 本次备份状态

源码提交 c14aad131a03ac9e2c782ee7de7bdcdd0746913a 及八个 dev.4–dev.11 标签已上传并读回核验。旧远端引用未变；运行包按用户要求仅本地保留。最终文档提交/完整备份与恢复结果以 ../../work/clarity-github-backup-20261201/final.json 为准。[核验记录](docs/ICED_0.9.0_DEV11_GITHUB_BACKUP.md)。

## 清晰度开发已完成与已验证（本次未重跑运行测试）

- 恢复默认 sRGB 界面混合及边界像素对齐；按实际窗口 DPI × 应用缩放对齐终端字形原点，字号/格子/用户设置不变（D1）。
- 126 项 Rust 单测、Clippy、release 构建、架构检查通过（D2）。
- 四档应用缩放的前后实际 wgpu 截图完成；120% 对照中发灰/发胀的笔画边缘减轻（人工观察，不是主观评分的量化）（D2）。
- 138 项完整 GUI 检查、两条 Lcode 各 22 项、6 项共享配置、70 次组件测试、36/36 公式、60 次 Shell 启动压力及退出验证通过（D2）。
- Windows 完整运行包 ZIP 的 9519 个载荷哈希核对通过，无多余文件（D3）。

## 最终记录

清晰度实现与运行包验收已完成。原始包身份在 ../../work/clarity-final-identity.json；本次 GitHub 后续核验在 ../../work/clarity-github-backup-20261201/remote-final.json 和 final.json。接手须核对实际文件及 git status。

## 阻塞、未实现、未验证和已知问题

- 无待用户处理的阻塞；源码已推送，运行包附件按用户选择未上传。
- 本次显示器实际 DPI 为 100%；应用缩放 100/120/150/200% 已截图，其他物理显示器及跨显示器拖动未实测。纯计算测试覆盖 0.75–3.75 倍组合比例。
- 灰度抗锯齿仍不同于 Windows ClearType；未改变位图原始分辨率，不声称低分辨率原图会增加细节。
- Linux/macOS、物理键鼠/IME、真实模型账户及任意第三方插件未验证。
- OpenCode 共享服务异常重连仍可能调用 ensure/stop；本轮未修复，不能以正常路径测试通过声称消除该风险。之前恢复记录在 ../../work/opencode-service-recovery-20261201/README.md。
- Neovim UI/RPC 迁移、彻底消除所有位置竞态仍未完成。R/Y/S/A/Q 为历史记录。
