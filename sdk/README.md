# Side B 插件开发

[SDK、示例、调试和打包工具](https://github.com/ZUENS2020/SideB-SDK) · [官方插件源码和构建](https://github.com/ZUENS2020/SideB-Official-Plugins) · [市场索引](https://github.com/ZUENS2020/SideB-Plugins) · [预装清单](https://github.com/ZUENS2020/SideB-Essentials)

主程序只维护宿主、交互和权限。Windows x64 版首次启动时从远端 Essentials 获取本地歌词、双语译文和 JavaScript 引擎。NCM、FFmpeg、VST3 和联网歌词等可按需安装。

[插件系统架构](../docs/architecture/plugins/README.md) 说明能力声明、歌词选源与热重载。只接受 API 2 插件包。
