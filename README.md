<p align="center">
  <a href="https://github.com/ZUENS2020/SideBStudio/releases/latest">
    <picture>
      <source media="(max-width: 600px) and (prefers-reduced-motion: reduce)" srcset="docs/media/side-b-mobile.png">
      <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/side-b.png">
      <source media="(max-width: 600px)" srcset="docs/media/side-b-mobile.webp">
      <img src="docs/media/side-b.webp" width="100%" alt="Side B · Windows 开源本地音乐播放器。点开播放栏的封面，展开双语歌词播放页">
    </picture>
  </a>
</p>

<p align="center">
  <a href="https://github.com/ZUENS2020/SideBStudio/releases/download/v2.2.2/SideB-v2.2.2-Setup-x64.exe"><img src="docs/media/installer.svg" width="158" alt="下载 Windows x64 安装包"></a>
  &nbsp;
  <a href="https://github.com/ZUENS2020/SideBStudio/releases/download/v2.2.2/SideB-v2.2.2-Windows-x86_64.zip"><img src="docs/media/portable.svg" width="112" alt="下载 Windows x64 便携版"></a>
</p>

<p align="center">
  <a href="https://github.com/ZUENS2020/SideBStudio/releases/tag/v2.2.2">v2.2.2</a> · <a href="#封面墙">封面墙</a> · <a href="#安装插件">安装插件</a> · <a href="#播放性能">性能</a> · <a href="docs/GUIDE.md">手册</a>
</p>

**Side B** 是用 Rust 和 Slint 开发的高性能 Windows 本地音乐播放器。

**MP3、FLAC、WAV 可以直接播放。** NCM 播放和在线歌词匹配需要[安装插件](#安装插件)。

## 封面墙

点主页右上角的网格按钮，打开封面墙。每张封面对应一首歌，**滑动时也能单击播放**。拖动浏览，滚轮缩放，悬停查看歌名和艺人。按 <kbd>Esc</kbd> 返回主页。

<p align="center">
  <a href="docs/media/wall-still.webp"><picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/wall-still.webp">
    <img src="docs/media/wall.webp" width="100%" alt="从主页打开封面墙，点播 Octave，拖动画布，缩小查看整片曲库，再放大看封面细节">
  </picture></a>
</p>

## 沉浸播放

点开底栏的封面，背景跟着专辑换色。原文和译文一起滚动，点一句歌词就从那里开始听。鼠标移开后，音量和队列控件会自动淡出。

<p align="center">
  <a href="docs/media/slow-orbit.png"><picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/slow-orbit.png">
    <img src="docs/media/switch.webp" width="88%" alt="连续切换四首歌，封面、歌词和背景从日落暖色过渡到蓝紫色">
  </picture></a>
</p>

<p align="center">
  <a href="docs/media/home.png">浏览曲库</a>　·　<a href="docs/media/lyrics.png">双语歌词</a>　·　<a href="docs/media/up-next.png">播放队列</a>
</p>

### 小窗播放

切到迷你播放器，点图钉就能把它留在其他窗口上方。点「原 / 译」切换原文和译文。拔下耳机时，Side B 会自动暂停并记住进度，接回后点播放继续。

<p align="center"><img src="docs/media/mini.png" width="540" alt="迷你播放器显示单行歌词、置顶按钮、播放进度和音量"></p>

## 播放性能

**Side B 2.2.0 · 2560 × 1440**　开启动态背景与双语歌词，播放三轮，每轮 60 秒。曲线覆盖从主页展开播放页到收起返回的全过程，图中数字取每轮最后 30 秒。

<!-- qhd -->
<p align="center">
<a href="docs/performance/README.md"><picture>
  <source media="(max-width: 600px)" srcset="docs/media/playback-mobile.svg">
  <img src="docs/media/playback.svg" width="100%" alt="平均渲染帧率 119.99 FPS，私有工作集中位数 55.46 MiB，平均 CPU 0.69%，GPU 最忙引擎均值 0.18%">
</picture></a>
</p>

已有曲库预热后，启动到窗口可见的中位数为 **622 ms**。启用 7 个插件时为 **619 ms**。
<!-- /qhd -->

[播放数据](docs/performance/README.md) · [封面墙实测](docs/performance/README.md#封面墙) · [复测步骤](tools/showcase/README.md) · [渲染优化](docs/performance/optimization.md)

## 表达式搜索

想找出常听的 FLAC？把下面这行粘进搜索框，在菜单里选「保存为智能播放列表」。下次打开时，播放满三次的 FLAC 会自动出现在里面。

```text
ext:flac & plays>=3
```

换成 `!has:lyrics` 可以找出缺少歌词的歌。普通播放列表也支持跨文件夹多选，只记录歌曲位置。移除文件夹集合会保留磁盘上的原文件。

## 安装插件

打开 **设置 → 插件 → 插件市场**，选择插件，点 **获取**。首次启动时，Side B 会在后台下载 **本地歌词、双语译文、JavaScript 引擎**。下载中断会在下次启动时重试。

- **播放 NCM**　获取 **NCM 音频**，重新打开歌曲。
- **同步歌词与译文**　获取 **网易云歌词**，在「联网权限」允许 `music.163.com`。启用双语译文后，已有单语时间轴也能按需补译。
- **同步原文**　获取 **LRCLIB 同步歌词**，单独授权 `lrclib.net`。两个来源可任选，也可同时启用。
- **显示已有译文**　把 `歌名.lrc` 和 `歌名.t.lrc` 放在歌曲旁，保持两份文件的时间戳一致。双语译文插件会对齐已有文本。

<details>
<summary><strong>查看授权、离线安装和升级方法</strong></summary>

- **更新在线歌词**　先在「设置 → 插件」更新 JavaScript 引擎，再更新已安装的歌词源。2.2.2 版歌词源需要 2.2.2 或更高版本的播放器和引擎。
- **从聚合歌词迁移**　安装需要的来源并分别授权，再停用原插件。原有缓存保留。两款插件都无需平台登录。
- **导入 JSON**　「网易云歌词导入」只读取本地导出的文件，与在线查询分开。
- **从文件安装**　在「设置 → 插件」选择本地 `.sbp` 包，然后手动启用。联网权限按插件、按域名单独授予。
- **转码与音效**　使用 **FFmpeg 转码** 需确保系统能找到 `ffmpeg` 和 `ffprobe`。启用 **VST3 效果器** 后，将兼容的 64 位 `.vst3` 放进[数据目录](docs/GUIDE.md#数据与升级)下的 `effects`。
- **从 2.0 升级**　打开「插件市场 → 可更新」，将 JavaScript 引擎升级到 2.1.0。升级播放器会保留原有插件。
- **从 1.x 升级**　到市场重新安装需要的 API 2 插件，曲库和缓存可以保留。

[安装与排查](docs/GUIDE.md#按需添加功能)　·　[歌词格式与缓存](docs/GUIDE.md#自动匹配歌词)

</details>

## 自定义播放器示例

下面这个首页同时启用了三个界面插件。**收藏优先** 把常用入口移到侧栏上方，**快捷播放** 在精选专辑下加入三个按钮。开关 **夜色** 时，布局保留，音乐继续播放。

<p align="center">
  <a href="docs/media/extensions.png"><picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/extensions.png">
    <img src="docs/media/theme.webp" width="88%" alt="播放中热切换夜色主题，保留侧栏顺序和队列、喜欢、播放顺序三个按钮">
  </picture></a>
</p>

- **音乐来源**　用 **只读目录** 把本地目录或已挂载的网络盘放到侧栏，点开目录直接听，无需先导入曲库。
- **界面组合**　侧栏、播放栏、封面和歌词可分开调整。多个插件修改同一区域时，在「设置 → 插件 → 界面优先项」选择。
- **快捷操作**　按钮、右键菜单、快捷键和歌曲双击可以执行同一条命令。界面与命令支持热重载，解码器和音效在重新打开歌曲时生效。

<details>
<summary><strong>开发插件 · 从一个队列按钮到一个音乐来源</strong></summary>

只用一个 [`plugin.json`](https://github.com/ZUENS2020/SideB-SDK/blob/3e03ef92b2477b04fad20f67e360d7083c5fe104/sdk/composition.md) 就能在主页加一个原生按钮，用 `Ctrl+Shift+Y` 打开队列。纯声明式插件无需启动脚本引擎。

- [界面脚本](https://github.com/ZUENS2020/SideB-SDK/blob/3e03ef92b2477b04fad20f67e360d7083c5fe104/sdk/ui.md)可以响应事件、更新原生组件并调用开放的命令。JavaScript 引擎按需启动，每次请求使用独立上下文，进程空闲约 5 秒后退出。
- [音乐来源接口](https://github.com/ZUENS2020/SideB-SDK/blob/3e03ef92b2477b04fad20f67e360d7083c5fe104/sdk/music.md)支持将账号下的目录、歌单和曲目映射到侧栏，按需解析音频。喜欢、建歌单和增删曲目由来源插件声明并实现，操作只作用于对应账号。网易云歌词和 LRCLIB 只查询歌词，没有账号或歌单权限。
- [插件 API 2](docs/architecture/composition.md) 可声明最低播放器版本、所需能力、依赖范围与冲突项。市场索引指向作者仓库的固定提交，播放器下载时校验包摘要与清单。

</details>

---

[更新记录](CHANGELOG.md)　·　[插件市场](https://github.com/ZUENS2020/SideB-Plugins)　·　[官方插件](https://github.com/ZUENS2020/SideB-Official-Plugins)　·　[插件 SDK](https://github.com/ZUENS2020/SideB-SDK)　·　[构建与测试](docs/TESTS.md)　·　[发布流程](docs/RELEASE.md)

原创代码采用 [AGPL-3.0-only](LICENSE)。第三方组件与素材保留各自许可。
