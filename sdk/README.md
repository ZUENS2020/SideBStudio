# Side B 插件 SDK · API 1

`.sbp` 是一个 ZIP，根目录必须有 UTF-8 编码的 `plugin.json`。基础版只识别用户手动安装的包。音乐文件夹中的可执行文件、脚本和插件包不会自动加载。安装和更新都从停用状态开始。手动启用后，宿主才会激活满足依赖的插件。

## 五分钟制作一个自定义命令

在源码或 SDK 解压目录中运行以下命令。打包脚本仅用 Python 标准库。

```sh
python sdk/pack.py sdk/artist find-artist.sbp
python sdk/pack.py sdk/lined lines-json.sbp
python sdk/pack.py sdk/sidecar local-karaoke.sbp
```

在基础版的「插件 → 从文件安装」选择 `studio.sbp`、`javascript.sbp` 和 `find-artist.sbp` 并分别启用。在 Studio 里选择一首歌，打开设置的脚本区，执行「查找同一艺人」示例。修改源文件后重新打包、安装和启用。脚本只在本地运行。

### 插件描述

```json
{
  "api": 1,
  "id": "my-artist",
  "name": "查看同一艺人",
  "kind": "js-command",
  "version": "1.0.0",
  "description": "用当前曲目的艺人名称检索本地音乐",
  "requires": ["javascript"]
}
```

`id` 长度为 1 至 64，首字符为小写英文字母，后续允许小写字母、数字和连字符。避免 Windows 保留名。`requires` 匹配能力类型，禁用依赖时下游包自动失效。脚本包只可包含 `plugin.json`、`main.js`。打包器计算脚本的 SHA-256 并写入 `files`。脚本最大 128 KiB，禁止额外代码文件及原生程序。脚本以严格模式函数体执行，使用 `return` 返回普通 JSON 数据。

```js
const artist = input.track?.artist?.trim()
if (!artist) return { message: "歌曲缺少艺人信息" }
return { message: "正在查找 " + artist, search: "artist:" + artist }
```

输入包含 `api`、`track` 和 `eq`。没有选中歌曲时 `track` 为 null，否则包含曲名 `title`、艺人 `artist`、专辑 `album` 和时长 `seconds`。没有媒体路径、账号或 Cookie。输出必须含 `message`，可选 `search` 和 `eq`。前两项各限 256 UTF-8 字节。`eq` 是十个 -12 至 12 的整数。命令输出上限 8 KiB。脚本无法向宿主提交进程命令或文件写入请求。

### 联网授权

`js-command` 可以声明 `"domains": ["example.org"]`，最多八个不同的完整域名。默认无授权。卸载、更新或更换脚本后原授权失效。用户在「插件 → 权限」逐项允许或撤销。允许后，该脚本可以把输入中的信息放进请求路径。仅授权可信脚本及域名。

示例位于 `sdk/domain-example`，需要自行打包安装和手动运行。脚本可返回 `{"request":{"domain":"example.org","path":"/"}}`。获得授权后，宿主代理至多一次 HTTPS GET，再用包含 `input.response` 的输入执行一次脚本。域名必须精确匹配，使用公开 IPv4、443 端口、固定解析结果和系统 curl。禁用代理、重定向与 curl 配置文件，响应体上限为 1 MiB。实现参数可参照 [curl 手册](https://curl.se/docs/manpage.html)。其他脚本类别无此权限。网络示例测试只覆盖授权、拒绝及撤销，没有向公网发起请求。

运行引擎为独立进程中的 Boa。没有 Node、浏览器、任意文件访问或原生模块接口。限制递归、循环次数、输出和响应时间。隔离不等于完整的恶意代码防护。建议只安装可审计的脚本。

## 接入新歌词格式

- **文件关联**。参考 `sdk/sidecar`。类型 `sidecar` 只声明相对后缀，如 `karaoke.lrc`。支持 lrc、ttml、yrc、txt 结尾。需要可解析该类型的歌词来源。无代码。
- **自定义解析器**。参考 `sdk/lined`。类型 `js-lyrics` 只可声明一到四个以 `.lyrics.json` 或 `.lyrics.txt` 结尾的复合后缀。依赖 `javascript`。自动读取同名 UTF-8 普通文件，最大 1 MiB。输入为 `{api:1, text:"文件文本"}`。输出为 `{lyric:"[00:00.00]夜行", translation:"[00:00.00]Night ride"}`。没有翻译时可以省略 `translation`。译文需要启用 `translation.sbp`。
- **已有导出**。网易云本地导出 JSON 用 `cloudmusic.sbp`，可能包含 `yrc`、`lrc`、`ytlrc` 和 `tlyric`。解析器与播放进程分开，不访问外部播放器或账号。

## Windows x64 可选宿主

启用 `scripts.sbp` 后，可将自定义文件放入用户数据目录下的 `scripts`。仅接受 1 到 40 位小写字母、数字、短横线和后缀 `.py` 或 `.js`。同名用户文件优先。输入变量为 `sideb`，向标准输出打印一次 JSON。返回格式同 JS 命令。Python 使用包内 CPython 3.14 裁剪运行时，支持纯 Python 标准库。此处的 Node 脚本需要本机 `C:\Program Files\nodejs\node.exe`。普通 `js-command` 不需要 Node。

每次执行创建临时 AppContainer，禁止联网、限制单进程及 256 MiB 内存，脚本 64 KiB，运行上限 3 秒。仅在用户主动执行时运行。示例见 `sdk/scripts`。

启用 `effects.sbp` 后，在用户数据目录的 `effects` 放置 x64 单文件 `.vst3`，或含 `Contents/x86_64-win/同名.vst3` 的目录。设置中选择单个立体声效果器，下一次载入曲目时开始处理。只把插件二进制送入临时容器。依赖外部文件、授权服务或专有驱动的插件可能无法加载。同名 `.json` 可传参数 ID 到 0 至 1 归一化值的映射，例如 `{"0":0.5}`。按每块 512 帧立体声 f32 处理，超时则旁路。当下不提供编辑器、效果链和延迟补偿。

## 开发原生扩展

原生适配器需要在源码工作区新增实现，加入 `tools/bundles.py` 的 `NATIVE` 映射，重新构建对应目标的发行包。每个 worker 的 `platforms`、`files` 由打包器填入，原生插件清单摘要随程序写入 `sideb.catalog.json`。程序以这个受信任文件为准，不支持从外部安装任意原生二进制。SHA-256 可检查完整性，无法代替来源认证。随包的原生程序具有普通用户进程权限，Windows 额外脚本和外部 VST3 由隔离宿主约束。

| 类型 | 交互 |
| --- | --- |
| decoder | `probe <path>` 返回 JSON 元数据。声明 `probe_batch` 时 `probe-batch` 从标准输入接收最多 64 个路径，按顺序返回元数据或 null。 `art <path>` 返回原始图片。 `decode <path> <毫秒>` 返回 SBA2、u32 小端采样率、u16 小端声道数和交错 f32 小端 PCM |
| lyrics | `load <path> [手动选择路径]` 返回 `lyric_api::Bundle`，支持嵌入式或同名歌词 |
| translation | `align <path>` 从标准输入读 Bundle，返回 `lyric_api::Sheet` |
| frontend | 通过同一用户目录下的 `frontend.json` 与 `returned.json` 交接 `Playback`。关闭后回到基础版 |

参考 `engine/src/plugins.rs`、`engine/src/pipe.rs`、`plugins/lyric-api` 和各插件目录下的 `plugin.json`。能力扩展需要版本化及本地测试。不要把第三方二进制、歌词、账号数据或媒体打进 SDK。

