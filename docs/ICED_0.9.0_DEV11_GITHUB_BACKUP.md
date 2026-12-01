# Iced 0.9.0-dev.11 源码上传与本地备份

2026-12-01，Asia/Shanghai。仅备份和版本控制，没有修改运行代码、重新打包或重跑运行测试。
用户明确选择：只上传源码，运行包保留本地。

## G1 — GitHub 实际核验

私有仓库 https://github.com/Y-Deng/lumen-terminal，连接器确认 private，默认分支 main。
Windows OpenSSH 执行 git push --atomic --set-upstream origin 后，git ls-remote --heads --tags origin 读回通过（均退出 0）。
源码分支 fix/display-clarity 已上传提交 c14aad131a03ac9e2c782ee7de7bdcdd0746913a；后续文档提交只推进该分支，不移动版本标签。

| 标签 | 远端解引用提交 |
| --- | --- |
| iced-v0.9.0-dev.4 | 4775a1a1adcf2f2e011229f34470e8445fde9c0a |
| iced-v0.9.0-dev.5 | 4f73cbdbe36e79409daee1f14dd9afcbc9ba48d9 |
| iced-v0.9.0-dev.6 | f6cafd905fc779d17a8e2e169fd1220397ace71b |
| iced-v0.9.0-dev.7 | dacfe37a8064af77d30febf2a345b911b2446026 |
| iced-v0.9.0-dev.8 | 3283ad1ab088696fe85a2a568859eea0dcde24af |
| iced-v0.9.0-dev.9 | 21053772dafee3701d9dd791fcf5abe1b44f6146 |
| iced-v0.9.0-dev.10 | 011792113106c8c29f8eeebf0527030284cc7103 |
| iced-v0.9.0-dev.11 | c14aad131a03ac9e2c782ee7de7bdcdd0746913a |

dev.11 的注释标签对象为 afb1d5e60e41d998c410934c38b94adbbfa4f101。
推送前已存在的所有远端分支和标签均逐一对比，保持不变。没有强推、合并 main 或改写旧标签。
Windows 0.8.1 的标签对象仍为 ea031c7ff81cb672a60e539392d7725a74359077。

## G2 — 本地备份及验证边界

上传前重新核验 work/clarity-final-identity.json 中的源码 bundle/source.zip 哈希、Windows dev.11 ZIP、旧 0.8.1/dev.10 EXE，以及当前源码指纹。
生产源码指纹 af008e6809b2739c13166c1cfac536f724f3bfa8287b716119c2413d11be4d33；Windows ZIP SHA256 872e415cff6b901bc0a2e046e68ff1e74aca456e45d9e91c6f74d5f76756d42d。
原源码备份已独立恢复；本次最终文档提交的完整备份、恢复检查与文件哈希索引：../../work/clarity-github-backup-20261201/final.json。
完整备份包括 Git 历史 bundle、最终源码 ZIP、版本标签源码 ZIP、Windows 运行包及校验文件；不包含私人 OpenCode 数据库。
最终分支提交/远端比对：../../work/clarity-github-backup-20261201/remote-final.json。
文档内不嵌入自身最终提交哈希；应核对上述实际文件，不能由此文档推定后续步骤成功。

126 项 Rust 测试、138 项 GUI 检查、四档缩放截图为上一轮 D2 的已验证结果，本次没有重跑。
没有创建 GitHub Release 或上传任何运行包附件；这符合用户本次选择。
Linux/macOS、其他物理 DPI、OS 键鼠/IME 没有本轮验证结果。

## G3 — 环境问题和复现命令

本机 gh auth status 及 release list 返回认证失败/HTTP 401。用户随后选择仅上传源码，无需恢复 CLI 登录。
Git 自带 SSH，以及 GIT_SSH_COMMAND 间接调用的 sh，均报 NtCreateDirectoryObject 访问拒绝（退出 1/128）。
改用原生 Windows OpenSSH 的 GIT_SSH 入口后，SSH 读取/推送成功：

```powershell
$env:GIT_SSH='C:\Windows\System32\OpenSSH\ssh.exe'
$env:GIT_SSH_VARIANT='ssh'
git ls-remote --heads --tags origin
git bundle verify <备份目录>/lumen-terminal.bundle
git clone --mirror <备份目录>/lumen-terminal.bundle <新恢复目录>
git -C <新恢复目录> fsck --full --no-reflogs
```

远端前后快照及推送记录在 ../../work/clarity-github-backup-20261201/，入口脚本 ../../work/publish-clarity-source.mjs。
不读取或输出 Token、密码、私钥；没有改动用户认证设置。
