# Side B 0.5.0 构建与验证

记录日期为 2026 年 12 月 14 日。历史测试数据与 0.5 的程序和包格式不同，见[旧版本验收记录](history/TESTS-0.3.md)。

## 如何构建

使用 Rust 2024 工具链，本地验证使用 rustc 1.98.0，依赖以 Cargo.lock 为准。Python 打包器使用 3.11 以上版本。所有命令从仓库根目录执行。基础播放器单独构建时不需要 Python、Node、FFmpeg、VST3、SQLite 或脚本引擎。

```sh
cargo build --locked --release
cargo tree --locked -p side-b --edges normal
```

Windows x64 使用 Visual C++ x64 工具、Windows SDK 和 Python 3.14。可选脚本隔离测试还使用 Node。在 PowerShell 执行 `./tools/build.ps1` 完整构建并检查安装包。无需 Windows 原生脚本和效果器时使用 `./tools/build.ps1 -WithoutSandbox`。安装测试在临时目录运行两次，检查文件内容及升级备份。该测试不创建用户开始菜单快捷方式。

Linux 和 macOS 使用系统原生 Rust 工具链。Linux 编译需 pkg-config、ALSA 和 Fontconfig 开发包，桌面端需要对应运行库、字体、X11 或 Wayland。macOS 使用 Xcode Command Line Tools、系统 SQLite、Core Audio，生成的应用和 worker 仅使用本机临时签名。该包未经过 Apple 公证。

```sh
cargo test --workspace --release --locked
cargo build --workspace --release --bins --locked
python tools/package_tests.py
python tools/package.py
```

输出在 `dist/0.5.0`。可执行 `python tools/verify_release.py dist/0.5.0`，在不运行包内代码的情况下复核压缩包、脚本、原生程序和校验清单。基础版与插件分别归档，额外生成 SDK 和 SHA-256 清单。参数 `--source` 将当前 Git HEAD 写入源码包，须先提交需交付的修改。CI 见 [desktop.yml](../.github/workflows/desktop.yml)，包括 Windows、Linux、Apple 芯片与 Intel Mac，系统标签参照 [GitHub 托管运行器](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)。本地没有推送或触发远程运行。

## 自动化回归

带 `view-tests` 的程序用于测试，不作为发行二进制。隔离测试使用临时用户目录，音乐增删操作仅发生在测试夹具内。Windows 完整包先运行一次构建脚本生成可选运行时。若跳过可选运行时，给下面两个 Python 命令都追加 `--without-sandbox`。

```sh
cargo build --workspace --release --locked --bins --features view-tests
python tools/bundles.py --stage out/dev
python tools/package_tests.py --ui
```

- 在上一条测试命令追加 `--real "音乐目录" --ncm N`，用该目录的实际 NCM 数量替换 N。每个真实文件检查封面、初始解码和跳转。Windows 和 Linux 的测试音频设备需要可用，自动化测试音量为零。FFmpeg 和 ffprobe 在 PATH 中时生成额外格式夹具。
- Windows 可执行 `python tools/isolation.py`。VST3 测试 `python tools/fxcheck.py` 需要另行构建的增益测试模块 `out/gain/release/examples/gain.dll`。该模块不随用户包分发。
- 启动测量使用 `python tools/bench_core.py --stage out/dev --library "音乐目录" --count 5`，需安装 psutil。计时从启动进程到 Slint 的第一次完整快照，以及扫描完成后的快照。以 2.1 秒静置后的 USS 作为进程独占内存估算，不计系统共享库或另开的 Studio。
- 沉浸页测量使用 `python tools/listen_probe.py "已有的 library.sqlite" --stage out/dev --song "曲名片段" --mode ink --size 1280x960 --dest out/words`。源库以只读方式复制到临时目录，需包含至少两首可读歌曲。默认使用自拟歌词测试逐字、双语和间奏。可选模式为 `capture`、`voices`、`search`、`stress`、`perf` 与 `film`。搜索测试配合 `--real` 指定实际带歌词的曲目。录像需要 FFmpeg，输出为静音视频。

## 本机实测范围

- Windows x64 和 WSL Ubuntu 26.04 x86_64 分别通过 31 项工作区测试，以及额外的发行插件集成测试。Linux 窗口使用 Xvfb 和 PulseAudio 虚拟输出，没有连接真实 Linux 音箱。另用 Ubuntu 22.04 运行库打开首屏与路径输入框。Linux 发行文件按 glibc 2.35 重新链接。没有单独验证 Wayland 和系统门户的原生文件选择器。
- Apple 芯片和 Intel macOS 各执行 `cargo check --workspace --locked --all-targets`，对应目标为 `aarch64-apple-darwin` 和 `x86_64-apple-darwin`。这只验证条件编译、类型及依赖，不包含在 Mac 上的链接、图形、音频和安装测试。
- 两个实际运行环境中，用户音乐目录的 38 首歌曲都能读取封面、解码并定位。其中 33 首是 NCM。NCM 插件还会按清单忽略播放器安装目录的 resource 子目录。因此基础版扫描 9 项，启用 NCM 后为 38 项，其中 5 首是 MP3。每一首 NCM 的批量标题、艺人、专辑和时长都与逐个读取一致。插入一个损坏文件不会造成结果错位。
- WAV、FLAC、MP3、AAC/M4A、Vorbis/OGG、Opus、AIFF 和 WMA 夹具，包含中文、日文、长文件名、无标签及无封面。比较测试前后夹具哈希。切换转换器、歌词、译文、脚本引擎、Studio 和 NCM，覆盖了未启用、依赖缺失、卸载、更新、损坏、错误平台和文件路径越界。检查了域名授权、撤销及重装清空授权，未进行公网连通测试。
- 实际 Windows 窗口中选择过文件夹、批量安装、启用、滚动、点歌、定位、切换 Studio、按真实歌词搜索和返回。另从正式 ZIP 解出干净副本，使用自拟网易云格式逐字与译文 JSON 验证无封面歌曲的读入和返回。测试不向其他应用注入代码，未修改歌曲。
- 单独测试 Windows Python、Node、阻断本机回环请求、死循环超时和 AppContainer VST3 增益响应。VST3 只测了一个立体声增益实例，输入 0.4，经 0.5 增益输出约 0.2。

### 歌词高亮

按用户给出的句子检查七个时间位置和三档高亮权重。对比未调色的清晰字形透明度，要求每个像素的覆盖值不超出字形，未唱部分保持可见，预乘白色通道与 alpha 一致。另测断行、词内推进和合唱。截取 1280×960、1920×1080、2560×1440、3440×1440 和 3840×2160 实际渲染的六个时刻。逐字没有位移，笔画外无叠加光晕。前后文仍有柔焦，当前行不参与背景模糊。

### 性能记录

在同一台 Windows 电脑、同一目录使用优化构建的测试窗口。第一次读取使用空索引，未清空操作系统文件缓存。后续五次取中位数。所列内存是基础播放器的静置 USS。

| 已启用的扩展 | 首次读完 | 后续首帧 | 后续读完 | 独占内存 |
| --- | ---: | ---: | ---: | ---: |
| 无 | 213 ms | 175 ms | 196 ms | 6.96 MiB |
| NCM | 216 ms | 178 ms | 203 ms | 6.94 MiB |
| NCM、Studio、本地歌词、译文 | 318 ms | 232 ms | 254 ms | 6.89 MiB |

在这批文件上，逐首调用工作进程的 NCM 首轮合计约 2.88 秒，改为批量后合计 216 毫秒。静置一秒采样的 CPU 占用中位数低于测量分辨率。沉浸歌词测试窗口在 2560×1440 约每秒更新 58 次，在 3840×2160 约每秒 46 次。后者未达到稳定 60 次。采样包含逐字、滚动与背景，未测物理显示器的呈现帧率。
