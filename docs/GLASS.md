# 播放栏材质与界面对照

## 参考画面

- 桌面布局以[Apple Music 的 macOS 27 手册](https://support.apple.com/zh-cn/guide/music/mus53b147b2f/1.7/mac/27)和[同页的 macOS Tahoe 26 版](https://support.apple.com/zh-cn/guide/music/mus53b147b2f/1.6/mac/26)为准。两个版本都有专辑、歌词和队列截图。[专辑页原图](https://ipcdn-web.apple.com/assets/v2/web/bbf94b20-67e0-40aa-941d-6d30f7e16ddd)中的浅色内容适合看选中行和底栏的间距。[播放页原图](https://ipcdn-web.apple.com/assets/v2/web/6a255771-721e-4764-a982-869a1b0d55bd)展示了彩色背景、右上角音量和右下角切换控件。[迷你播放器](https://support.apple.com/zh-cn/guide/music/mus71d7dcfce/1.6/mac/26)用于检查小窗口和收起状态。
- 材质取自 Apple 演示的观察。[深色底上的胶囊](https://developer.apple.com/videos/play/wwdc2025/219/?time=158)能分辨较亮的右上与左下弧面，[黄蓝背景](https://developer.apple.com/videos/play/wwdc2025/219/?time=163)能看清颜色在边缘的偏移。[单独显示高光](https://developer.apple.com/videos/play/wwdc2025/219/?time=664)与[交互演示](https://developer.apple.com/videos/play/wwdc2025/219/?time=725)有助于区分环境光和指针反馈。实际反射方向随环境而变。
- 看封面上的文字和按钮时，使用[视频里的 Clear 播放控件](https://developer.apple.com/videos/play/wwdc2025/219/?time=862)、[亮背景的处理](https://developer.apple.com/videos/play/wwdc2025/219/?time=877)和[材质指南](https://developer.apple.com/design/human-interface-guidelines/materials)。Side B 将这种处理用于彩色封面上方的控制栏。这里的渲染代码、光源和尺寸由项目自行确定。没有调用 Apple 的原生玻璃接口。

## 实现选择

播放条顶边的第二条白线有两个容易混淆的来源。白色底层让中央变浅。去掉描边与高光后仍然存在的亮条来自背景取样。旧的折射函数在边缘把同一行亮色间隙采了两遍。现在把向内的深度 `d` 映射到 `d + k·w·(1 − d/w)²`，其中 `w` 是折射范围，`k` 小于 0.5。深度沿法线单调增加，在边界内侧平滑接入原图。阴影限制在长条轮廓外，高光在弧面上逐渐增强，指针附近单独叠加一小段反射。按钮命中区保持原尺寸，图标围绕中心缩放。

- `src/controls.slint` 中的 `GlassPill` 与 `vendor/i-slint-renderer-skia/liquid.rs` 共用连续的边缘宽度参数。13 个逻辑像素对应列表，14 个对应封面。滚动到最后一排时，用封面底部与播放栏相交的高度驱动两者间的过渡。大步滚轮输入在 100 毫秒内平滑到目标。实际折射区随圆角收窄。播放页的小控件使用 11 个逻辑像素。
- 列表上的大播放栏稍微扩散底层细字，在纯色背景上保持中央颜色。前景只在图标和文字的遮罩内选择明暗。封面上统一使用浅色控件，对控制栏下面的像素按亮度压缩高光，同一像素的三个通道使用相同系数。压暗不参与阴影计算。过渡时只有一个采样层。扩散半径和高光压缩幅度随覆盖比例变化，控件使用背景明暗自适应的前景色。
- 小控件的中心直接采原图。边缘折射使用相邻像素插值，文字、线条和高光按设备像素绘制。高分辨率封面缩小时使用多级纹理过滤。背景流动的控制图单独插值，不会降低前景分辨率。
- 首页缓存推荐封面和最多两行最近添加的封面。缓存按物理像素限制尺寸，跨屏改变缩放时失效。玻璃与播放控件独立合成，滚动或悬停时重新采样。高窗口里最后一行标题完全离开播放条后，使用深色文字，省去逐字形读取背景的开销。
- 材质在本地绘制。渲染只处理当前窗口内的内容。指针不经过玻璃时不为高光请求重绘。无 Skia 背景通道时使用独立的高对比底栏。

## 检查方法

先按[构建与验证](TESTS.md)构建带 `view-tests` 的程序，再运行 `python tools/package_tests.py --ui --out out/material-check`。使用一个新的输出目录。系统缩放测试需使用相应的窗口像素尺寸。

1. `material/raw.png` 与 `material/lens.png` 使用相同的条纹、暗线和四块色板。上部检查弯折、重影和裁剪。下部直接放置两条生产版播放栏，分别验证中心底色、封面高光压缩和字形可读性。数值写入 `pill.txt`。`coverage.txt` 记录从 0 到 100% 覆盖率下同一浅色色板的 17 个亮度样本，检查从封面滚入空白区域时的跳变。指针靠近上边缘后的局部变化写入 `light.png` 和 `lens.txt`。
2. 最下方为正好贴着白色间隙的黑底播放条。`stripes.txt` 对比从上下两条边向内的亮度变化，`arcs.txt` 检查两对弧面的强光和次光。关闭高光后若亮条仍存在，应先排查采样坐标。
3. `hover/hover.csv` 记录真实播放图标在 71 次采样里的重心和墨色权重，包含中途离开、重新移入、停留与移出。比较重心、停稳状态和回位误差。
4. `folders`、`settings` 下是正常页面和折叠、选曲、右键、弹窗等状态。额外使用暗色及明亮专辑封面、长歌名和缩小窗口检查完整布局。
5. 只用软件后端测试时不对 GPU 光学效果作结论。测试版的颜色探针、性能记录和界面自动化均不打入发行程序。
