# Side B 0.6.1 构建与验证

记录于 2026 年 12 月 14 日。历史数据见 [0.5 验收记录](history/TESTS-0.5.md)。0.6 的主程序直接打开完整界面，以前测得的目录小播放器启动和内存数据不适用于此版本。

## 从源码构建

使用支持 Rust 2024 edition 和 Cargo.lock 的稳定工具链。Python 3.11 以上可打包，Windows 可选运行时构建使用 Python 3.14。这里的命令从仓库根目录执行。

```sh
cargo fmt --all --check
cargo test --workspace --release --locked
cargo build --workspace --release --bins --locked
python tools/package_tests.py
python tools/package.py
python tools/verify_release.py dist/0.6.1
```

- Windows x64 使用 Visual C++ 与 Windows SDK。完整构建请在 PowerShell 里用 `./tools/build.ps1`，会构建 Python、VST3 可选宿主，执行隔离测试并生成安装包。对应的 Node 测试使用 `C:\Program Files\nodejs\node.exe`。跳过可选宿主时用 `-WithoutSandbox`，单独执行 Python 打包与集成测试命令时给它们都加上 `--without-sandbox`。
- Linux x86_64 需要 pkg-config、ALSA 和 Fontconfig 开发库及可用的桌面和字体。自动化验证可在 Xvfb 内使用 `SLINT_BACKEND=winit-software` 和虚拟音频输出。发行版的 glibc 下限通过 `readelf --version-info` 逐文件检查。
- macOS 需要原生工具链和 Xcode Command Line Tools。打包脚本对插件工作进程和应用进行本机临时签名。持续集成配置见 [desktop.yml](../.github/workflows/desktop.yml)。本轮未向远程仓库推送或触发远程任务。
- `python tools/package.py --source` 额外用 `git archive HEAD` 创建源码包。应先提交源码。主程序、插件、SDK 和源代码独立归档，`SHA256SUMS.txt` 记录发行文件摘要。应用打包和解包检查均拒绝含有测试标记开关的二进制文件。程序目录中用户自己的 Data 不进发行包。

## 界面与插件回归

先构建测试程序，暂存后再运行集成测试。测试工具用自己的目录，读取已有曲库时复制 SQLite 快照。运行测试后要重新构建不带 `view-tests` 的正式程序。Windows 下先用上面的构建脚本准备可选运行时。

```sh
cargo build --workspace --bins --release --locked --features view-tests
python tools/bundles.py --stage out/dev
python tools/package_tests.py --ui --real "音乐目录" --ncm 33
python tools/bench_core.py --stage out/dev --library "音乐目录" --count 3
python tools/listen_probe.py "library.sqlite" --song "曲名片段" --stage out/dev --mode smooth --size 2560x1440 --dest out/nav
python tools/listen_probe.py "library.sqlite" --song "曲名片段" --stage out/dev --mode modes --dest out/preferences
```

实际目录和歌曲片段按本地资料库替换。`--ncm` 填写实际 NCM 数量。没有真实目录时运行 `python tools/package_tests.py --ui` 可使用自建夹具。启动、渲染探针和测帧回归需要 psutil。播放探针需要包含至少两首可读歌曲的数据库，默认使用原创测试时间轴。`--real` 使用原有歌词。`capture`、`ink`、`voices`、`flow`、`search`、`stress` 分别覆盖播放交互、逐字、对唱、流动、搜索和长队列。`modes` 在切换速度时比较实际背景像素和播放位置。`smooth` 记录交互到首次绘制及切页间隔。`perf` 测量播放状态。`film --gpu-preview` 在 Windows OpenGL 测试程序里对本窗口绘制结果采样，用 FFmpeg 生成 60 fps 静音预览，不截取其他窗口，不能用视频文件的帧率代表屏幕刷新率。

## 桌面测帧

在 MSVC x64 开发者终端编译独立测量工具。以下命令使用同一套屏幕、应用和音频设置。

```sh
cl /nologo /std:c++17 /O2 /EHsc /Fo:out\meter.obj /Fe:out\meter.exe tools\desktop_meter.cpp
python tools/test_meter.py
python tools/listen_probe.py "library.sqlite" --song "曲名片段" --stage out/dev --mode perf --long --size 1180x758 --desktop-meter out/meter.exe --dest out/window
python tools/listen_probe.py "library.sqlite" --song "曲名片段" --stage out/dev --mode perf --long --fullscreen --size 2560x1440 --desktop-meter out/meter.exe --dest out/full
```

测量时仅测试子窗口临时置顶。程序每帧在左上角一个背景纹素写入序号，Windows DXGI 采样器只读自有窗口的一个像素并记录 [LastPresentTime](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_2/ns-dxgi1_2-dxgi_outdupl_frame_info)、序号和合并计数。匹配连续起始序列后对照已生成的帧号计算 12 秒内的不同画面数，处理计数器回绕和窗口被遮挡。测量的是桌面合成输出，不能直接证明面板的每次扫描。采集也有额外开销。普通绘制回调、作为输入的歌词纹理更新和桌面实际不同画面数分开报告。

| 文件 | 内容 |
| --- | --- |
| `viewport.csv`、`refresh.csv` | 实际窗口像素尺寸和系统报告的刷新率 |
| `draws.csv`、`frames.csv` | 操作、渲染回调、每帧准备耗时 |
| `layers.csv` | 动态背景更新、歌词工作线程完成和返回耗时。静态字形可直接复用 |
| `tiles.csv`、`composed.csv` | 生成和采到的测试序号，只有显式桌面测帧才会产生 |

## 0.6.1 窗口与歌词

- 在 Windows 上测试左上角三色按钮、双击顶部、拖动边缘、关闭到托盘和唤回同一窗口。测试程序通过 `SIDEB_PROBE=chrome` 在窗口绘制完成后检查按钮颜色与位置，点击实际区域，依次经过普通窗口、迷你、普通窗口、最小化、恢复、最大化、迷你、回到最大化、回到原尺寸。在 100%、125%、150% 逻辑缩放下运行。540×146 迷你窗口第一枚按钮与封面左缘都距左侧约 16 个逻辑像素。macOS 保留系统标题栏，不执行自绘控件测试。
- 用同一首歌验证了 38 组日语和中文同步歌词。分别测试两份 LRC、单独使用 MP3 中的原始 SYLT、同目录有占位歌词，以及剔除混排标签的 MP3 副本。逐行比对上、下两行的文字和时间。该文件每行只有一个时间点。用逐字夹具另测换行时的高亮边界。实际歌曲和文字不写入源码包。
- 歌词来源插件负责选择不同语言的时间轴。译文插件依旧按时间对齐，未启用时只显示原文。多语言帧选择测试覆盖六种帧顺序、没有描述的语言标记、含斜杠的普通文本以及无歌词占位符。

## 0.6.0 本机基线

### Windows 2560×1440，200 Hz

使用同一首本地歌曲和测试时间轴，应用内音量为零。正式版和测试版共用渲染路径，实际测帧使用专门构建。下表为最后一轮的连续采样。桌面栏统计可区分的新画面，分母固定为 12 秒，合并采集没有补算为成功显示。

| 窗口 | 绘制回调/秒 | 桌面新画面/秒 | 画面数 | 间隔中位数 | P95 间隔 | 最长间隔 | 采集合并次数 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1180×758 | 198.8 | 194.2 | 2330 | 5.01 ms | 5.47 ms | 29.66 ms | 51 |
| 2560×1440 全屏 | 199.8 | 199.2 | 2391 | 4.98 ms | 8.07 ms | 11.55 ms | 0 |

- 流动背景在上述窗口分别更新 198.8 和 199.8 次/秒，单次耗时中位数约 0.45 ms。静态歌词不会重复制作纹理。全屏播放时主程序占整机 CPU 平均约 2.8%，窗口约 2.6%。暂停稳定后采样读数为零，只代表低于这段采样的精度。
- 更早的 12 秒测量中，普通窗口达到 180.6 次/秒，全屏达到 199.3 次/秒，带装饰边框的 2560×1440 大窗口曾降至 164.8 次/秒。受窗口遮挡而没有覆盖整个时段的采样不作为完整结果。图形负载与捕获开销会影响读数，实测没有始终锁定 200 帧。
- 另开 3840×2160 像素窗口，渲染回调 199.7 次/秒，连续逐字阶段歌词纹理更新 199.4 次/秒。只有窗口内部计时，未用实体 4K 屏测试。
- 2560×1440 切换测试中，首次进歌曲表到绘制完成约 37.8 ms，再次约 5.4 ms。滚动 199.9 次/秒，打开播放页首次响应 9.6 ms，转场期间 193.9 次/秒，重开 7.0 ms 和 181.3 次/秒。打开队列首帧 19.8 ms。1180×758 窗口进入播放页约 7.4 ms，重开 4.2 ms。这是渲染回调计时，短时窗口内计数会受定时抖动影响。
- 逐字高亮仅改动字形内部颜色。校验滚动与点选、歌词偏移、对唱、双语、暂停、静止背景时进度继续、四档速度、恢复偏好和长队列索引。用同一封面检查背景随时间变化、纯色封面亮度变化和减少动态效果。另检查了原生窗口截图和 17 秒、60 fps 的静音预览。

### 启动与占用

每组使用独立目录，首次载入后再启动三次取中位数。时间从进程创建到窗口完整快照、索引快照、首屏封面工作完成分别计量。没有清空系统文件缓存。内存在首屏封面完成 0.6 秒后读取，为主进程独占内存估算值，未累计共享库、显存和独立工作进程。

| 启用功能 | 首次启动首张快照 | 热启动首张快照 | 热启动索引 | 热启动首屏封面 | 空闲 USS |
| --- | ---: | ---: | ---: | ---: | ---: |
| 无 | 758 ms | 766 ms | 778 ms | 829 ms | 66.4 MiB |
| NCM | 590 ms | 647 ms | 660 ms | 1076 ms | 81.3 MiB |
| NCM、本地歌词、译文 | 589 ms | 777 ms | 787 ms | 1216 ms | 78.5 MiB |

三组空闲 CPU 的一秒采样中位数均低于采样精度。启动速度随驱动和系统负载变动，短样本不用于比较各插件的边际开销。

### 功能覆盖

- Windows 和 Linux 各通过 38 项单元测试。另用实际插件包验证了分发目录、启用和停用、依赖、脚本、目录监听、一次性旧配置导入、无插件完整界面、界面扩展的四个位置、10 万项曲库末页及搜索。Linux 使用 WSL、Xvfb、软件渲染与 PulseAudio 空输出，系统设置总线不可用的警告未影响操作流程。未测试实体 Linux 显卡或 Wayland。
- 两个平台均读取了 38 首实际音乐，其中 33 首 NCM。逐个测试初始解码、跳转和封面，并对比批量读取结果及坏文件处理。自制夹具覆盖 WAV、FLAC、MP3、AAC/M4A、Vorbis/OGG、Opus、AIFF、WMA、中文、日文、长文件名、无封面和无标签。测试前后校验夹具内容。`playcheck` 以零增益输出到 Windows 设备，检查浏览不切歌、暂停、继续、跳转与下一首。`soak` 在 132 秒内累计解码 86471.6 秒 PCM，覆盖 399 个文件播放轮次。这是加速解码，未进行整天的设备播放。
- Windows AppContainer 验证 Python、Node、禁止回环访问和超时。`tools/fxcheck.py` 与 `extensions` 使用本地另行构建的立体声增益模块，8192 个输入 0.4 的采样在 0.5 增益下输出约 0.2。未穷举第三方音效器。
- 本地时间轴和译文、网易云 JSON 导出、独立目录、权限拒绝与撤销、缓存、切歌废弃旧请求和本地优先均有回归。`python tools/provider_probe.py` 验证默认拒绝。另以 `--online` 仅提交 [LRCLIB 公开示例](https://lrclib.net/docs.txt)，收到 43 行带时间轴的结果。没有上传本地曲库，正式用户目录没有赋予该权限。
- macOS 的 `aarch64-apple-darwin` 和 `x86_64-apple-darwin` 做了跨目标编译检查，没有真实 Mac 运行、音频、签名或公证结论。

## 发行与升级复验

```sh
python tools/verify_release.py dist/0.6.1
python tools/archive_probe.py dist/0.6.1 --library "音乐目录" --ncm 33
```

后一条命令仅对自己构建且可信的 Windows 或 Linux 发行包执行，解压至临时目录，分别用空插件和只启用 NCM 的配置启动正式程序。在设置测帧变量和测试参数的情况下，检查没有测试标记文件并验证首页、歌曲、播放页与迷你窗口快照。安装器另在临时目录验证首次安装、覆盖和备份，不写入真实开始菜单。

旧版 Windows 便携用户可以退出旧播放器后，用以下命令把 0.5 或 0.6.0 的 SQLite 资料库复制到**还没有 Data 的新版目录**。新目录需有本次构建的程序、清单、便携标记和解压的 Plugins 目录。

```sh
cargo run --release --locked --example upgrade_portable -- dist/0.6.0/Windows dist/0.6.1/Windows
```

工具只读旧库，复制歌曲、会话、偏好、队列和歌单。在新目录内按原状态重新安装可识别的本地包，跳过旧界面、未知扩展、变化的第三方脚本、在线来源和授权。已有目标资料库时拒绝覆盖。
