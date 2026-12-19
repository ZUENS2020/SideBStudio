[![Side B · Windows x64 开源本地音乐播放器](docs/media/side-b.png)](https://github.com/ZUENS2020/SideBStudio/releases/latest)

<p align="center">
  <a href="https://github.com/ZUENS2020/SideBStudio/releases/latest"><strong>下载 Windows 版</strong></a>　 /　 <a href="#安装插件"><strong>安装插件</strong></a>　 /　 <a href="docs/GUIDE.md">使用手册</a>　 /　 <a href="#播放性能">播放性能</a>　 /　 <a href="CHANGELOG.md">更新记录</a>
</p>

Side B 是一款 Windows 本地音乐播放器。添加一个或多个音乐文件夹，就能按专辑、艺人或文件夹浏览，也可以把不同目录的歌曲放进同一张播放列表。

> [!IMPORTANT]
> **播放 NCM、在线匹配歌词需要另外安装插件。** 打开 **设置 → 插件 → 插件市场**，选择插件，点击 **获取**。在线歌词还需在 **联网权限** 中授权所选来源。

## 安装插件

MP3、FLAC、WAV 等常见格式可以直接播放。首次启动时，Side B 会在后台下载 **本地歌词、双语译文、JavaScript 引擎**。如果下载未完成，也可以在插件市场手动安装。

| 想使用的功能 | 需要安装并启用的插件 |
| --- | --- |
| 播放本地 `.ncm` 文件 | **NCM 音频**。启用后重新打开歌曲。 |
| 在线匹配同步歌词和已有译文 | **聚合歌词** + **JavaScript 引擎**。在「联网权限」中选择网易云音乐或 LRCLIB。 |
| 显示本地歌词和译文 | **本地歌词** + **双语译文**。可将同名 `.lrc` 放在歌曲旁，译文需由歌词文件提供。 |
| 播放需要转码的音频 | **FFmpeg 转码**。系统还需能找到 `ffmpeg` 和 `ffprobe`。 |

<details>
<summary><strong>查看安装示例、离线安装和升级说明</strong></summary>

![在插件市场打开聚合歌词，点击右侧的获取](docs/media/plugin.png)

- **检查安装状态**　打开「设置 → 插件」，确认插件开关已打开。在线歌词的联网权限需要单独开启。
- **离线安装**　在「设置 → 插件」选择「从文件安装」，选中 `.sbp` 插件包，再手动启用。
- **从 2.0 升级**　在「插件市场 → 可更新」中更新 **JavaScript 引擎** 至 2.1.0，即可复用脚本进程。
- **从 1.x 升级**　请在市场重新安装需要的 API 2 插件，原曲库和缓存可以保留。

[完整插件清单与安装说明](docs/GUIDE.md#按需添加功能)　·　[在线歌词设置](docs/GUIDE.md#自动匹配歌词)

</details>

## 沉浸播放

点开底部播放栏，封面展开，背景随专辑色彩过渡。[原文和译文](docs/media/lyrics.png)同步滚动，点击任意一句即可跳转。

<p align="center">
  <a href="docs/media/playback.webp"><img src="docs/media/playback.webp" width="49%" alt="从曲库展开播放页，双语歌词同步滚动"></a>
  <a href="docs/media/switch.webp"><img src="docs/media/switch.webp" width="49%" alt="切换歌曲时封面和背景色平滑过渡"></a>
</p>

## 曲库与播放队列

<p align="center">
  <a href="docs/media/home.png"><img src="docs/media/home.png" width="49%" alt="资料库首页"></a>
  <a href="docs/media/up-next.png"><img src="docs/media/up-next.png" width="49%" alt="播放页右侧的待播队列"></a>
</p>

## 迷你播放器

<p align="center">
  <a href="docs/media/mini.png"><img src="docs/media/mini.png" width="540" alt="带置顶按钮和单行歌词的迷你播放器"></a><br>
  窗口可以置顶，点击「原 / 译」切换单行歌词。
</p>

## 播放性能

Side B 2.0.8　/　i9-12900H　/　RTX 3070 Ti Laptop　/　32 GB

<!-- qhd -->
Windows x64 · 2560 × 1440

| 渲染帧率 | CPU | GPU 最忙引擎 | 私有工作集 |
|:---:|:---:|:---:|:---:|
| **120.0 FPS** | **0.94%** | **0.97%** | **53.5 MiB** |

双语歌词播放 60 秒，取后 30 秒。内存为中位数，其余为平均值。[查看测试详情](docs/performance/README.md)
<!-- qhd -->

---

[插件市场](https://github.com/ZUENS2020/SideB-Plugins)　·　[插件 SDK](https://github.com/ZUENS2020/SideB-SDK)　·　[构建与测试](docs/TESTS.md)　·　[发布流程](docs/RELEASE.md)

原创代码采用 [AGPL-3.0-only](LICENSE)。第三方组件、素材和外部项目保留各自许可。
