# 桌面版本发布

[首页](../README.md) · [构建测试](TESTS.md) · [Desktop 工作流](../.github/workflows/desktop.yml)

| 触发方式 | 结果 |
|---|---|
| PR、普通分支代码推送、手动运行 | 构建测试并保留 Actions 产物 |
| main 代码推送 | 额外汇总 Windows x64 包并校验发布说明 |
| 推送符合 v数字.数字.数字 的版本标签 | 全部通过后创建草稿，核对远端文件摘要，再公开 |

仅修改首页、展示素材、性能数据或展示工具的分支推送会跳过构建。手动运行只构建 Windows x64，不发布。只有发布任务获得仓库内容写权限。

从 v1.0.2 开始，Release 的五个下载包和校验清单都以 `SideB-v主.次.补丁-` 开头。CI 汇总时从 Cargo 读取版本号，校验清单记录最终文件名。构建中间文件保持固定名称。GitHub 自动生成的源码归档由平台管理。

## 发布前

1. 更新 Cargo 工作区版本、锁文件和 CHANGELOG.md 顶部的同名版本章节。检查 README 实测标注是否仍指向测试版本。
2. 合并至 main，检查 Windows x64 任务，下载汇总包抽查。确认仓库允许 Actions 写入 Releases。
3. 确认发布后，再给 main 历史中的目标提交推送精确的版本标签。普通 main 提交不会直接发布。

## 失败处理

版本、源码提交、平台清单及校验和均须匹配。上传后校验 6 个文件的名称及 SHA-256。若草稿阶段中断，先核查草稿及日志。工作流不会覆盖同名 Release。对已公开的版本用新版本号修复。

本地检查可运行 `python tools/verify_release.py <汇总目录>` 和 `python tools/release_notes.py <汇总目录> <版本标签> <完整提交哈希>`。

## 插件市场与安装包

[SideB-Plugins](https://github.com/ZUENS2020/SideB-Plugins) 只维护索引。作者在自己的 GitHub 仓库提交 .sbp，使用完整提交号在索引项目执行 `python catalog.py --add OWNER/REPO COMMIT path/plugin.sbp`，审核后合并。官方包由 [SideB-Official-Plugins](https://github.com/ZUENS2020/SideB-Official-Plugins) 托管。新原生包由宿主验证 Ed25519 签名，清单绑定源码提交与载荷哈希。旧版保留已知清单指纹。官方发行清单写入 tools/official.lock.json，commit 指向发行文件所在的提交。

[SideB-Essentials](https://github.com/ZUENS2020/SideB-Essentials) 锁定 Windows x64 的三个基础包。2.1 使用独立的远端清单 `essentials-2.1.json`，保留原 `essentials.json` 供 2.0 系列使用。更新合集时先确认其 Windows CI 作业通过，再同步 `tools/essentials.lock.json`，更新 `tools/essentials.py` 中的 COMMIT 和 LOCK_SHA。若改变清单文件名，需同步 `src/essentials.rs` 的远端地址与 `tools/essentials.py` 的 `MANIFEST`。运行 `python tools/essentials.py --all` 核对远端锁文件和所有目标。构建只下载数据，不执行远端脚本。

Desktop 工作流按目标预取并验证基础包。发行打包直接读取固定提交上的插件，重新计算实际分发的原生清单指纹。安装程序、便携包和可选插件压缩包均排除三个基础插件。首次启动按 Essentials 主分支清单下载，如清单不可用则保留待安装状态，下次启动重试。构建锁文件仅供 CI 验证。验证程序拒绝缺包、多包、摘要不符或未受信任的构建。

同步依赖时运行 `python tools/pin_plugins.py <官方发行提交> <官方源码提交> <Essentials提交>`。核对差异后运行 `./tools/build.ps1`。签名密钥仅由官方插件发布者管理，主程序 CI 无需密钥。

## Windows 安装器

采用 Inno Setup 7.1.1 x64。打包时在 target 中准备固定 SHA-256 的便携编译器。安装器支持简体中文和英语，不请求管理员权限，按当前用户注册卸载项。应用安装目录与用户数据目录相互独立。升级和卸载前从托盘退出播放器，安装器不会终止播放进程。

静默部署使用 Inno Setup 原生参数，旧版自定义的 `--quiet` 已停用。

```powershell
$process = Start-Process -FilePath '.\SideB-v1.0.2-Setup-x64.exe' -ArgumentList '/SP-','/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART' -Wait -PassThru
if ($process.ExitCode -ne 0) { throw "安装失败 $($process.ExitCode)" }
```

安装日志自动记录在系统临时目录，指定日志文件可用 `/LOG="文件路径"`。静默安装不启动播放器。CI 仅在 GitHub 托管的临时 Windows 环境中执行实际安装、旧版迁移、占用拦截、覆盖修复和卸载测试。安装与卸载不会请求插件下载，首启策略由播放器管理。


## 插件发布顺序

1. 发布 SDK 提交，确保播放器和 Official 的 Cargo.lock 指向同一提交。
2. 在 Official 的 Windows CI 完成后运行 `python tools/publish.py <源码提交> <运行编号>`。用 `python tools/publish.py <源码提交>` 复核签名。全量发布提交发行目录，增量发布只提交变更的 `plugins/<id>/<version>/<id>.sbp` 和包含源码提交、运行编号及包摘要的 `build.json`。
3. 在市场仓库运行 `python official.py <发行提交> <源码提交>` 生成 candidate.json。首次切换 API 2 时检查候选索引，只纳入正式插件。日常变更用 catalog.py --add 保持已有记录不可变。执行 `python -I catalog.py --verify` 后发布索引。
4. 在 Essentials 运行 `python pin.py <市场提交>` 和 `python -I verify.py windows-x86_64`。清单限本地歌词、双语译文和 JS 引擎。
5. 在播放器运行 `python tools/pin_plugins.py <发行提交> <源码提交> <Essentials 提交>` 和 `python tools/essentials.py --all`，使用隔离环境通过包集成测试后再发版。前两个提交号只锁定离线可选包，若只更新 JS 引擎，保留已有的离线包提交号。锁文件只供构建验证，应用首次运行只读取远端清单。

以上提交号均使用 40 位完整 SHA。候选文件与测试密钥不能进入正式发行目录。
