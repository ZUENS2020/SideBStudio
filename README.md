# Side B 0.5.0

Side B 是一款离线的桌面音乐播放器。第一次启动只要选一个音乐文件夹。基础版可以递归读取歌曲、标签、时长与封面，监听文件变化，搜索、切歌、暂停、调整进度与音量。退出时保存播放位置。重新启动后等待你按播放。

## 打开播放器

- Windows 便携版解压到可写目录，双击 `SideB.exe`。保留旁边的 `portable.flag` 和 `sideb.catalog.json`。安装版使用 `SideB-Setup-x64.exe`，在开始菜单打开 Side B Player。两种发行包都不预装插件。
- Linux 解压 `SideB-Linux-x86_64.tar.gz`，进入 `SideB` 后运行 `./SideB`。此处的 x86_64 版本需要 glibc 2.35 或更新版本、桌面环境、ALSA、Fontconfig 和合适的中文字体。系统文件选择器使用桌面门户。没有门户时可以直接输入路径。
- macOS 提供原生构建脚本和两种架构的持续集成配置。本次本地交付没有在 Mac 真机上验证的安装包。

在首屏点「选择音乐文件夹」。选好后可从左下角更换，右上角刷新。空格播放或暂停，左右方向键切歌，搜索时按回车播放第一项。用 Ctrl+L 可粘贴完整路径，在插件页粘贴单个 `.sbp` 路径。基础版不连接系统播放器、壁纸或在线曲库。

## 只装自己需要的功能

插件包与播放器单独分发，使用同一平台、同一次构建的文件。解压对应的 `-Plugins.zip`，打开基础版的「插件 → 从文件安装」，可以多选 `.sbp`。安装或更新后默认停用。依赖缺失时，插件页会说明还需要哪一种组件。手动启用后生效。移除要再次确认。

| 想做什么 | 需要启用的包 |
| --- | --- |
| 播放 MP3、FLAC、WAV、常见 AAC/M4A、Vorbis/OGG 等本地音频 | 基础版即可，具体取决于容器和编码 |
| 播放本地 NCM，显示标签和封面 | `ncm.sbp`，可以单独使用 |
| 遇到不支持的编码时按需转码，例如 Opus、WMA | `converter.sbp`，在系统路径中提供 `ffmpeg` 和 `ffprobe`。播放时转为音频流，不改源文件 |
| 歌单、智能筛选、喜欢、历史、专辑、艺人、队列、均衡器、沉浸页 | `studio.sbp`，启用后点击「打开 Studio」 |
| 同名或内嵌歌词 | `studio.sbp` 和 `lyrics.sbp` |
| 网易云歌词导出文件 | `studio.sbp` 和 `cloudmusic.sbp`。仅读取本地文件，不注入网易云进程，不读取登录态 |
| 显示已有译文 | 在一个歌词来源的基础上启用 `translation.sbp`。负责时间对齐，不调用机器翻译 |
| 运行跨平台 JS 命令或歌词脚本 | `studio.sbp`、`javascript.sbp` 和对应的脚本包 |
| Windows x64 的 Python、Node 脚本或 VST3 效果器 | `studio.sbp`，再按需启用 `scripts.sbp` 或 `effects.sbp` |

也提供三个示例。 `find-artist.sbp` 是按当前艺人筛选的脚本命令，`lines-json.sbp` 支持同名 `.lines.lyrics.json`，`local-karaoke.sbp` 配合本地歌词插件匹配 `.karaoke.lrc`。开发示例、脚本协议和联网权限见 [SDK](sdk/README.md)。

### 歌词与译文

例如歌曲为 `夜行.ncm`，在同一目录放 `夜行.lrc`、`夜行.yrc` 或 `夜行.ttml`。本地译文可命名为 `夜行.t.lrc`、`夜行.trans.lrc`、`夜行.translated.lrc`。网易云导出的歌词响应可命名为 `夜行.netease.json`、`夜行.cloudmusic.json`、`夜行.ncm.json` 或 `夜行.yrc.json`。导入插件优先采用逐字时间，兼容 `data` 包裹的响应。示例使用自拟测试歌词。

```json
{
  "yrc": {"lyric":"[1000,1000](1000,500,0)夜(1500,500,0)行"},
  "lrc": {"lyric":"[00:01.00]夜行"},
  "tlyric": {"lyric":"[00:01.00]Night ride"}
}
```

有多个来源时先尝试手动选择的文件，再按插件优先级读取。歌词高亮只改变字形内的亮度，整行共用固定基线。换句时整行平滑滚动，非当前行可柔焦。没有歌词时保留封面和播放控制。

### 播放与数据

基础版和 Studio 各自维护视图。打开及退出 Studio 时传递文件夹、歌曲、进度、音量与播放状态。切换时音频设备会重新打开，可能短暂停顿。Windows 版 Studio 支持托盘和 Ctrl+Alt+J/K/L 全局上一首、播放暂停、下一首。智能筛选支持 `artist:AJR & has:lyrics`、`plays>=3`、`ext:flac | ext:wav` 等表达式。

| 配置 | 用户数据 |
| --- | --- |
| Windows 便携版 | 程序旁的 `Data` |
| Windows 安装版 | `%LOCALAPPDATA%\SideBStudio` |
| Linux | `$XDG_DATA_HOME/SideBStudio`，通常为 `~/.local/share/SideBStudio` |
| macOS | `~/Library/Application Support/SideBStudio` |

基础版使用 `player.json` 和可重建的 `index.json`。Studio 在首次使用时建立 `library.sqlite`。备份前退出所有窗口和托盘，复制整个数据目录。卸载插件只移除已安装的插件目录及其授权。歌单和播放记录保存在数据目录中。程序目录中的 `Plugins` 存放待安装包，数据目录中的 `Plugins` 存放实际加载的插件。

原生插件按随播放器发布的清单核对完整性。请保持清单和程序来自同一次可信构建。第三方 JS 命令默认离线，只有主动申请网络的命令才会显示权限入口，可逐插件、逐域名授权或撤销。歌词脚本、Windows 隔离脚本和 VST3 没有联网授权入口。仅安装你信任的扩展。

## 源码

Rust 2024、Slint、Rodio、Symphonia。仓库根目录默认只构建基础版。运行 `cargo build --release --locked` 即可。完整构建、原生平台条件和复测命令见 [构建与验证](docs/TESTS.md)，设计与模块边界见 [设计记录](docs/PLAN.md)。未实现通用的私有格式解码、在线搜歌或第三方客户端控制。
