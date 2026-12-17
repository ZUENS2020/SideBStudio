![Side B · 轻快的本地音乐播放器，Windows x64](docs/media/header.svg)

<p align="center">
  <a href="https://github.com/ZUENS2020/SideBStudio/releases/latest"><b>下载 Side B</b></a>　 ·　 <a href="docs/GUIDE.md">使用手册</a>　 ·　 <a href="docs/performance/README.md">性能实测</a>　 ·　 <a href="https://github.com/ZUENS2020/SideB-Plugins">插件市场</a>　 ·　 <a href="https://github.com/ZUENS2020/SideB-SDK">插件开发</a>　 ·　 <a href="CHANGELOG.md">更新记录</a>
</p>

## 从一张封面，进入整首歌

点开底部播放栏，封面沿着原来的位置展开，专辑的颜色在背景里流动。歌词和译文在右侧跟着音乐滚动。

<p align="center">
  <a href="docs/media/expand.webp"><img src="docs/media/expand.webp" width="900" alt="从资料库播放栏展开到沉浸播放页"></a>
</p>

<table>
<tr><th width="50%">逐句跟唱</th><th width="50%">接下来听什么</th></tr>
<tr>
<td><a href="docs/media/sync.webp"><img src="docs/media/sync.webp" alt="双语歌词平滑滚动，当前行亮起"></a></td>
<td><a href="docs/media/queue.webp"><img src="docs/media/queue.webp" alt="在播放页展开队列，再切回歌词"></a></td>
</tr>
<tr><td>点任意一句跳转。两句之间保留上一句。</td><td>展开队列查看下一首，收起后回到当前歌词。</td></tr>
</table>

## 应用截图

<p align="center">
  <a href="docs/media/library.png"><img src="docs/media/library.png" width="49%" alt="首页 · 专辑封面、最近添加和悬浮播放栏"></a>
  <a href="docs/media/playing.png"><img src="docs/media/playing.png" width="49%" alt="沉浸播放 · 专辑、时间轴和双语歌词"></a>
</p>

<p align="center">
  <a href="docs/media/compact.png"><img src="docs/media/compact.png" width="540" alt="迷你播放器 · 单行歌词、置顶和播放控制"></a><br>
  <sub>迷你播放器可置顶，点「原 / 译」切换单行歌词。</sub>
</p>

<sub>以上动效与截图来自 0.6.5 的 After Hours 演示曲库。点击图片可查看原图。动图经过压缩，实际渲染帧率见下方实测。</sub>

## 播放性能 · 本地优化版

<!-- qhd -->
**2560 × 1440 · 120 FPS 上限 · Windows x64**

| 渲染帧率 | CPU | GPU 最忙引擎 | 私有工作集 |
|:---:|:---:|:---:|:---:|
| **120.0 FPS** | **1.14%** | **0.23%** | **55.8 MiB** |

隔离桌面播放双语歌词 60 秒，表中取后 30 秒。内存为中位数，其余为均值。展开和播放期间的内存峰值为 70.2 MiB，返回首页时为 73.9 MiB。[测试环境、采样方法与原始记录 →](docs/performance/README.md)
<!-- qhd -->

## 技术实现

| | |
|---|---|
| **渲染** | Rust 和 Slint 构建界面。Skia 在 GPU 上绘制专辑动态背景，[玻璃着色器](docs/GLASS.md)处理局部折射与边缘高光。 |
| **歌词** | 在工作线程排版双语歌词，缓存字形遮罩。滚动时由 GPU 移动各行，逐字高亮只更新变化的区域。 |
| **曲库** | 添加多个本地文件夹，按艺人、专辑或目录浏览。移除集合会保留磁盘上的歌曲。 |
| **插件** | [基础插件](https://github.com/ZUENS2020/SideB-Essentials)首次启动时后台下载。[聚合歌词](https://github.com/ZUENS2020/SideB-Official-Plugins#聚合歌词)等扩展可从市场安装，联网按插件和域名单独授权。 |

[Windows x64 安装版](https://github.com/ZUENS2020/SideBStudio/releases/latest/download/SideB-Setup-x64.exe)　·　[便携版](https://github.com/ZUENS2020/SideBStudio/releases/latest/download/SideB-Windows-x86_64.zip)　·　[构建与测试](docs/TESTS.md)　·　[发布流程](docs/RELEASE.md)

## 许可

本仓库的原创代码采用 [GNU AGPL v3.0 only](https://github.com/ZUENS2020/SideBStudio/blob/main/LICENSE)。第三方组件、素材及索引指向的外部项目保留各自许可。
