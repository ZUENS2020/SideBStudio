# 复现实录与日常播放采样

在 Windows 仓库根目录运行，需要 Python 3.11+、numpy、Pillow、psutil、pywin32、pycaw、FFmpeg 及 Windows 字体。所有演示媒体在 out/showcase 下生成。以下步骤会启动可见测试窗口，使用临时 Side B 数据目录。仅解压自己校验过的本项目发行包。

~~~powershell
python tools/showcase/fixtures.py
python tools/showcase/benchmark_track.py
python tools/showcase/session.py out/release-35c6a60
python tools/showcase/startup.py
python tools/showcase/record.py
python tools/showcase/measure.py side
~~~

第三条命令的参数为放有 Windows 主程序和插件 ZIP 的目录。界面坐标基于 0.6.5 与 100% 缩放。record.py 输出无声的 main.mp4 和 compact.mp4，录制窗口以外的画面不会进入视频。展示版用 loop.flac 后期配乐，延迟 1.5 秒，末段将小窗放在模糊的播放页截图上。录制为 30 fps，不能据此推断渲染帧率。

## 更新测试数据

确认 out/showcase/Side B.csv 中两个场景各有 20 条有效记录，将该文件和 startup.csv 分别复制到 docs/performance/samples.csv 与 docs/performance/startup.csv。运行 `python tools/showcase/report.py` 生成性能表和页头，核对首页数字、版本、测试环境及启动统计。

## 窗口尺寸回归检查

先生成上述测试曲库，在 Windows 100% 缩放、至少 1650 × 940 可用空间下运行 `python tools/showcase/resize_check.py <测试程序目录>`。目录需包含 SideB.exe、插件目录和对应清单。脚本只调整独立测试窗口，测量首页推荐区下沿的垂直步长，并在拖动左上边的等效窗口尺寸序列中检查右下边界与窗口按钮。测量的是程序客户区与窗口矩形，不含显示器或桌面合成延时。
