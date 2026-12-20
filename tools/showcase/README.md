# 复测与录屏 · Side B 2.2.0

[播放性能](../../docs/performance/README.md)　·　[原始数据](../../docs/performance/v2.2.0/)　·　[演示曲库生成器](fixtures.py)

在 Windows 11 22H2 或更高版本的仓库根目录打开 PowerShell。需要 Python 3.11+、FFmpeg（含 libx264rgb、libwebp_anim）、系统字体和可用的音频输出设备。以下命令在项目目录下创建临时测试环境。再次运行请换一个空输出目录。

## 准备发布包

~~~powershell
python -m pip install numpy Pillow psutil pywin32 pycaw
python tools/showcase/fixtures.py
$root = 'out/showcase/2.2.0'
$zip = 'out/showcase/SideB-v2.2.0-Windows-x86_64.zip'
curl.exe -fL 'https://github.com/ZUENS2020/SideBStudio/releases/download/v2.2.0/SideB-v2.2.0-Windows-x86_64.zip' -o $zip
python tools/showcase/prepare.py $zip $root
$stage = "$root/release"
$declarative = "$root/extras"
~~~

[prepare.py](prepare.py) 校验正式版 ZIP，只提取程序、图形库、便携标记与签名目录。三款基础插件按[锁定清单](../essentials.lock.json)准备，四款声明式扩展取自同一版市场索引的固定提交。所有包都校验 SHA-256。需要给本地开发构建补齐图形库时，可将 `$stage/libEGL.dll` 和 `$stage/libGLESv2.dll` 复制到程序旁。

## 播放与启动

下面的命令在独立的 Win32 桌面运行。每次使用临时 `SIDEB_HOME`，预建 12 首歌曲的资料库，关闭测试窗口的全局快捷键。测试工具只将演示进程的音量设为零，保持实际解码和输出。录屏、编译和性能采集应分开运行。

~~~powershell
$raw = "$root/results"
$checks = @('--check-private', '--verify-audio', '--fps-tolerance', '2')
foreach ($i in 1..3) {
    python tools/showcase/qhd.py $stage "$raw/default-$i" @checks
    if ($LASTEXITCODE) { throw "第 $i 轮需要检查日志" }
}
python tools/showcase/qhd.py $stage "$raw/transitions" --transitions --verify-audio --fps-tolerance 2
python tools/showcase/qhd.py $stage "$raw/extensions" --extras $declarative @checks
python tools/showcase/startup.py $stage $declarative "$raw/startup"
~~~

- `qhd.py` 强制核对客户区尺寸和 ANGLE。首页开始播放 8 秒，展开播放页 60 秒，再返回 10 秒。`--transitions` 改为连续三轮展开 18 秒、返回 7 秒。
- `--verify-audio` 在各阶段结束时检查测试进程的音频会话。日志出现输出中断或会话不活跃时需要重新采集。独立桌面没有资源管理器任务栏，可能记录 `Taskbar controls` 提示。
- `--check-private` 核对 Windows 私有工作集，要求常规采样小于 100 MiB、播放末尾 30 秒中位数小于 60 MiB、返回峰值小于 80 MiB。`--fps-tolerance 2` 允许稳定段均值比 120 低 2 FPS，渲染上限和输出数据保持原值。
- `startup.py` 按无插件、三个基础插件、七个插件分别预热一次。之后每组运行 12 次，轮换启动顺序，检查已安装清单和子进程，在 `runs.csv` 中保留预热记录。

## 封面墙

封面墙以同一版本的源码编译测试程序，使用上面准备的演示曲库。普通播放、启动、切页和封面墙的内存测试都使用未经修改的正式包。测试程序的客户区为 2560 × 1440，使用正式包提供的图形库，采样和录屏分开运行。

~~~powershell
cargo build --release --locked --bin side-b --features view-tests
$views = 'target/release/side-b.exe'
Copy-Item "$stage/libEGL.dll","$stage/libGLESv2.dll" -Destination 'target/release'
foreach ($i in 1..3) {
    python tools/showcase/qhd.py $stage "$raw/wall/$i/playback" --wall --verify-audio
    if ($LASTEXITCODE) { throw "第 $i 轮封面墙内存测试失败" }
    python tools/isolated.py tools/showcase/wall.py $views --stage $stage --out "$raw/wall/$i" --modes pan zoom
    if ($LASTEXITCODE) { throw "第 $i 轮封面墙测试失败" }
}
(Get-FileHash $views).Hash.ToLowerInvariant() | Set-Content -Encoding ascii "$raw/wall/build.sha256"
python tools/isolated.py tools/showcase/wall.py $views --stage $stage --out "$root/wall" --modes hover film
~~~

每轮用正式包播放并切换主页和封面墙，核对窗口标题栏的命中区域与音频会话。另用测试构建记录普通拖动、快速缩小、密集拖动和三次放大。报告取连续滚动六格时指针下封面的就绪时间，逐帧记录在各目录的 `draws.csv`。完整的操作与大曲库测试见[封面墙验收](../../docs/TESTS.md#主页封面墙)。

## 截图与动效

录屏需要 Windows 合成真实窗口，在普通桌面运行。脚本将临时播放器放在底层，使用 `PrintWindow` 单独捕获客户区。控制坐标对应 2.2.0 在 100% 缩放下的界面，市场列表顺序变化时需核对所选插件。`extensions` 只切换临时目录里的夜色插件。

~~~powershell
$shots = "$root/captures"
python tools/showcase/record.py $stage $shots player
python tools/showcase/record.py $stage $shots market
python tools/showcase/record.py $stage $shots extensions --extras $declarative
~~~

先查看生成的 PNG 与 MKV，确认画面中只有演示内容。以下命令会覆盖首页引用的图片。横幅用本机 Chrome 无头渲染 [banner.html](banner.html)，播放页取自实机截图。桌面与手机各用一份横幅。FFmpeg 只在横幅的窗口区域内合成实机录屏，保留 30 FPS 采集时序。切歌和主题演示使用 896 × 560 循环 WebP。封面墙演示从 60 帧录屏中抽取每秒 24 帧，在返回主页前结束循环。启用「减少动态效果」时显示静态截图。

~~~powershell
python -m pip install playwright
python tools/showcase/media.py $shots --wall "$root/wall"
~~~

## 复算仓库里的数据

在根目录执行 `python tools/showcase/report.py`，脚本仅使用标准库。程序会核对已提交记录中的可执行文件摘要、阶段长度、音频状态和启动轮次，更新性能报告中的表格，并为 README 生成两种尺寸的 SVG。图中三条线分别取自基础配置三轮完整记录的 `private_ws_MiB` 列，按每秒 5 个样本绘制。发布新数据时需要同步更新版本目录、包摘要和测试环境说明。

## 比较两个播放栏布局

`qhd.py` 默认按 2.2 的播放栏点击。运行旧版时加上 `--layout 2.0.9`，以免点错控件。可使用 `--extras` 指定仅含纯声明 `.sbp` 文件的目录，测试附加界面扩展。两次测试必须使用同一份演示曲库和相同的基础包。

要看原生重绘间隔，以 `--features view-tests` 分别构建两个版本，并把 ANGLE DLL 放到各自的可执行文件旁。下面的命令在独立桌面交替测量两轮。输出目录须为新目录。

~~~powershell
python tools/isolated.py tools/showcase/cadence.py $baseViews $views --stage $stage --output out/qhd/cadence --extras $declarative --runs 2
~~~

每轮使用播放中间的 12 秒，统计 UI 线程相邻绘制完成回调间隔。该测试与普通构建的内存和帧率检查分开记录。

## 普通窗口启动

将普通构建以相同的 SideB.exe 文件名放到两个独立目录。运行库和签名基础插件须逐字节一致。使用全新输出目录。

~~~powershell
python tools/showcase/native_launch.py $baseStage $stage out/qhd/startup --runs 20
~~~

各预热一次，交替先后次序。每次启动重新写入相同的 12 首资料库。仅复用同一构建的着色器缓存。保留普通窗口、托盘和目录监听，避免注册系统快捷键。分别记录创建进程、窗口可见、收到首条 WM_NULL 响应及调整到 2560 × 1440 后下一次响应的时间。窗口可见性按约 8 毫秒轮询。专用工作集在调整窗口后 1.5 秒采集。工具输出程序哈希与逐轮 CSV，首帧图像需另用带 view-tests 的构建验证。

## 播放中更换扩展

准备已解压的本地扩展示例，其中包含开发版的 `night-mode.sbp`。用普通版测试播放器重新读取依赖、更新命令和保存播放位置。

~~~powershell
python tools/showcase/reload.py out/qhd/release "$declarative/night-mode.sbp" out/qhd/reload.json
~~~

脚本在独立桌面播放第一首演示曲。只有依赖可用时，单击主页的测试按钮才会切换播放顺序。它依次检查初始、停用、恢复、版本不符、版本恢复、冲突和解除冲突。每次读取临时曲库保存的队列和播放模式，最后暂停并核对进度与经过时间。此检查能发现切歌和进度重置，不测量音频缓冲区。
