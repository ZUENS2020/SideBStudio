![Side B · 轻快的本地音乐播放器，Windows x64](docs/media/header.svg)

<p align="center">
  <a href="https://github.com/ZUENS2020/SideBStudio/releases/latest"><b>下载 Side B</b></a>　 ·　 <a href="docs/GUIDE.md">使用手册</a>　 ·　 <a href="docs/performance/README.md">性能实测</a>　 ·　 <a href="https://github.com/ZUENS2020/SideB-Plugins">插件市场</a>　 ·　 <a href="https://github.com/ZUENS2020/SideB-SDK">插件开发</a>　 ·　 <a href="CHANGELOG.md">更新记录</a>
</p>

# 从专辑封面，到流动的歌词

点一下底部播放栏，封面的色彩在背景里缓缓流动。双语歌词跟着音乐逐句滚动，展开队列就能查看接下来要听的歌。

[![Side B 实录，打开播放页、滚动双语歌词、展开和收起队列](docs/media/demo.webp)](docs/media/demo.webp)

*Side B 0.6.5 · Windows 实录 · After Hours 演示曲库*

## 浏览曲库，专心听歌

<p align="center">
  <a href="docs/media/library.png"><img src="docs/media/library.png" width="49%" alt="资料库首页，专辑封面与悬浮播放栏"></a>
  <a href="docs/media/playing.png"><img src="docs/media/playing.png" width="49%" alt="播放页，封面与双语歌词"></a>
</p>

在资料库里按专辑、艺人或文件夹找歌。进入播放页后，点任意一句歌词就能跳到对应位置。沉浸模式下，边角控件会在鼠标靠近时出现。

## 桌面上，只留一行歌词

<p align="center"><img src="docs/media/compact.png" width="540" alt="迷你窗中的封面、单行歌词和播放控制"></p>

点图钉让迷你窗置顶。两句之间保留上一句，有翻译时点「原 / 译」切换。

## 日常播放性能

| **0.86 秒** | **63.4 MiB** | **58.4 MiB** |
|:---:|:---:|:---:|
| 热启动至首页封面显示 | 双语歌词播放 · 独占内存 | 最小化播放 · 独占内存 |

播放双语歌词时，CPU 占用中位数为 **1.48%**，GPU 最忙引擎利用率中位数为 **2.68%**。

Windows 11 单机实测，预置 12 首歌。热启动取 7 次中位数，播放时每个场景采样 20 秒。内存按进程树独占驻留内存（USS）统计。[查看测试条件和原始数据 →](docs/performance/README.md)

## 把自己的音乐带进来

1. **添加文件夹**　点侧栏的「＋」，按目录浏览收藏，或在「全部歌曲」里一起搜索。移除集合会保留磁盘上的文件。
2. **整理歌单**　按住 Shift 连选多首，点「加入列表…」。也可以用智能列表、喜欢和最近播放找到常听的歌。
3. **按需扩展**　首次启动从 GitHub 后台下载[本地歌词、双语译文、JavaScript 引擎和 LRCLIB 同步歌词](https://github.com/ZUENS2020/SideB-Essentials)。其他格式和功能按需安装。联网歌词来源需单独授权。

| 平台 | 从 [Releases](https://github.com/ZUENS2020/SideBStudio/releases/latest) 选择 |
|---|---|
| Windows x64 | 安装版 `SideB-Setup-x64.exe` 或便携版 `SideB-Windows-x86_64.zip` |

[安装、升级与备份](docs/GUIDE.md)　·　[构建与测试](docs/TESTS.md)　·　[发布流程](docs/RELEASE.md)　·　[设计记录](docs/PLAN.md)

## 许可

本仓库的原创代码采用 [GNU AGPL v3.0 only](https://github.com/ZUENS2020/SideBStudio/blob/main/LICENSE)。第三方组件、素材及索引指向的外部项目保留各自许可。
