# 一句歌词，为什么要画 120 次？

**Side B 的 2K 渲染优化实践 · 从 76.72 MiB 到 55.80 MiB**

**Windows x64 · v1.0.2 渲染方案 · 2026-12-17**

[实现源码](https://github.com/ZUENS2020/SideBStudio/tree/v1.0.2) · [实测报告](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/docs/performance/README.md) · [原始采样](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/docs/performance/samples.csv) · [复测步骤](#复测步骤)

一首歌唱到第二句，第一句向上移，逐渐变暗、变模糊，最后消失在窗口顶端。假设这段运动持续一秒，120 FPS 下我们要交付 120 个画面。可这一秒里，第一句的笔画变过几次？

这就是我们优化 Side B 时最有用的问题。Side B 是一个用 Rust 和 Slint 开发的桌面音乐播放器。我们希望保留动态背景、实时玻璃、双语歌词和原有转场，同时控制 Windows 上的内存占用。给文章留一道思考题：**把一张单通道灰度图换成四通道纹理，每个像素占用变成四倍，为什么总开销反而可能下降？**

> 读者可以按两条路线阅读。想复现实验，先读第 1、2、5 节。想迁移渲染方案，直接从第 3 节跟一行歌词走到 GPU，再读第 4 节的释放时序。
>
> 代码摘自 [v1.0.2 完整源码包](https://github.com/ZUENS2020/SideBStudio/releases/download/v1.0.2/SideB-v1.0.2-Source.zip)，对应提交 `379b29e`。每段代码都标注文件和行号。片段省略外围上下文，完整的歌词着色器已嵌在正文。

最有效的改动，是把**字形本身**和**字形每一帧的显示方式**分开。歌词滚动时，一句词的字形、排版和模糊轮廓通常保持不变。变化的是位置、亮度、清晰度和距屏幕边缘的距离。Side B 将三档清晰度的字形覆盖图留在 GPU 上，让渲染器按当前参数合成这一帧，省去大量重复绘制和上传。

在同一台机器的 2560 × 1440 双语歌词测试中，播放末 30 秒的进程树专用工作集中位数从 **76.72 MiB 降至 55.80 MiB**，约降 **27%**。稳定段渲染均值保持 **120 FPS**。这里对照的是两次开发构建，不能直接当成两个正式安装包的性能差异。

## 1. 先说清楚 56 MiB 指什么

测试机使用 Windows 11 Insider Preview 26340、i9-12900H、32 GB 内存和 RTX 3070 Ti Laptop。客户区为 2560 × 1440 物理像素，缩放 100%。在独立 Windows 桌面上用 12 首演示曲目播放，启用本地歌词与翻译插件。测试实例静音，动态背景、双语歌词和转场正常运行。

| 场景 | 专用工作集中位数 | 最高采样值 | 统计范围 |
|---|---:|---:|---|
| 首页播放 | 40.01 MiB | 44.08 MiB | 8 秒 |
| 展开并播放 | 55.99 MiB | 70.23 MiB | 完整 60 秒，含进入动画 |
| 稳定播放 | **55.80 MiB** | **58.26 MiB** | 上一行的最后 30 秒 |
| 返回首页 | 53.54 MiB | **73.92 MiB** | 10 秒，含转场加密采样 |

**任务管理器和内存分析工具可能显示不同的数。** 下表是同一段稳定播放的结果。比较时应固定指标和时间窗口。

| 指标 | 数值 | 如何理解 |
|---|---:|---|
| Windows 专用工作集 | 55.80 MiB | 中位数。按进程树汇总 `PrivateWorkingSetSize`，用于对照任务管理器默认内存列 |
| 总工作集 RSS | 127.61 MiB | 中位数。包含驻留的共享页，多个进程求和还可能重复统计 |
| 私有提交量 | 166.68 MiB | 中位数。进程申请并由系统承诺提供后备存储的私有内存，不要求全部驻留 |
| 专用显存 / 共享 GPU 内存 | 69.91 / 8.92 MiB | 均值。取自主进程 GPU 计数器，不能直接与专用工作集相加 |
| CPU / 最忙 GPU 引擎 | 1.14% / 0.23% | 均值。CPU 按整机逻辑处理器归一化，GPU 取每次采样中最忙的引擎 |

因此，**专用工作集低于 60 MiB 的目标在这组样本中达到，总工作集低于 100 MiB 的目标没有达到**。120 FPS 来自渲染器按秒记录的帧数，不能保证每一帧都在 8.33 毫秒内呈现。也没有可归因于播放器的独立功耗数据。

## 2. 怎样找到主要开销

首页、稳定播放和返回首页需要分开测。只看首页会遗漏歌词滚动时的上传成本，只看稳定播放又会遗漏两个页面暂时同时存在的开销。

定位时做了两个短实验。保留流动背景，暂时固定歌词时间，15 秒末的专用内存估算约 **53.8 MiB**。临时移除歌词后约 **50.4 MiB**。这两个数来自诊断脚本的末次 USS 采样，只用于定位。恢复滚动后内存随换行上升，于是重点检查字形生成、纹理上传和旧资源释放。最终验收恢复全部动效，统一读取 Windows EX2 计数器。

另一个线索是图层尺寸。一张 2560 × 1440 的 RGBA8 图像，像素数据就有 `2560 × 1440 × 4 ÷ 1024² = 14.0625 MiB`。如果几层只为小控件服务的透明图层都按全屏尺寸分配，成本很容易超过优化一整套小图标的收益。这是估算图层成本的方法，实际占用还取决于驱动、对齐和纹理复用。

### 各次改动带来了多少收益

以下数据从开发期间保留的 CSV 重新计算。统一取末 30 秒专用工作集中位数和显存均值。为方便横向比较，最后一列仅取每 200 毫秒一次的常规采样，后文验收另计短峰值。

| 本地实验 | 常态专用工作集 | 专用显存 | 共享 GPU 内存 | 返回峰值 |
|---|---:|---:|---:|---:|
| 早期构建 `ex2` | 76.72 | 106.17 | 22.63 | 88.45 |
| 复用字形纹理、分批回收 `mask2` | 55.72 | 70.76 | 9.05 | 74.11 |
| 上一行构建的同一时段复测 `cropControl` | 56.44 | 70.67 | 8.81 | 73.15 |
| 再裁掉空白、复用着色器、提前释放 `crop1` | 55.80 | 69.91 | 8.92 | 73.92 |

单位均为 MiB，四轮末段平均渲染帧率均为 120 FPS。主要收益出现在第二行。最后一轮相对同一时段的对照，返回后 10 秒的平均专用工作集从 59.11 降至 55.40 MiB，但返回瞬间的峰值略升。**更早释放资源能缩短高占用时间，却未必降低转场最重的那一帧。** 这些改动以组合方式测试，不能把整段差值归到某一个函数上。

## 3. 跟着一行歌词走到 GPU

```text
音频输出设备的播放位置
    └─ 播放时钟与帧调度
        ├─ 歌词工作线程 → 排版、可见行、字形覆盖数据
        ├─ 封面采样 → 调色板、低频色场、运动参数
        └─ Slint 界面 → 布局、交互、转场
                           ↓
             定制的 Skia 渲染器与 SkSL 着色器
                           ↓
                 OpenGL ES / ANGLE → GPU
```

### 3.1 歌词按行复用

1. **排版和动画分开。** 工作线程根据歌曲、列宽、字号和翻译状态准备排版。每帧计算行的位置与亮度，筛出可见行。连续的鼠标移动只保留最新位置，连续滚轮事件累加。已有两个任务在途时暂缓提交，避免旧帧排队。
2. **为每行保留三档覆盖率。** 覆盖率表示字形在像素上有多亮。CPU 生成清晰、轻度模糊、较强模糊三张灰度图。逐扫描行取三者非零范围的并集，保存左右边界和紧凑数据偏移。这样可以保留淡到接近透明的模糊外沿，也能还原右对齐译文的位置。
3. **只上传有效矩形。** 首次绘制时将三档覆盖率装入纹理的 R、G、B 通道。A 通道区分原文与译文。保留矩形相对原图的偏移，边界外采样透明黑，避免裁切后文字错位或边缘被拉长。
4. **让 GPU 处理帧间变化。** 着色器在相邻两档清晰度间插值，叠加行亮度、译文权重与视口上下渐隐。清晰度变化时复用纹理，参数不变时连着色器实例也复用。行离开可见集合后移除渲染器引用。
5. **保留专用绘制路径。** 逐字扫亮中的行、悬停底板和间奏点仍按各自的规则绘制。尺寸不匹配、GPU 上下文不可用或着色器创建失败时可以回退到 CPU 覆盖图。歌词空档保留上一句，已经完成的扫亮无需持续重画。

例如一句歌词从视口底部移向中心时，文字轮廓没有改变。渲染器更新位置、渐隐和模糊混合权重即可。原文和译文仍沿用各自的亮度，清晰的下一句也不会因为纹理裁剪而跳动。

#### 第一步 · 先算上传量

假设一行文字占 800 × 160 像素，动画持续 1 秒，期间每帧都需要不同的清晰度。为了只比较上传量，先忽略行对齐、驱动内部复制和最后的空白裁剪。

| 路径 | 一秒内上传的像素数据 | 结果 |
|---|---|---:|
| 每帧重建一张 A8 灰度图 | 800 × 160 × 1 × 120 | 14.65 MiB |
| 一次上传一张 RGBA8 纹理，之后只变参数 | 800 × 160 × 4 × 1 | 0.49 MiB |

这就回答了开头的问题。对于同样大小的矩形，单看像素上传量，第 4 次上传灰度图时两者持平，第 5 次开始复用有优势。**30 倍是这个算例的上传量比值，不能换算成整机内存节省倍数。** 如果某行一直静止，旧实现也可以复用灰度图，这笔账就完全不同。

#### 第二步 · 先判断这一行能不能复用

未悬停、无需逐字推进且存在有效字形的行，才会走下面的分支。注意它交给渲染器的两个对象：`ink` 是可共享的覆盖图，`style` 是当前帧的参数。这里的 `clone()` 复制 `Arc` 引用，像素仍由同一份数据持有。

[src/listen/painter.rs · L501–525](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/src/listen/painter.rs#L501-L525)

```rust
if !self.software
    && hover == 0.
    && !time_sensitive
    && let Some(ink) = glyphs.as_deref()
    && ink.extent > 0
{
    let style = lyrics::Style {
        width: cols,
        height: high - low,
        start: (low as i32 + pad as i32 - top) as usize,
        origin: low,
        viewport: height,
        opacity: key.opacity,
        blur: key.blur,
    };
    self.plates.remove(&i);
    layers.push(Tile {
        x: 0.,
        y: low as f32 / height as f32,
        w: cols as f32 / width as f32,
        h: (high - low) as f32 / height as f32,
        data: Plate::Shader(ink.clone(), style),
    });
    continue;
}
```

`start` 和 `origin` 为什么要分开？假设一行的顶部已有 18 像素移出窗口，屏幕上的第一行像素需要从纹理第 18 行读取，边缘渐隐却要从窗口第 0 行开始算。把两个坐标混用，歌词滑出屏幕时就会出现渐隐跟着文字一起移动的问题。

#### 第三步 · 模糊边缘也是有效像素

初看很容易把清晰字形的包围盒当作裁剪范围。放大看，模糊后的笔画会向外扩散。如果只按清晰图裁，变模糊时字的边缘会像被刀切过一样。这里逐行计算三张图的非零并集，保留半开区间 `[lo, hi)` 和紧凑数组里的起始偏移。

[src/listen/type.rs · L235–255](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/src/listen/type.rs#L235-L255)

```rust
let near = imageops::fast_blur(&sharp, (fs * 0.048).max(1.));
let far = imageops::fast_blur(&sharp, (fs * 0.083).max(1.6));
// Each scanline retains the union of the three masks, including
// the entire blur fringe. Offsets address packed data, while left
// and right stay in layout coordinates for bidi and timed words.
let mut used = 0;
let bounds: Vec<_> = sharp
    .as_raw()
    .chunks_exact(width)
    .zip(near.as_raw().chunks_exact(width))
    .zip(far.as_raw().chunks_exact(width))
    .map(|((a, b), c)| {
        let mut xs = (0..width).filter(|&x| a[x] | b[x] | c[x] != 0);
        let Some(lo) = xs.next() else {
            return (0, 0, used);
        };
        let hi = xs.next_back().unwrap_or(lo) + 1;
        let offset = used;
        used += hi - lo;
        (lo, hi, offset)
    })
```

举个例子，清晰图占第 4 到 7 列，轻模糊占第 3 到 8 列，重模糊占第 1 到 10 列。这一行最终保留 `[1, 11)`，共 10 个像素。空行不消耗像素存储，仍保留其纵坐标。这个细节对原文很短、译文很长或右对齐的歌词尤其重要。

CPU 数组可以每行不同宽，GPU 纹理需要矩形。因此上传时再算一次整块区域的最小外接矩形。下面是完整的打包函数。

[src/listen/type.rs · L376–404](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/src/listen/type.rs#L376-L404)

```rust
fn rgba(&self) -> Option<i_slint_renderer_skia::lyrics::Region> {
    // Include every nonzero blur sample. The GPU returns transparent
    // black outside this rectangle, including the leading space of RTL lines.
    let top = self.bounds.iter().position(|b| b.1 > 0)?;
    let bottom = self.bounds.iter().rposition(|b| b.1 > 0)? + 1;
    let x0 = self.bounds.iter().filter(|b| b.1 > 0).map(|b| b.0).min()?;
    let width = self.extent - x0;
    let height = bottom - top;
    let mut bytes = vec![0; width * height * 4];
    for (y, &(left, right, offset)) in self.bounds.iter().enumerate().take(bottom).skip(top) {
        for x in left..right {
            let i = offset + x - left;
            let k = ((y - top) * width + x - x0) * 4;
            bytes[k..k + 4].copy_from_slice(&[
                self.sharp[i],
                self.near[i],
                self.far[i],
                if y < self.body_h { 255 } else { 64 },
            ]);
        }
    }
    Some(i_slint_renderer_skia::lyrics::Region {
        left: x0,
        top,
        width,
        height,
        pixels: bytes,
    })
}
```

| 通道 | 数据 | 用法 |
|---|---|---|
| R | 清晰覆盖率 | 当前行的清晰笔画 |
| G | 轻模糊覆盖率 | 清晰到模糊的中间档 |
| B | 重模糊覆盖率 | 远离当前行时的模糊轮廓 |
| A | 正文区域 255、译文区域 64 | 着色器用它分辨两种亮度，64 并不表示译文只有 25% 亮度 |

#### 第四步 · 把遮罩当数据纹理读取

纹理首次创建后，采样器用平移矩阵还原刚刚裁掉的左、上边距。`Decal` 让矩形外的采样值为透明黑。`to_raw_shader` 让这四个通道按数据读取，避免把译文标记误当成普通图片的透明度去处理。

[vendor/i-slint-renderer-skia/lyrics.rs · L169–179](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/vendor/i-slint-renderer-skia/lyrics.rs#L169-L179)

```rust
self.texture = Some(gpu::images::texture_from_image(
    &mut ctx,
    &src,
    gpu::Mipmapped::No,
    gpu::Budgeted::No,
)?);
let decal = skia_safe::TileMode::Decal;
self.sampler =
    self.texture
        .as_ref()?
        .to_raw_shader((decal, decal), FilterMode::Nearest, &matrix);
```

这里有两层复用。先看更新一行时的判断，再看绘制时如何传入参数。

[vendor/i-slint-renderer-skia/lyrics.rs · L68–76](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/vendor/i-slint-renderer-skia/lyrics.rs#L68-L76)

```rust
if let Some(row) = rows.iter_mut().find(|r| Arc::ptr_eq(&masks, &r.masks)) {
    row.live = true;
    if row.style != style {
        row.cached = None;
        row.style = style;
        row.token = token();
    }
    return row.token.clone();
}
```

[vendor/i-slint-renderer-skia/lyrics.rs · L181–199](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/vendor/i-slint-renderer-skia/lyrics.rs#L181-L199)

```rust
if let Some(shader) = &self.cached {
    return Some(shader.clone());
}
let tex = self.sampler.clone()?;
let params = [
    s.start as f32,
    s.origin as f32,
    s.viewport as f32,
    s.opacity,
    (s.blur.clamp(0., 2.) * 256.).floor(),
];
self.cached = EFFECT.with(|fx| {
    fx.as_ref()?.make_shader(
        Data::new_copy(bytemuck::cast_slice(&params)),
        &[tex.into()],
        None,
    )
});
self.cached.clone()
```

- **覆盖图和样式都没变**，继续使用同一绘制标识和着色器实例。
- **只有样式改变**，丢弃绑定旧参数的实例，保留纹理和采样器。新建实例仍复用已编译的 `RuntimeEffect`。
- **排版或字形改变**，新覆盖图拥有新的对象身份，重新上传。退出可见集合时，渲染器在发布结束后移除不再使用的行。

#### 第五步 · 用一个像素读懂完整着色器

Rust 传入的前四个浮点数依次对应 `layoutInfo.xyzw`，最后一个是 `blur`。下面是完整的 SkSL 源文件。

[vendor/i-slint-renderer-skia/lyrics.sksl · L1–17](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/vendor/i-slint-renderer-skia/lyrics.sksl#L1-L17)

```glsl
uniform shader masks;
uniform float4 layoutInfo;
uniform float blur;
half4 main(float2 pos) {
    float4 texel = floor(float4(masks.eval(pos + float2(0, layoutInfo.x))) * 255.0 + 0.5);
    float y = layoutInfo.y + floor(pos.y);
    float d = min(y, layoutInfo.z - 1.0 - y);
    float p = clamp((d / layoutInfo.z - 0.037) / 0.135, 0.0, 1.0);
    float a = layoutInfo.w * (p * p * (3.0 - 2.0 * p));
    float gain = floor(a * (texel.a > 128.0 ? 1.0 : 0.68) * 256.0);
    float weight = min(256.0, blur);
    float value = texel.r * (256.0 - weight) + texel.g * weight;
    if (blur > 256.0) {
        value = texel.g * (512.0 - blur) + texel.b * (blur - 256.0);
    }
    return half4(floor(value * gain / 65536.0) / 255.0);
}
```

把一组数字代入代码会更直观。假设像素位于视口中间，渐隐系数和行不透明度都为 1，清晰图取值 200，轻模糊图取值 120，模糊参数为 0.25。

1. Rust 将模糊参数量化为 `floor(0.25 × 256) = 64`。
2. 着色器算出 `value = 200 × 192 + 120 × 64 = 46080`。
3. 对正文，`gain = 256`，最终覆盖率为 `floor(46080 × 256 / 65536) = 180`。
4. 对译文，`gain = floor(0.68 × 256) = 174`，最终覆盖率为 122。

两次按 256 缩放，对应最后的 65536。保留 CPU 参考实现的取整顺序，才能把新旧路径逐像素对照。另一个值得留意的地方是 `p * p * (3 - 2 * p)`。它让视口边缘的亮度平滑过渡，在 1440 像素高的歌词视口里，距最近边缘约 53 像素以内完全透明，约 248 像素后达到完整亮度。

### 3.2 背景、玻璃和封面分开处理

| 对象 | 做法 | 保留的效果 |
|---|---|---|
| 流动背景 | 从封面提取六色调色板和 12 × 12 采样网格，以运动参数驱动 128 × 80 低频色场 | 色彩跟随专辑、连续流动和换曲过渡。小尺寸仅用于柔和背景，文字和封面独立绘制 |
| 玻璃和透明图层 | 完全透明时跳过绘制，限制离屏合成范围，按实际绘制区域裁剪。需要读取背景的玻璃保留实时合成 | 控件仍能反映身后内容的变化，避免用一张静态截图替代折射 |
| 歌词列 | 共用同一条显隐动画曲线，直接给每行应用透明度 | 保留整列同步淡入淡出，减少整列离屏合成 |
| 封面 | 后台解码，按目标尺寸分档。新封面返回时检查当前曲目与尺寸，交叉淡化结束后释放旧图 | 连续缩放时减少重复解码，过期请求不会覆盖当前歌曲 |

#### 背景用多大，取决于它要表达什么

流动背景只负责大尺度色彩变化。每帧向着色器传入运动、过渡进度和六组颜色，再渲染到小尺寸中间表面。可以看到，`128 × 80` 只出现在这条色场路径里。若把文字也合进这个表面再放大，细笔画就保不住了。

[vendor/i-slint-renderer-skia/flow.rs · L114–131](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/vendor/i-slint-renderer-skia/flow.rs#L114-L131)

```rust
let mut params = [[0f32; 4]; 8];
params[0] = self.motion;
params[1][0] = self.fraction;
params[2..].copy_from_slice(&self.album.colors);
let shader = EFFECT.with(|effect| {
    effect.as_ref().ok()?.make_shader(
        Data::new_copy(bytemuck::cast_slice(&params)),
        &[self.album.art.clone().into()],
        None,
    )
})?;
let info = crate::image_info((128, 80), ColorType::RGBA8888, AlphaType::Opaque);
let mut target = canvas.new_surface(&info, None)?;
let mut paint = skia_safe::Paint::default();
paint
    .set_shader(shader)
    .set_blend_mode(skia_safe::BlendMode::Src);
target.canvas().draw_paint(&paint);
```

#### 给 Skia 一个边界提示，还要真的裁剪

一个常见误判是认为设置离屏层的边界就一定约束了它的绘制范围。这里先处理空边界，再用 `clip_rect` 限定绘制区域。向外留两个物理像素并取整，给小数坐标和边缘抗锯齿留出余量。

[vendor/i-slint-renderer-skia/itemrenderer.rs · L1178–1194](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/vendor/i-slint-renderer-skia/itemrenderer.rs#L1178-L1194)

```rust
// An invisible child can still have an animated opacity wrapper.
// Keep visiting it for dependency tracking, but never send an
// empty bounds hint to Skia: that can copy the whole framebuffer.
if bounds.is_empty() {
    self.apply_opacity(opacity);
    return RenderingResult::ContinueRenderingChildren;
}
// Skia may ignore the layer bounds hint. Limit the actual
// attachment to the painted subtree, including fractional fringe.
self.canvas.save();
if bounds.is_finite() {
    let padded = skia_safe::Rect::new(
        (bounds.left - 2.).floor(), (bounds.top - 2.).floor(),
        (bounds.right + 2.).ceil(), (bounds.bottom + 2.).ceil(),
    );
    self.canvas.clip_rect(padded, None, false);
}
```

这段逻辑位于透明度图层的访问函数中。空边界时仍继续访问子节点，以保留属性依赖。否则，一个当前不可见的控件可能在下一次淡入时错过更新。

### 3.3 只在需要时安排下一帧

播放动画由统一时钟调度。目标速率随显示器刷新率变化，最高 120 FPS。高刷新率屏幕使用绝对时间安排下一帧，避免简单地隔一个刷新周期画一次，导致 144 Hz 屏幕只能跑到 72 FPS。静止场景无需维持满速空转。

播放进度以音频输出位置为依据，动画在两次进度更新之间插值。测试中的 120 FPS 是动态播放页的目标。静止首页帧率较低是预期行为。本轮优化没有更改解码、重采样或输出音量。

帧率上限还需要一条迟到规则。每帧结束后再固定等待 8.33 ms，会把绘制时间也加进帧间隔。这里从上次截止时刻向前推算下一次，只有时间表偏离过大时才重置。

[src/cadence.rs · L17–35](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/src/cadence.rs#L17-L35)

```rust
#[derive(Default)]
struct Timeline {
    next: Option<Instant>,
}
impl Timeline {
    fn schedule(&mut self, now: Instant, period: Duration) -> Instant {
        let candidate = self
            .next
            .map(|deadline| deadline + period)
            .unwrap_or(now + period);
        // A late wake must not be followed by a near-simultaneous catch-up.
        let next = if candidate <= now + period / 4 || candidate > now + period * 2 {
            now + period
        } else {
            candidate
        };
        self.next = Some(next);
        next
    }
```

例如目标间隔为 8.33 ms，距离下一个截止时刻只剩 1 ms。此时已小于四分之一个周期，代码会从当前时间重新安排一帧。这样不会为了补回迟到的一帧，立刻连续提交两帧。

## 4. 为什么返回首页容易出现峰值

点击返回后，首页已开始恢复，播放页仍在向底栏收起。立刻销毁播放页会打断动画，长期保留整页又会增加驻留。当前实现把资源按用途分阶段释放。

| 相对返回操作的时间 | 行为 |
|---|---|
| 返回开始 | Windows 渲染器在页面切换处请求 DXGI 回收可释放的驱动临时资源 |
| 约 380 ms | 正常速度下，封面收回底栏的动画完成 |
| 约 630 ms | 再次确认当前页面，清理过渡图层和阴影缓存，申请重绘 |
| 约 720 ms | 再次确认已离开播放页且收起完成，释放歌词、色场、大封面、淡出图和阅读器状态 |
| 约 3.5 秒 | 后台请求 Windows 堆回收空闲资源，避免在动画中执行较重的整理 |

这些时间是触发条件，实际释放受后续绘制、对象引用和驱动调度影响。快速返回再展开时，定时器会检查当前页面，防止误删正在显示的资源。

另有两条独立的缓存策略。

- **Skia 缓存按物理像素设预算。** 计算式为 `clamp(像素数 × 10 字节 + 18 MiB, 32 MiB, 96 MiB)`。2K 时约 53.16 MiB。它约束 Skia 可缓存资源，不等于整个应用的内存上限。
- **按上传量触发驱动回收。** Windows 下累计上传约 2 MiB 歌词纹理后，若没有待执行的回收任务，约 850 ms 后再处理。窗口尺寸变化和图层退场会单独延后约 900 ms。这样能减少连续换行产生的暂存积累，同时避免每帧都调用 `Trim()`。

下面两段代码分别处理应用持有的对象和驱动临时资源。两者承担不同的释放责任。

[src/listen.rs · L365–378](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/src/listen.rs#L365-L378)

```rust
Timer::single_shot(Duration::from_millis(720), move || {
    if let Some(u) = weak
        .upgrade()
        .filter(|u| u.get_page() != 2 && u.get_expansion() < 0.001)
    {
        VIEW.with_borrow_mut(|v| *v = View::default());
        u.set_verses(slint::ModelRc::default());
        i_slint_renderer_skia::lyrics::clear();
        i_slint_renderer_skia::flow::clear();
        u.set_field(Image::default());
        u.set_large_art(Image::default());
        u.set_outgoing(Image::default());
    }
});
```

闭包使用弱引用，避免定时器延长窗口寿命。即使用户在第 500 ms 又点开播放页，`get_page() != 2` 也会阻止旧回调把新页面清空。

[vendor/i-slint-renderer-skia/lyrics.rs · L44–53](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/vendor/i-slint-renderer-skia/lyrics.rs#L44-L53)

```rust
#[cfg(windows)]
pub(crate) fn take_upload_batch() -> bool {
    UPLOADED.with(|bytes| {
        if bytes.get() < 2 * 1024 * 1024 {
            return false;
        }
        bytes.set(0);
        true
    })
}
```

[vendor/i-slint-renderer-skia/opengl_surface.rs · L214–225](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/vendor/i-slint-renderer-skia/opengl_surface.rs#L214-L225)

```rust
#[cfg(windows)]
if crate::lyrics::take_upload_batch() && self.trim_at.get().is_none() {
    self.trim_at.set(Some(now+std::time::Duration::from_millis(850)));
}
if self.trim_at.get().is_some_and(|t| now >= t) {
    self.trim_at.set(None);
    gr_context.perform_deferred_cleanup(std::time::Duration::from_millis(500), None);
    #[cfg(windows)]
    if let Some(device) = angle_device(&current_context.display()) {
        unsafe { device.Trim() };
    }
}
```

`take_upload_batch()` 只记录上传量是否跨过阈值，不能测出驱动实际还剩多少暂存。回收时机也依赖下一次绘制。移植到别的 GPU 或驱动时，应该重新测帧时间和峰值，尤其要检查回收后第一帧有没有卡顿。

## 5. 怎样验证画面和交互

- **像素校验。** 在带 `flow-validation` 的诊断构建中启用 `SIDEB_VERIFY_MASKS=1`。将 GPU 歌词覆盖图读回，逐像素与 CPU 参考输出对照。最后一次记录共 5,301 次绘制，最大通道误差为 0。覆盖范围限于这批歌词掩码，整窗合成、背景和显示器呈现需要分别验证。
- **性能验收。** 使用普通 Release 构建，关闭诊断读回。否则每帧的读回和对照会引入同步开销。
- **同一进程反复切换。** 三轮分别展开 18 秒、返回 7 秒。末 10 秒内存中位数依次为 56.17、56.74、56.81 MiB，常态最高 59.69 MiB，三次返回峰值最高 75.32 MiB。三轮数据不足以证明长时间运行绝无泄漏。

### 怎样检查 GPU 有没有悄悄改变画面

把同一行、同一时刻的样式交给两条路径。CPU 生成单通道参考图，GPU 绘制白色预乘覆盖图，因此四个通道都应等于参考值。对每个像素的四个通道取最大绝对误差，再对整行取最大值。哪怕只有一个像素错了 1，也能被记录下来。

[vendor/i-slint-renderer-skia/lyrics.rs · L116–125](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/vendor/i-slint-renderer-skia/lyrics.rs#L116-L125)

```rust
let mut pixels = vec![0u8; s.width * s.height * 4];
assert!(surface.read_pixels(&info, &mut pixels, s.width * 4, (0, 0)));
let reference = self.masks.coverage(s);
let diff = pixels
    .chunks_exact(4)
    .zip(&reference)
    .map(|(rgba, a)| rgba.iter().map(|v| v.abs_diff(*a)).max().unwrap())
    .max()
    .unwrap_or(0);
eprintln!("Mask pixels={} max={diff}", reference.len());
```

5,301 次读回合计比较了 875,403,236 个像素位置，包含重复帧。这个检查只能说明这批输入的覆盖图一致。它抓不到文字整体偏移、鼠标命中区错位或转场某一帧丢失，后几项还需要整窗录屏和交互检查。

### 为什么要在返回期间加密采样

如果两次采样间隔 200 ms，而旧页面和新页面只同时驻留 40 ms，普通采样可能刚好错过。测试脚本在两次进程树快照之间，复用已知 PID 列表读取专用工作集。

[tools/showcase/qhd.py · L218–225](https://github.com/ZUENS2020/SideBStudio/blob/379b29e95baef513a025912bb9c01a4016e5c9a2/tools/showcase/qhd.py#L218-L225)

```python
for i in range(1, seconds*5+1):
    deadline = start + i/5
    peak = 0
    # Reuse the last process list between full tree snapshots.
    while phase == "return" and time.perf_counter() < deadline:
        peak = max(peak, sum(private_working_set(pid) for pid in prev))
        time.sleep(min(.008, max(0, deadline-time.perf_counter())))
    time.sleep(max(0, deadline-time.perf_counter()))
```

这种采样仍有盲区。临时子进程可能在两次快照之间启动又退出，线程唤醒也会有调度误差。因此文中统一写“最高采样值”，避免把它当成内存硬上限。

### 不装播放器也能复算第 2 节

在分享包根目录运行 `python reproduce.py`，或把下面代码与 `data` 目录放在一起执行。数据只包含性能指标，四份 CSV 共 1,560 条采样。为让旧实验也能参与对比，最后一列统一读取常规采样值。验收新版返回峰值时仍使用 `interval_peak_MiB`。

```python
import csv
from decimal import Decimal as D, getcontext, ROUND_HALF_UP
getcontext().rounding = ROUND_HALF_UP
import statistics as st
from pathlib import Path

for run in ('ex2', 'mask2', 'cropControl', 'crop1'):
    with Path('data', run + '.csv').open(encoding='utf-8') as f:
        rows = list(csv.DictReader(f))
    play = [r for r in rows if r['phase'] == 'playing']
    back = [r for r in rows if r['phase'] == 'return']
    assert (len(play), len(back)) == (300, 50)
    steady = play[-150:]
    ws = st.median(D(r['private_ws_MiB']) for r in steady)
    gpu = st.mean(D(r['dedicated_MiB']) for r in steady)
    shared = st.mean(D(r['shared_MiB']) for r in steady)
    peak = max(D(r['private_ws_MiB']) for r in back)
    print(f'{run:12} {ws:6.2f} {gpu:6.2f} {shared:6.2f} {peak:6.2f}')
```

## 复测步骤

在 Windows 11 22H2 或更高版本上，按[测试环境说明](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/tools/showcase/README.md)准备 Python 依赖、FFmpeg、ANGLE 和测试插件。在仓库根目录生成演示曲库和独立的 `out/qhd/release` 目录后运行以下命令。每次测试使用新的输出目录。

```powershell
$run = Get-Date -Format 'yyyyMMdd-HHmmss'
python tools/showcase/qhd.py out/qhd/release "out/qhd/$run-play" --check-private
python tools/showcase/qhd.py out/qhd/release "out/qhd/$run-switch" --transitions
```

常规采样每 200 ms 一次。返回期间约每 8 ms 对已知进程额外采样，记录区间最大值。更短的尖峰仍可能漏采。主测试以末 30 秒专用工作集中位数低于 60 MiB、返回最高值低于 80 MiB、所有阶段低于 100 MiB、稳定段渲染均值至少 120 FPS 为通过条件。

| 输出 | 排查时先看什么 |
|---|---|
| `build.sha256` | 是否在对比同一个可执行文件 |
| `samples.csv` | 按 `phase` 分组。常态读 `private_ws_MiB`，返回峰值读 `interval_peak_MiB` |
| `frames.txt` | 确认 GPU 后端和稳定段帧率，分别检查进入与退出转场 |

正式版发布前的实测文件哈希为 `97cf4785d2a72d9cc8c83daae556fb458cf37538355fe2430c0a2dc8c1539a2a`。测试时工作区版本号仍为 1.0.0。最终发布的 v1.0.2 还包含版本号和更新器改动。以上结果来自本地性能构建，未对 GitHub 安装包重新跑同一组性能测试。配套分享包收录了四轮实验的性能采样与帧率记录。v1.0.2 仓库中公开的是最终性能构建的数据。

## 哪些经验值得带去下一个项目

拿一个正在做动画的控件，先写下三个问题。

1. **到底什么在变化？** 把布局、像素和每帧参数分开。颜色或位置改变时，先检查有没有重复生成同一份位图。
2. **谁还持有上一帧的资源？** 分开检查应用引用、渲染缓存和驱动暂存。记录进入、稳定和退出三个阶段，避免平均值掩盖转场峰值。
3. **怎样证明优化没有改变效果？** 能精确计算的部分用参考实现做像素对照。只有时间维度才能看出的抖动、延迟和跳帧，保留录屏与帧时间数据。

回到开头的问题：一秒可以有 120 个不同的画面，但其中一行歌词的字形，可能只需要生成一次。

## 源码索引

| 关注点 | v1.0.2 文件 |
|---|---|
| 帧率、时钟与唤醒 | [cadence.rs](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/src/cadence.rs) · [listen.rs](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/src/listen.rs) |
| 可见行、任务数量、缓存淘汰 | [painter.rs](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/src/listen/painter.rs) |
| 字形排版、三档覆盖图与扫描行压缩 | [type.rs](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/src/listen/type.rs) |
| 纹理生命周期、着色器和像素校验 | [lyrics.rs](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/vendor/i-slint-renderer-skia/lyrics.rs) · [lyrics.sksl](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/vendor/i-slint-renderer-skia/lyrics.sksl) |
| 背景色场、图层裁剪和玻璃 | [flow.rs](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/vendor/i-slint-renderer-skia/flow.rs) · [itemrenderer.rs](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/vendor/i-slint-renderer-skia/itemrenderer.rs) · [玻璃设计](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/docs/GLASS.md) |
| 页面退场和驱动回收 | [main.rs](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/src/main.rs) · [opengl_surface.rs](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/vendor/i-slint-renderer-skia/opengl_surface.rs) |
| 数据采集与验收条件 | [qhd.py](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/tools/showcase/qhd.py) · [report.py](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/tools/showcase/report.py) |

## 源码与许可

文中 Side B 原创代码按 [AGPL-3.0-only](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/LICENSE) 发布。定制渲染器包含 Slint 上游代码，原作者、许可和本地修改说明见 [SIDE-B.md](https://github.com/ZUENS2020/SideBStudio/blob/v1.0.2/vendor/i-slint-renderer-skia/SIDE-B.md) 与源码包内各文件头及许可文件。
