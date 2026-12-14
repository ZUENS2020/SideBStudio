# 0.1.0 开发预览 · 验收记录

2026-12-14，Windows x64，i9-12900H，Rust 1.98 MSVC。所有构建、测试和资料仅限本机。测试模式使用 SIDEB_HOME 指向单独的临时目录。未安装到系统，未切换壁纸。

## 原型与参考

对照两段用户录屏，重新抽取 5.98 秒帧。固定第三行，对齐标题、序号和封面位置，按输入方向计算旧条缩短与新条增长。透视投影用同一相机，封面与上平面共用坐标。CPU 光栅化 540 像素方图，鼠标停止后不继续计算。录屏帧不入发行包。
四个仓库按固定提交下载于 reference，文件数和校验见 sources.txt，重建用 python tools/references.py。设计参考包括 [D-CELL](https://whitelabel.unbeatablegame.com/press-kit)、[foobar2000 的组件与无缝播放](https://www.foobar2000.org/?page=Overview) 以及 [MusicBee 的影院界面讨论](https://getmusicbee.com/forum/index.php?topic=39780.0)。

## 已跑过

- cargo test --release --lib 共 6 项，含 EQ、搜索组合、歌单排序与改名、预览不改队列、透视投影、脚本校验。
- cargo run --release --bin verify，38/38 个文件读到封面并解码前 250 ms，跳至第 7 秒可继续取样。33 首 NCM、5 首 MP3。排除四个应用提示音。
- ffmpeg 正弦测试文件每种 12 秒，文件名含中文。AAC、AIFF、FLAC、M4A、MP3、OGG、Opus、WAV、WMA、WV 共 10 种通过相同采样和跳转检查。部分路径用 FFmpeg 子进程。原封装遇到 FLAC 不可定位和 M4A 初始化异常，换为直接实现 Symphonia MediaSource 后重测通过。
- cargo run --release --bin playcheck，默认设备，程序音量 0，验证进度、预览不中断、暂停、恢复、50% 跳转与切歌。未做主观听音评测。
- python tools/smoke.py 运行三次全应用回调测试，覆盖首屏、规则过滤、歌单、各页面、隐藏窗口播放、恢复、退出和数据库持久化。曾发现 Windows 关闭时线程析构崩溃，显式释放播放器和监视器后已通过。三轮后台主进程私有工作集 10.59、10.48、11.18 MiB。1 秒 CPU 采样读数均为 0，不能推断持续零开销。
- cargo run --release --bin soak 反复解码 399 首次，累计 86471.6 秒 PCM，耗时 96.77 秒。此项只覆盖快速解码。
- python tools/isolation.py 验证 JS、Python 基础输出、JS 无法连接本机测试监听器、死循环超时退出。Windows 会创建并清理临时 AppContainer。只测试了一个回环地址，不代表完整沙箱审计。
- VST3 测试使用 vst3 0.3.0 crate 的 gain 示例 DLL。tools/fxcheck.py 验证独立进程的输入输出，cargo run --release --bin extensions 验证脚本结果及播放链的 8192 个样本，0.4 × 0.5 得到 0.2。未捆绑该测试 DLL。
- 主程序 --snapshot 使用 Slint 自带渲染快照，检查选歌、曲库、播放、EQ、关于、歌单和透视。脚本回调测试不能替代物理键鼠、输入法及多显示器测试。

## 性能口径

tools/bench.py 使用相同 1 万条模拟元数据，两套 release 程序均创建 1120×690 逻辑像素窗口。Python 计时至事件循环写出就绪标记，排除首轮，统计剩余六轮。USS 是私有工作集估算，private 为私有提交量。GPUI 仅为选歌基准原型，未覆盖 Slint 全部页面、托盘和脚本。benchmark.csv 为第一轮原始值，Slint 响应中位数 170.6 ms，GPUI 825.2 ms。工作集约 9 与 21 MiB。以这些数据暂选 Slint，未完成视觉、帧时间等全部加权项。

## 待实现或待验收

- P1/P2 仍需真实冷启动、帧时间、显存、多屏 DPI 和物理键鼠测试。缺完整场景插画、精细转场及多款迷你播放器。
- P3/P4 待补非 NCM 私有格式适配、CUE、专辑墙、标签批改、去重和移动关联、FTS 与拼音、复杂歌单编辑与撤销、统计报告。现有智能搜索为简单的与或组合。当前预览采用路径对应的稳定数组索引。
- P5 待补桌面歌词、逐字及双语排版、独占模式、ReplayGain、更多 EQ、无缝与交叉淡化、自定义热键和开机启动。
- P6 当前脚本只支持手动执行、元数据输入及搜索和 EQ 输出，JS 依赖本机 Node。尚无联网授权代理、任意主题与页面扩展、第三方解码 SDK，未支持 VST3 原生编辑器、多效果器链和延迟补偿。音频处理存在同步等待，不能保证专业低延迟。
- P7 未做 8/24 小时实际连续运行、多设备热切换和完整安全审计。安装包只在独立目录验证，未签名。当前版本仅供本机试用。
