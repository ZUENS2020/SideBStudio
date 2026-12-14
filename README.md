# Side B 0.6.0

Side B 是一款本地桌面音乐播放器。打开程序直接进入完整资料库。首页、专辑、艺人、歌曲、喜欢、最近播放、普通和智能播放列表、队列、十段均衡器、迷你模式与沉浸播放页都在同一个窗口中。播放独立于壁纸和系统播放器。默认离线，重新打开时恢复位置并保持暂停。

## 开始使用

- **Windows x64**　解压便携版到可写目录，双击 `SideB.exe`。保留同目录的 `portable.flag` 和 `sideb.catalog.json`。安装版运行 `SideB-Setup-x64.exe`，在开始菜单打开 Side B Player。托盘可用时，关窗可继续播放，完全退出可用托盘菜单或「设置 → 关于 → 退出」。
- **Linux x86_64**　解压 `SideB-Linux-x86_64.tar.gz`，进入 `SideB` 运行 `./SideB`。需要 glibc 2.35 或更新版本、桌面环境、ALSA、Fontconfig 和合适的中文字体。选择文件使用桌面门户。如显卡驱动不支持默认渲染器，可试 `SLINT_BACKEND=winit-software ./SideB`。
- **macOS**　提供 Apple 芯片与 Intel 的构建流程。此次本机交付未包含在 Mac 实机上验证过的安装包。

第一次点「添加音乐文件夹」，播放器会递归读取标签、时长和封面并监听目录变化。可以继续添加其他目录。音乐文件保持原样。点歌曲开始播放，点底部封面或歌名进入播放页。点封面切换歌词，滚轮浏览，点击歌词行可跳到对应时间。右下角可打开队列。

- 播放页歌名右侧的「…」可调背景速度。默认「标准」，另有「静止」「轻柔」「活跃」。暂停后背景逐渐停稳。仅关闭背景流动不会影响歌词同步。希望同时减少切页与歌词动画时，选择「减少动态效果」。
- 按空格播放或暂停，左右方向键切歌。在播放页按 L 切换歌词，F 或 F11 切换全屏，Esc 返回。Windows 可使用 Ctrl+Alt+J、K、L 全局切歌与暂停，快捷键被占用时以系统注册结果为准。
- 搜索支持 `artist:AJR & has:lyrics`、`plays>=3`、`ext:flac | ext:wav` 等规则。可用歌单管理入口保存筛选条件或整理当前选中歌曲。

## 按需添加功能

发行包把播放器和插件分开提供。将同一版本和平台的 `-Plugins.zip` 解开，把 `Plugins` 目录放在程序旁边，在「设置 → 插件」中点「安装并启用」。也可点「从文件安装」选择一个或多个 `.sbp`，此路径安装或更新的插件需要手动启用。有依赖时请先启用依赖。旧版 `studio.sbp` 已停用，完整界面随主程序启动。

| 功能 | 所需插件 |
| --- | --- |
| MP3、FLAC、WAV、常见 AAC/M4A、Vorbis/OGG 等本地音频 | 直接播放，具体取决于容器与编码 |
| 本地 NCM 的标签、封面和播放 | `ncm.sbp` |
| 按需转码，例如 Opus、WMA | `converter.sbp`，另需 PATH 中的 `ffmpeg` 与 `ffprobe`，解码为流 |
| 同名、内嵌和指定目录的时间轴 | `lyrics.sbp` |
| 网易云本地歌词导出文件 | `cloudmusic.sbp` |
| 已有译文的时间对齐和显示 | 一个歌词来源与 `translation.sbp`。不自动生成翻译 |
| 自动从 LRCLIB 补充时间轴 | `javascript.sbp` 与 `lrclib.sbp`，另需为该插件授权 `lrclib.net` |
| JS 命令、歌词脚本或界面扩展 | `javascript.sbp` 与对应脚本包，可试 `track-inspector.sbp` 曲目信息卡 |
| Windows x64 Python、Node 脚本或 VST3 效果器 | 分别启用 `scripts.sbp` 或 `effects.sbp`，运行条件见 [SDK](sdk/README.md) |

## 自动匹配歌词

例如歌曲为 `夜行.ncm`，可在同一目录或 `Lyrics`、`Lyric`、`歌词` 子目录放 `夜行.ttml`、`夜行.yrc`、`夜行.lrc`。本地歌词插件也能读常见内嵌歌词和 MP3 的毫秒型 SYLT。已有独立歌词库时，在「设置 → 插件 → 选择歌词目录」中指定，支持按歌手、标题与文件名匹配。网易云的 JSON 导出可以用 `夜行.netease.json`、`夜行.cloudmusic.json`、`夜行.ncm.json`、`夜行.yrc.json` 等名称。译文可来自导出内容或歌曲旁的 `夜行.t.lrc`、`夜行.trans.lrc`、`夜行.translated.lrc`。

手动指定的有效文件优先。自动匹配先找本地时间轴，只有缺失时才尝试已启用的在线来源。播放页的「…」中可重新读取、恢复自动匹配、调整时间和字号。逐字高亮保持同一基线。没有时间信息时保留原文。

可选的 LRCLIB 同步歌词默认没有网络权限。仅在该插件的「联网权限」中允许 `lrclib.net` 后，才会为播放或正在打开的当前曲目请求匹配，需要系统 curl。插件能接收歌名、艺人、专辑和时长。没有上传歌曲、路径、播放历史或登录信息。已匹配时间轴存入用户目录的 `LyricCache`，撤销授权后仍可离线读取已有缓存。停用插件可关闭该来源。可用性取决于曲目标签和服务收录情况。未向其他播放器注入代码，未读取账号信息。网络接口说明见 [LRCLIB 文档](https://lrclib.net/docs.txt)。

## 数据与升级

| 环境 | 用户目录 |
| --- | --- |
| Windows 便携版 | 程序旁的 `Data` |
| Windows 安装版 | `%LOCALAPPDATA%\SideBStudio` |
| Linux | `$XDG_DATA_HOME/SideBStudio`，通常为 `~/.local/share/SideBStudio` |
| macOS | `~/Library/Application Support/SideBStudio` |

退出程序和托盘后备份整个用户目录。`library.sqlite` 保存曲库、队列、歌单、历史和进度。程序旁的 `Plugins` 存放可选安装包，用户目录的 `Plugins` 存放已安装插件与授权。移除插件保留音乐文件和歌单。原生插件需与发行清单匹配。只安装可信扩展，逐插件和域名管理授权。

在原用户目录启动时会读取现有曲库。只有旧版 `player.json` 时尝试导入原目录和进度。原生插件版本不匹配时需使用随新版提供的包重新安装。另有针对独立 0.5 便携版的复制工具，使用和安全限制见 [构建与验证](docs/TESTS.md)。

## 项目

Rust 2024、Slint、Rodio、Symphonia 与 SQLite。仓库根目录执行 `cargo build --release --locked` 可构建完整播放器。参考[设计记录](docs/PLAN.md)了解模块边界与性能取舍。支持的私有格式以已安装解码器为准。
