use image::{GrayImage, imageops};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontWeight, Layout, LayoutContext,
    LineHeight, OverflowWrap, PositionedLayoutItem, StyleProperty,
};
use side_b::lyrics::Cue;
use std::borrow::Cow;
use swash::{
    FontRef,
    scale::{Render, ScaleContext, Source},
    zeno::Format,
};

pub struct Typesetter {
    fonts: FontContext,
    layout: LayoutContext<()>,
    scale: ScaleContext,
}

#[derive(Clone, Copy)]
pub struct Metrics {
    pub height: f32,
    pub main: f32,
    pub center: f32,
}

struct Segment {
    // Ownership of whitespace and overhang differs from the distance travelled
    // by the highlight. A short final word must not sweep the whole column.
    word: usize,
    left: f32,
    advance: f32,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
    t: f32,
    end: f32,
    rtl: bool,
}
pub struct Ink {
    sharp: Vec<u8>,
    near: Vec<u8>,
    far: Vec<u8>,
    words: Vec<Segment>,
    bounds: Vec<(usize, usize, usize)>,
    pub extent: usize,
    margin: i32,
    body_h: usize,
}
impl Typesetter {
    pub fn new() -> Self {
        Self {
            fonts: FontContext::new(),
            layout: LayoutContext::new(),
            scale: ScaleContext::new(),
        }
    }
    fn shape(&mut self, text: &str, w: f32, fs: f32, right: bool, secondary: bool) -> Layout<()> {
        let mut b = self.layout.ranged_builder(&mut self.fonts, text, 1., false);
        b.push_default(StyleProperty::FontFamily(FontFamily::Source(
            Cow::Borrowed("Segoe UI, PingFang SC, Microsoft YaHei UI, Noto Sans CJK SC, Yu Gothic UI, Noto Sans, sans-serif"),
        )));
        b.push_default(StyleProperty::FontWeight(FontWeight::new(if secondary {
            600.
        } else {
            700.
        })));
        b.push_default(StyleProperty::FontSize(fs));
        b.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(
            1.21,
        )));
        b.push_default(StyleProperty::LetterSpacing(-fs * 0.032));
        b.push_default(StyleProperty::OverflowWrap(OverflowWrap::Anywhere));
        let mut layout = b.build(text);
        layout.break_all_lines(Some(w));
        // Keep a trailing kana or short word with its neighbours. Reflow
        // already-shaped clusters, so karaoke byte ranges and sizes survive.
        // Leave explicit lines and end-aligned duet voices anchored as written.
        if !right
            && !layout.is_rtl()
            && (2..=3).contains(&layout.len())
            && !text.contains(['\r', '\n'])
            && layout
                .lines()
                .next_back()
                .is_some_and(|line| line.metrics().advance < w * 0.32)
        {
            let n = layout.len();
            let total: f32 = layout.lines().map(|l| l.metrics().advance).sum();
            let balanced = (total / n as f32 + fs * 0.72).min(w);
            layout.break_all_lines(Some(balanced));
            if layout.len() != n {
                layout.break_all_lines(Some(w));
            }
        }
        layout.align(
            if right {
                Alignment::Right
            } else {
                Alignment::Start
            },
            AlignmentOptions::default(),
        );
        layout
    }
    pub fn measure(&mut self, cues: &[Cue], w: f32, fs: f32, bilingual: bool) -> Vec<Metrics> {
        let mut top = 0.;
        let mut shapes = 0u64;
        let layout = cues
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if c.dots {
                    // Interludes use the existing gap. Only the live one expands.
                    return Metrics {
                        main: 0.,
                        height: fs * 0.61,
                        center: (top - fs * 0.415).max(0.),
                    };
                }
                let fs = if c.backing { fs * 0.72 } else { fs };
                shapes += 1;
                let body = self
                    .shape(&c.text, w, fs, c.right, false)
                    .height()
                    .min(fs * 24.);
                let sub = if bilingual && !c.secondary.is_empty() {
                    shapes += 1;
                    self.shape(&c.secondary, w, fs * 0.60, c.right, true)
                        .height()
                        .min(fs * 12.)
                        + fs * 0.16
                } else {
                    0.
                };
                let height = body + sub;
                let m = Metrics {
                    main: body,
                    height,
                    center: top + height / 2.,
                };
                top += height
                    + fs * if cues.get(i + 1).is_some_and(|next| next.backing) {
                        0.28
                    } else {
                        0.83
                    };
                m
            })
            .collect();
        // Parley ages the source cache once per ranged_builder. Keep sources
        // touched by this layout, releasing stale fallback fonts from prior songs.
        self.fonts
            .source_cache
            .prune(shapes.saturating_add(1), false);
        layout
    }
    pub fn ink(&mut self, c: &Cue, m: Metrics, width: usize, pad: usize, fs: f32) -> Ink {
        let w = (width - 2 * pad) as f32;
        let fs = if c.backing { fs * 0.72 } else { fs };
        let mut sharp = GrayImage::new(width as u32, m.height.ceil() as u32 + 2 * pad as u32);
        let mut words = Vec::new();
        let main = self.shape(&c.text, w, fs, c.right, false);
        let pad = pad as f32;
        // A glyph can descend past the nominal line box. Keep those pixels
        // in the same sweep as the rest of the glyph, even at fractional sizes.
        let mut edges = Vec::new();
        let mut body_h = (m.main + pad).round() as usize;
        self.draw_layout(&main, &mut sharp, pad, pad, |bottom| {
            body_h = body_h.max(bottom);
            if !c.words.is_empty() {
                edges.push(bottom);
            }
        });
        if m.height > m.main {
            let sub = self.shape(&c.secondary, w, fs * 0.60, c.right, true);
            self.draw_layout(&sub, &mut sharp, pad, pad + m.main + fs * 0.16, |_| {});
        }
        if !c.words.is_empty() {
            let mut y0 = 0;
            for (line, y1) in main.lines().zip(edges) {
                let mut x = line.metrics().offset + pad;
                let mut spans: Vec<(usize, f32, f32, bool)> = Vec::new();
                for run in line.runs() {
                    for cluster in run.visual_clusters() {
                        let byte = cluster.text_range().start;
                        let word = c
                            .words
                            .partition_point(|word| word.bytes.end <= byte)
                            .min(c.words.len() - 1);
                        let nx = x + cluster.advance();
                        if !cluster.is_space_or_nbsp() {
                            if let Some(last) = spans.last_mut().filter(|last| last.0 == word) {
                                last.2 = nx
                            } else {
                                spans.push((word, x, nx, cluster.is_rtl()))
                            }
                        }
                        x = nx;
                    }
                }
                for (j, &(i, a, b, rtl)) in spans.iter().enumerate() {
                    let word = &c.words[i];
                    let x0 = if j == 0 {
                        0.
                    } else {
                        (spans[j - 1].2 + a) * 0.5
                    };
                    let x1 = spans
                        .get(j + 1)
                        .map(|next| (b + next.1) * 0.5)
                        .unwrap_or(width as f32);
                    words.push(Segment {
                        word: i,
                        left: a,
                        advance: (b - a).max(1.),
                        x0: x0.round() as usize,
                        x1: (x1.round() as usize).min(width),
                        y0,
                        y1,
                        t: word.start,
                        end: word.end,
                        rtl,
                    });
                }
                y0 = y1;
            }
            // A span may wrap. Give each visual fragment its actual fraction
            // of the word clock, so the second line starts after the first.
            let mut totals = vec![0f32; c.words.len()];
            let mut done = vec![0f32; c.words.len()];
            for seg in &words {
                totals[seg.word] += seg.advance;
            }
            for seg in &mut words {
                let idx = seg.word;
                let orig = &c.words[idx];
                let duration = orig.end - orig.start;
                seg.t = orig.start + duration * done[idx] / totals[idx];
                done[idx] += seg.advance;
                seg.end = orig.start + duration * done[idx] / totals[idx];
            }
        }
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
            .collect();
        let extent = bounds.iter().map(|pair| pair.1).max().unwrap_or(width);
        let pack = |mask: GrayImage| {
            let mut data = mask.into_raw();
            #[cfg(test)]
            let original = data.clone();
            for (y, &(left, right, offset)) in bounds.iter().enumerate() {
                data.copy_within(y * width + left..y * width + right, offset);
            }
            data.truncate(used);
            data.shrink_to_fit();
            #[cfg(test)]
            {
                let mut restored = vec![0; original.len()];
                for (y, &(left, right, offset)) in bounds.iter().enumerate() {
                    restored[y * width + left..y * width + right]
                        .copy_from_slice(&data[offset..offset + (right - left)]);
                }
                assert_eq!(original, restored);
            }
            data
        };
        let (sharp, near, far) = (pack(sharp), pack(near), pack(far));
        Ink {
            extent,
            bounds,
            sharp,
            near,
            far,
            words,
            margin: pad as i32,
            body_h,
        }
    }
    fn draw_layout(
        &mut self,
        layout: &Layout<()>,
        out: &mut GrayImage,
        x: f32,
        y: f32,
        mut end_line: impl FnMut(usize),
    ) {
        for line in layout.lines() {
            if line.metrics().baseline + y > out.height() as f32 {
                break;
            }
            let mut bottom = (y + line.metrics().block_max_coord).round() as i32;
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(gr) = item else {
                    continue;
                };
                let run = gr.run();
                let font = run.font();
                let Some(face) = FontRef::from_index(font.data.as_ref(), font.index as usize)
                else {
                    continue;
                };
                let mut scaler = self
                    .scale
                    .builder(face)
                    .size(run.font_size())
                    .hint(true)
                    .normalized_coords(run.normalized_coords().iter().map(|c| c.to_bits()))
                    .build();
                let mut render = Render::new(&[Source::Outline]);
                render.format(Format::Alpha);
                for g in gr.positioned_glyphs() {
                    let Some(bitmap) = render.render(&mut scaler, g.id as u16) else {
                        continue;
                    };
                    let left = (x + g.x).round() as i32 + bitmap.placement.left;
                    let top = (y + g.y).round() as i32 - bitmap.placement.top;
                    let w = bitmap.placement.width as usize;
                    if w == 0 {
                        continue;
                    }
                    bottom = bottom.max(top + bitmap.placement.height as i32);
                    let stride = out.width() as usize;
                    for (j, row) in bitmap.data.chunks_exact(w).enumerate() {
                        let v = top + j as i32;
                        if v < 0 || v >= out.height() as i32 {
                            continue;
                        }
                        let offset = v as usize * stride;
                        let dst = &mut out.as_mut()[offset..offset + stride];
                        for (i, a) in row.iter().enumerate() {
                            if let Some(pixel) = dst.get_mut((left + i as i32) as usize) {
                                *pixel = (*pixel).max(*a)
                            }
                        }
                    }
                }
            }
            end_line(bottom.clamp(0, out.height() as i32) as usize);
        }
    }
}

pub struct Canvas<'a> {
    pub pixels: &'a mut [u8],
    pub width: usize,
    pub height: usize,
    pub fs: f32,
    pub origin: usize,
    pub viewport: usize,
}
impl Canvas<'_> {
    fn fade(&self, y: usize) -> f32 {
        let v = self.origin + y;
        let dist = v.min(self.viewport - 1 - v) as f32;
        let p = ((dist / self.viewport as f32 - 0.037) / 0.135).clamp(0., 1.);
        p * p * (3. - 2. * p)
    }
    // Premultiplied white. The unlit part of the glyph remains legible.
    pub fn round(&mut self, cx: f32, cy: f32, w: f32, h: f32, r: f32, opacity: f32) {
        for y in ((cy - h / 2.).floor() as usize)..((cy + h / 2.).ceil() as usize).min(self.height)
        {
            let dy = ((y as f32 + 0.5 - cy).abs() - h / 2. + r).max(0.);
            let hw = w / 2. - r + (r * r - dy * dy).max(0.).sqrt();
            let alpha = opacity * self.fade(y);
            let row = &mut self.pixels[y * self.width..(y + 1) * self.width];
            let left = (cx - hw).floor() as usize;
            let right = ((cx + hw).ceil() as usize).min(self.width);
            for (x, pixel) in row[..right].iter_mut().enumerate().skip(left) {
                let coverage = (hw - (x as f32 + 0.5 - cx).abs() + 0.5).clamp(0., 1.);
                *pixel = (255. * alpha * coverage) as u8;
            }
        }
    }
}
impl i_slint_renderer_skia::lyrics::Masks for Ink {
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
    fn coverage(&self, s: i_slint_renderer_skia::lyrics::Style) -> Vec<u8> {
        let mut bytes = vec![0; s.width * s.height];
        let mut canvas = Canvas {
            pixels: &mut bytes,
            width: s.width,
            height: s.height,
            fs: 0.,
            origin: s.origin,
            viewport: s.viewport,
        };
        self.draw(
            &mut canvas,
            Style {
                top: self.margin as f32 - s.start as f32,
                blur: s.blur,
                opacity: s.opacity,
                time: 0.,
                light: 0.,
                over_hover: false,
            },
        );
        bytes
    }
}

pub struct Style {
    pub over_hover: bool,
    pub top: f32,
    pub light: f32,
    pub blur: f32,
    pub time: f32,
    pub opacity: f32,
}
impl Ink {
    pub fn body_height(&self) -> i32 {
        self.body_h as i32 - self.margin
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>, s: Style) {
        let w = canvas.width;
        debug_assert!(w >= self.extent);
        let yoff = s.top.round() as i32 - self.margin;
        let start = (-yoff).max(0) as usize;
        let end = ((canvas.height as i32 - yoff).max(0) as usize).min(self.bounds.len());
        if start >= end {
            return;
        }
        let (one, two, p) = if s.blur <= 1. {
            (&self.sharp, &self.near, s.blur)
        } else {
            (&self.near, &self.far, s.blur - 1.)
        };
        let weight = (p.clamp(0., 1.) * 256.) as u32;
        let timed = !self.words.is_empty() && s.light > 0.001;
        // Each pixel is composited once. The timed layer owns complete rows of
        // the main line. Translations and untimed rows stay in the base pass.
        let span = if timed {
            self.words[0].y0..self.words.last().unwrap().y1
        } else {
            0..0
        };
        for y in start..end {
            if span.contains(&y) {
                continue;
            }
            let yy = (y as i32 + yoff) as usize;
            let fade = canvas.fade(yy);
            let factor = if y >= self.body_h { 0.68 } else { 1. };
            let alpha = s.opacity;
            if alpha * fade < 0.002 {
                continue;
            }
            let gain = (fade * alpha * factor * 256.) as u32;
            let dst = &mut canvas.pixels[yy * w..(yy + 1) * w];
            let (left, right, offset) = self.bounds[y];
            let a = &one[offset..offset + (right - left)];
            let b = &two[offset..offset + (right - left)];
            // A fresh tile contains only transparent black unless a hover
            // plate was painted first. Avoid reading and blending empty pixels.
            if !s.over_hover {
                for ((px, &a), &b) in dst[left..right].iter_mut().zip(a).zip(b) {
                    let ink = ((a as u32 * (256 - weight) + b as u32 * weight) * gain) >> 16;
                    *px = ink as u8;
                }
                continue;
            }
            for ((px, &a), &b) in dst[left..right].iter_mut().zip(a).zip(b) {
                let ink = ((a as u32 * (256 - weight) + b as u32 * weight) * gain) >> 16;
                if ink > 0 {
                    *px = (ink + *px as u32 * (255 - ink) / 255) as u8
                }
            }
        }
        if !timed {
            return;
        }
        let fs = canvas.fs;
        for seg in &self.words {
            if seg.x1 <= seg.x0 {
                continue;
            }
            let duration = (seg.end - seg.t).max(0.04);
            let progress = ((s.time - seg.t) / duration).clamp(0., 1.);
            let width = seg.advance;
            let feather = (fs * 0.34).min(width * 0.55).max(1.);
            let front = (width + feather) * progress;
            for y in seg.y0.max(start)..seg.y1.min(end) {
                let yy = (y as i32 + yoff) as usize;
                let fade = canvas.fade(yy) * s.opacity;
                let dst = &mut canvas.pixels[yy * w..(yy + 1) * w];
                let (left, right, offset) = self.bounds[y];
                let a = &one[offset..offset + (right - left)];
                let b = &two[offset..offset + (right - left)];
                for x in seg.x0.max(left)..seg.x1.min(right) {
                    let glyph =
                        (a[x - left] as u32 * (256 - weight) + b[x - left] as u32 * weight) >> 8;
                    if glyph == 0 {
                        continue;
                    }
                    let rel = (x as f32 + 0.5 - seg.left).clamp(0., width);
                    let u = if seg.rtl { width - rel } else { rel };
                    let v = ((front - u) / feather).clamp(0., 1.);
                    // The sweep modulates glyph coverage. At no point can the
                    // highlight put ink in the transparent gaps between strokes.
                    let ink = (fade * glyph as f32 * (1. - 0.58 * s.light * (1. - v))) as u32;
                    dst[x] = (ink + dst[x] as u32 * (255 - ink) / 255) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lyric_format::parse;
    #[test]
    fn compact_masks_preserve_empty_rows_and_right_aligned_translations() {
        let mut fonts = Typesetter::new();
        let mut s = parse("[00:01]A\n[00:01]A much longer translation of this short phrase");
        s.cues[0].right = true;
        let metrics = fonts.measure(&s.cues, 600., 48., true);
        let mask = fonts.ink(&s.cues[0], metrics[0], 640, 20, 48.);
        let old = mask.extent * mask.bounds.len();
        let crop = i_slint_renderer_skia::lyrics::Masks::rgba(&mask).unwrap();
        assert!(crop.pixels.len() < 4 * old);
        assert_eq!(crop.pixels.len(), 4 * crop.width * crop.height);
        for (y, &(left, right, offset)) in mask.bounds.iter().enumerate() {
            for x in left..right {
                let j = 4 * ((y - crop.top) * crop.width + x - crop.left);
                let i = offset + x - left;
                assert_eq!(
                    crop.pixels[j..j + 3],
                    [mask.sharp[i], mask.near[i], mask.far[i]]
                );
                assert_eq!(crop.pixels[j + 3], if y < mask.body_h { 255 } else { 64 });
            }
        }
        assert!(mask.sharp.len() < old);
        assert_eq!(mask.near.len(), mask.sharp.len());
        assert_eq!(mask.far.len(), mask.sharp.len());
        eprintln!("glyph data: {} -> {} bytes", 3 * old, 3 * mask.sharp.len());
    }
    #[test]
    fn a_short_japanese_tail_stays_with_the_phrase() {
        let mut t = Typesetter::new();
        let text = "あいうえおかきくけこさ";
        let wide = t.shape(text, 1400., 44., false, false);
        let width = wide.width() * 0.94;
        assert!(width > 0.);
        let wrapped = t.shape(text, width, 44., false, false);
        assert_eq!(wrapped.len(), 2);
        let last = wrapped.lines().next_back().unwrap();
        assert!(text[last.text_range()].chars().count() >= 3);
        assert_eq!(last.text_range().end, text.len());
    }
    #[test]
    fn unlit_descenders_stay_in_the_word_mask() {
        let mut t = Typesetter::new();
        let sheet =
            parse("[00:00]<00:00>Way up <00:01>way up, <00:02>oh no<00:03>\n[00:00]快活啊，快活啊");
        for (width, fs) in [(1200, 74.), (410, 48.5), (750, 88.)] {
            for bilingual in [true, false] {
                let m = t.measure(&sheet.cues, (width - 48) as f32, fs, bilingual);
                let mask = t.ink(&sheet.cues[0], m[0], width, 24, fs);
                let mut pixels = vec![0; width * 1000];
                mask.draw(
                    &mut Canvas {
                        pixels: &mut pixels,
                        width,
                        height: 1000,
                        origin: 0,
                        viewport: 1000,
                        fs,
                    },
                    Style {
                        over_hover: false,
                        top: 200.,
                        light: 1.,
                        blur: 0.,
                        time: -1.,
                        opacity: 1.,
                    },
                );
                let original = &pixels[176 * width..(176 + mask.body_h) * width];
                assert_eq!(original.iter().copied().max(), Some(107));
                if bilingual {
                    assert!(
                        pixels[(176 + mask.body_h) * width..]
                            .iter()
                            .any(|&v| v > 150)
                    );
                }
            }
        }
    }
    #[test]
    fn singing_changes_light_without_moving_glyphs() {
        let mut t = Typesetter::new();
        let s = parse(
            "[00:00]<00:00>风从<00:01>街道<00:02>那边<00:03>吹来<00:04>\n[00:00]A breeze down the avenue",
        );
        let m = t.measure(&s.cues, 470., 48., true);
        let mask = t.ink(&s.cues[0], m[0], 500, 15, 48.);
        assert!(mask.words.len() >= 4);
        let draw = |time, light, over_hover, blur| {
            let mut pixels = vec![0u8; 500 * 330];
            let mut canvas = Canvas {
                pixels: &mut pixels,
                width: 500,
                height: 330,
                origin: 0,
                viewport: 330,
                fs: 48.,
            };
            mask.draw(
                &mut canvas,
                Style {
                    over_hover,
                    top: 66.,
                    light,
                    blur,
                    time,
                    opacity: 1.,
                },
            );
            pixels
        };
        for blur in [0., 0.3, 1., 1.5, 2.] {
            for light in [0., 0.5, 1.] {
                assert_eq!(
                    draw(1.25, light, false, blur),
                    draw(1.25, light, true, blur)
                );
            }
        }
        let render = |time, light| draw(time, light, false, 0.);
        let sharp = render(0., 0.);
        assert!(sharp.contains(&255));
        for time in [0., 0.25, 0.5, 1.5, 2.6, 3.5, 4.1] {
            for light in [0.15, 0.5, 1.] {
                let live = render(time, light);
                for (i, (a, b)) in live.iter().zip(&sharp).enumerate() {
                    assert!(
                        a <= b,
                        "stray alpha at ({},{}), t={time}, light={light}",
                        i % 500,
                        i / 500
                    );
                    assert!(
                        *a as f32 + 1.0 >= *b as f32 * 0.42,
                        "glyph shifted at {i}, t={time}"
                    );
                }
            }
        }
        assert!(
            render(0., 1.) != render(3.8, 1.),
            "word timing must remain visible"
        );
    }

    #[test]
    fn timed_word_progress_uses_its_glyphs_and_continues_across_wraps() {
        let mut t = Typesetter::new();
        let s = parse("[00:00]<00:00>AA<00:01>W<00:02>");
        let m = t.measure(&s.cues, 470., 48., true);
        let mask = t.ink(&s.cues[0], m[0], 500, 15, 48.);
        let tail = mask.words.last().unwrap();
        assert!(tail.advance < 60. && tail.x1 == 500);
        let render = |at| {
            let mut pixels = vec![0u8; 500 * 200];
            let mut canvas = Canvas {
                pixels: &mut pixels,
                width: 500,
                height: 200,
                origin: 0,
                viewport: 200,
                fs: 48.,
            };
            mask.draw(
                &mut canvas,
                Style {
                    over_hover: false,
                    top: 66.,
                    light: 1.,
                    blur: 0.,
                    time: at,
                    opacity: 1.,
                },
            );
            pixels
                .as_chunks::<500>()
                .0
                .iter()
                .map(|line| line[tail.x0..].iter().map(|p| *p as u32).sum::<u32>())
                .sum::<u32>()
        };
        let levels = [render(1.), render(1.5), render(2.)];
        assert!(
            levels[0] > 0 && levels[0] < levels[1] && levels[1] < levels[2],
            "{levels:?}"
        );
        let s = parse("[00:00]<00:00>Across the quiet waterfront<00:04>");
        let m = t.measure(&s.cues, 145., 38., true);
        let mask = t.ink(&s.cues[0], m[0], 175, 15, 38.);
        assert!(mask.words.len() > 1);
        assert!((mask.words.last().unwrap().end - 4.).abs() < 0.001);
        for pair in mask.words.windows(2) {
            assert!((pair[0].end - pair[1].t).abs() < 0.001);
        }
    }
}
