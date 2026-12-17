![Side B · 轻快的本地音乐播放器，Windows x64](docs/media/header.svg)

<p align="center">
  <a href="https://github.com/ZUENS2020/SideBStudio/releases/latest"><b>下载 Side B</b></a>　 ·　 <a href="docs/GUIDE.md">使用手册</a>　 ·　 <a href="docs/performance/README.md">性能实测</a>　 ·　 <a href="https://github.com/ZUENS2020/SideB-Plugins">插件市场</a>　 ·　 <a href="https://github.com/ZUENS2020/SideB-SDK">插件开发</a>　 ·　 <a href="CHANGELOG.md">更新记录</a>
</p>

## 沉浸播放

点开播放栏，封面展开，专辑色彩在背景里流动。歌词与译文随音乐同步滚动。

<p align="center">
  <a href="docs/media/expand.webp"><img src="docs/media/expand.webp" width="900" alt="从资料库播放栏展开到沉浸播放页"></a>
</p>

<table>
<tr><th width="50%">双语歌词</th><th width="50%">播放队列</th></tr>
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

<sub>画面录自 Side B 0.6.5，使用 After Hours 演示曲库。</sub>

## 播放性能

<!-- qhd -->
Windows x64 · 2560 × 1440

| 渲染帧率 | CPU | GPU 最忙引擎 | 私有工作集 |
|:---:|:---:|:---:|:---:|
| **120.0 FPS** | **0.84%** | **0.43%** | **56.6 MiB** |

双语歌词播放 60 秒，取后 30 秒。内存为中位数，其余为平均值。[查看测试详情](docs/performance/README.md)
<!-- qhd -->

## 功能与实现

| | |
|---|---|
| **渲染** | Rust 和 Slint 构建界面。Skia 在 GPU 上绘制专辑动态背景，[玻璃着色器](docs/GLASS.md)处理局部折射与边缘高光。 |
| **歌词** | 在工作线程排版双语歌词，缓存字形遮罩。滚动时由 GPU 移动各行，逐字高亮只更新变化的区域。 |
| **曲库** | 添加多个本地文件夹，按艺人、专辑或目录浏览。移除集合会保留磁盘上的歌曲。 |
| **插件** | [基础插件](https://github.com/ZUENS2020/SideB-Essentials)首次启动时后台下载。[聚合歌词](https://github.com/ZUENS2020/SideB-Official-Plugins#聚合歌词)等扩展可从市场安装，联网按插件和域名单独授权。 |

[下载 Windows 版](https://github.com/ZUENS2020/SideBStudio/releases/latest)　·　[构建与测试](docs/TESTS.md)　·　[发布流程](docs/RELEASE.md)

## 许可

本仓库的原创代码采用 [GNU AGPL v3.0 only](https://github.com/ZUENS2020/SideBStudio/blob/main/LICENSE)。第三方组件、素材及索引指向的外部项目保留各自许可。
