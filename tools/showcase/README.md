# 复现 2K 播放测试

在 Windows 仓库根目录运行，需 Python 3.11+、numpy、Pillow、psutil、pywin32、pycaw、FFmpeg 及 Windows 字体。请先安装 1.0.0 以提供 ANGLE 运行库。以下流程创建独立 Win32 桌面，不会切换当前桌面。使用演示曲库和临时配置，不操作真实曲库。

~~~powershell
python tools/showcase/fixtures.py
New-Item -ItemType Directory -Path out/qhd/release/Plugins -Force | Out-Null
cargo build --release --locked --bin side-b
Copy-Item -LiteralPath target/release/side-b.exe -Destination out/qhd/release/SideB.exe
Copy-Item -LiteralPath "$env:LOCALAPPDATA/Programs/SideB/libEGL.dll","$env:LOCALAPPDATA/Programs/SideB/libGLESv2.dll" -Destination out/qhd/release
python -c "import sys,pathlib; sys.path.insert(0,'tools'); import essentials; essentials.materialize('windows-x86_64', pathlib.Path('out/qhd/release'))"
python tools/showcase/qhd.py out/qhd/release out/qhd/results
~~~

Windows 11 22H2 及以上可使用 `--check-private` 核对任务管理器默认内存口径。脚本从 [PROCESS_MEMORY_COUNTERS_EX2](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex2) 读取进程树的 PrivateWorkingSetSize，写入 `private_ws_MiB`。三个阶段都应低于 100 MiB，播放后 30 秒中位数须低于 60 MiB，末段平均至少 120 FPS。返回首页时在常规采样之间约每 8 毫秒读取一次已知进程的专用工作集，区间峰值记入 `interval_peak_MiB`，要求低于 80 MiB。总工作集另记在 `rss_MiB`。

要单独测试连续切换，使用 `--transitions`，不要同时指定其他验收选项。测试先在首页播放 8 秒，随后在同一进程重复三次展开播放 18 秒、返回首页 7 秒的操作。检查每次播放末尾 10 个每秒渲染帧数的均值及所有阶段的 Windows 专用工作集。每轮使用不同的输出目录，避免覆盖原始记录。

在测试命令末尾追加 `--check` 可执行严格验收。脚本检查三段共 390 次采样，任一次进程树私有工作集达到 80 MiB，或播放最后 30 个每秒渲染帧数的均值低于 120，都会以非零状态退出。每 200 毫秒采样一次，仍可能漏掉更短的峰值。对照 build.sha256 可以确认测试用的可执行文件。

qhd.py 仅适用于已经校验的程序和插件目录。用 2560 × 1440 客户区和默认的 120 FPS 上限，依次测首页、动态播放、返回首页。确认 frames.txt 报告 Skia OpenGL，核对播放段帧率与时间，检查 samples.csv 的阶段和行数。数据代表隔离桌面渲染，不能直接推断显示器呈现帧率。

## 更新测试数据

把本轮的 samples.csv 和 frames.txt 放入 docs/performance，运行 python tools/showcase/report.py。同步调整 README 的版本号、测试日期和机器信息。脚本会保留完整的转场记录，并单独汇总播放段最后 30 秒。旧版 startup.py 和 measure.py 不用于这份报告。

## 实录素材

README 的动图取自 0.6.5 的 After Hours 演示。record.py 会启动可见窗口，坐标按当时的 100% 缩放布局编写。原始 main.mp4 中 2.85 至 7.55 秒是播放页展开，6.00 至 10.55 秒是歌词同步，10.55 至 15.25 秒是队列切换。网页动画按 24 FPS 编码，仅用于预览。

## 窗口尺寸回归检查

先生成上述测试曲库，在 Windows 100% 缩放、至少 1650 × 940 可用空间下运行 `python tools/showcase/resize_check.py <测试程序目录>`。目录需包含 SideB.exe、插件目录和对应清单。脚本只调整独立测试窗口，测量首页推荐区下沿的垂直步长，并在拖动左上边的等效窗口尺寸序列中检查右下边界与窗口按钮。测量的是程序客户区与窗口矩形，不含显示器或桌面合成延时。
