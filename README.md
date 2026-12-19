[![Side B 2.1.0 · Windows x64 开源本地音乐播放器](docs/media/side-b.png)](https://github.com/ZUENS2020/SideBStudio/releases/latest)

<p align="center">
  <a href="https://github.com/ZUENS2020/SideBStudio/releases/latest"><strong>下载 Windows 版</strong></a> · <a href="#安装插件"><strong>安装插件</strong></a> · <a href="#插件能做什么">插件能力</a> · <a href="#播放性能">播放性能</a>
</p>

Side B 是一款用 Rust 和 Slint 开发的 Windows 本地音乐播放器。添加音乐文件夹后，就能按专辑、艺人或目录浏览，也能把不同文件夹里的歌放进同一张播放列表。

> [!IMPORTANT]
> **播放 NCM、在线匹配歌词需要额外安装插件。** 打开 **设置 → 插件 → 插件市场**，找到需要的插件，点 **获取**。在线歌词还要在该插件的 **联网权限** 中勾选来源。

## 沉浸播放

从底部播放栏展开封面，背景跟随专辑色彩变化。[原文与译文](docs/media/lyrics.png)同步滚动，点一句歌词就能跳到对应位置。

<p align="center">
  <a href="docs/media/playback.webp"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/media/lyrics.png"><img src="docs/media/playback.webp" width="49%" alt="展开播放页，双语歌词随音乐滚动，再收回播放栏"></picture></a>
  <a href="docs/media/switch.webp"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/media/slow-orbit.png"><img src="docs/media/switch.webp" width="49%" alt="连续切歌时封面和背景色的过渡"></picture></a>
</p>

### 曲库与播放队列

<p align="center">
  <a href="docs/media/home.png"><img src="docs/media/home.png" width="49%" alt="Side B 2.1.0 资料库首页"></a>
  <a href="docs/media/up-next.png"><img src="docs/media/up-next.png" width="49%" alt="在播放页查看队列，调整接下来播放的歌曲"></a>
</p>

<p align="center">
  <a href="docs/media/mini.png"><img src="docs/media/mini.png" width="540" alt="带置顶、音量和单行歌词的迷你播放器"></a><br>
  迷你播放器可以置顶。点「原 / 译」切换单行歌词。
</p>

## 安装插件

MP3、FLAC、WAV 等常见格式可以直接播放。首次启动时，Side B 会在后台下载 **本地歌词、双语译文、JavaScript 引擎**。已有用户可在插件市场补装或更新，升级主程序会保留原有插件。

| 功能 | 安装与设置 |
| --- | --- |
| NCM | 启用 **NCM 音频**，重新打开歌曲 |
| 在线歌词 | 安装 **聚合歌词** 和 **JavaScript 引擎**。给聚合歌词授权网易云音乐或 LRCLIB，再打开歌曲 |
| 本地双语 | 启用 **本地歌词** 和 **双语译文**。把 `歌名.lrc` 和 `歌名.t.lrc` 放在歌曲旁，播放器会按时间轴对齐已有译文 |
| 转码 | 启用 **FFmpeg 转码**，确保系统能找到 `ffmpeg` 和 `ffprobe` |
| 音效 | 启用 **VST3 效果器**，将兼容的 64 位 `.vst3` 放入播放器数据目录的 `effects` 文件夹 |

<details>
<summary><strong>查看插件详情、离线安装和升级方法</strong></summary>

![聚合歌词的获取按钮、来源、依赖和联网域名](docs/media/plugin.png)

- **从文件安装**　在「设置 → 插件」选择本地 `.sbp` 包，然后手动启用。插件声明的联网域名仍需单独授权。
- **从 2.0 升级**　打开「插件市场 → 可更新」，把 JavaScript 引擎更新至 2.1.0，连续调用就能复用脚本进程。
- **从 1.x 升级**　到市场重新安装需要的 API 2 插件，曲库和缓存可以保留。

[安装与排查](docs/GUIDE.md#按需添加功能)　·　[在线歌词设置](docs/GUIDE.md#自动匹配歌词)

</details>

## 插件能做什么

同一个首页可以组合多个插件。这里用 **收藏优先** 把常用入口移到侧栏上方，用 **快捷播放** 在精选专辑下增加队列、喜欢和播放顺序按钮。播放时开关 **夜色**，界面会立即切换。

<p align="center">
  <a href="docs/media/extensions.png"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/media/extensions.png"><img src="docs/media/theme.webp" width="82%" alt="播放不中断，切换夜色主题，保留侧栏顺序与首页的三个快捷按钮"></picture></a>
</p>

| 扩展项 | 2.1.0 支持的操作 |
| --- | --- |
| 界面 | 重排侧栏和页面区块，增加原生控件和歌曲列。播放栏、封面、歌词、颜色和间距可分别调整 |
| 命令 | 同一条命令可用于按钮、右键菜单、快捷键和歌曲双击，也能根据当前曲目、队列或歌词行决定是否可用 |
| 来源 | 市场里的 **只读目录** 能在侧栏浏览本地目录或已挂载的网络盘，按需播放，无需导入曲库 |
| 播放 | 接入时间轴和译文来源，扩展音频读取、转码和 VST3 效果处理 |

**出现布局冲突时**，到「设置 → 插件 → 界面优先项」为对应区域选择来源。缺少依赖、版本不符或插件互斥时，插件页会说明原因。界面和命令支持热重载，音频处理的变更在重新打开歌曲时生效。

<details>
<summary><strong>开发插件 · 从一个按钮到一个音乐来源</strong></summary>

- **只改界面**　用一份 `plugin.json` 就能[给主页增加队列按钮](https://github.com/ZUENS2020/SideB-SDK/blob/4844fa4e499a7caabddb827fa4b8b0d8a37c2a35/sdk/composition.md)。纯声明包无需启动 JS 引擎。布局使用播放器提供的原生组件、扩展位置和命令，不能向窗口注入任意 HTML 或执行系统命令。
- **需要交互**　[界面脚本](https://github.com/ZUENS2020/SideB-SDK/blob/4844fa4e499a7caabddb827fa4b8b0d8a37c2a35/sdk/ui.md)可以响应事件、更新面板和调用已开放的操作。JS 引擎按需启动，每次请求使用独立上下文，进程可复用，空闲约 5 秒后退出。
- **接入音乐服务**　[音乐来源接口](https://github.com/ZUENS2020/SideB-SDK/blob/4844fa4e499a7caabddb827fa4b8b0d8a37c2a35/sdk/music.md)允许插件把账号下的目录、歌单和歌曲映射到侧栏，按需解析音频。喜欢、创建歌单和增删曲目等写入由来源声明并实现，操作只作用于对应账号。**聚合歌词只提供歌词**，安装它不会接入该平台的账号或歌单。
- **发布与兼容**　API 2 可以声明最低主程序版本、所需能力、指定插件的版本范围和冲突项。市场索引指向作者仓库的固定提交，下载时校验包摘要与清单。[查看组合与依赖规则](docs/architecture/composition.md)

</details>

## 播放性能

[Side B 2.1.0](https://github.com/ZUENS2020/SideBStudio/releases/tag/v2.1.0)　·　Windows 11　·　2560 × 1440　·　i9-12900H　·　RTX 3070 Ti Laptop　·　32 GB

<!-- qhd -->
| 渲染帧率 | CPU | GPU 最忙引擎 | 私有工作集 | 启动至窗口可见 |
|---|---:|---:|---:|---:|
| **120.00 FPS** | **0.77%** | **0.19%** | **55.12 MiB** | **632 ms** |
<!-- /qhd -->

开启三个基础插件、动态背景和双语歌词。播放三轮，每轮 60 秒，合并每轮最后 30 秒的采样。帧率、CPU 和 GPU 取平均值，内存取中位数。启动时间为已有曲库预热后 12 次的中位数。

[查看总工作集、切页峰值、插件负载与原始数据](docs/performance/README.md)　·　[复测与录屏方法](tools/showcase/README.md)

---

[使用手册](docs/GUIDE.md)　·　[更新记录](CHANGELOG.md)　·　[插件市场](https://github.com/ZUENS2020/SideB-Plugins)　·　[官方插件](https://github.com/ZUENS2020/SideB-Official-Plugins)　·　[插件 SDK](https://github.com/ZUENS2020/SideB-SDK)　·　[构建与测试](docs/TESTS.md)　·　[发布流程](docs/RELEASE.md)

原创代码采用 [AGPL-3.0-only](LICENSE)。第三方组件、素材和外部项目保留各自许可。
