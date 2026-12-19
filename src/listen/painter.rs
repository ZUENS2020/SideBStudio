//! Cache white coverage textures per visible cue. At most a frame being
//! composed and the next sample may coexist, including callbacks in transit.
use super::*;
use i_slint_renderer_skia::lyrics;
use side_b::lyrics::Sheet;
use slint::{Model, ModelRc, VecModel};
use std::sync::{atomic::AtomicU64, mpsc};

struct Sample {
    update: Option<Sheet>,
    rev: u64,
    time: f32,
    dt: f32,
    scale: f32,
    width: usize,
    height: usize,
    fs: f32,
    still: bool,
    playing: bool,
    clear: bool,
    bilingual: bool,
    redraw: bool,
    inputs: Vec<(String, f32)>,
}
#[derive(PartialEq)]
pub(super) struct PaintKey {
    top: i32,
    height: usize,
    ink_height: usize,
    width: usize,
    edge: Option<usize>,
    opacity: f32,
    hover: f32,
    light: f32,
    blur: f32,
    time: f32,
}
// A white premultiplied glyph has four equal channels. Keep just
// coverage on Skia, and expand once per dirty plate on other backends.
#[derive(Clone)]
pub(super) enum Plate {
    Shader(std::sync::Arc<Ink>, lyrics::Style),
    Coverage(SharedPixelBuffer<Gray8Pixel>),
    Rgba(SharedPixelBuffer<slint::Rgba8Pixel>),
}
impl Plate {
    fn new(mask: SharedPixelBuffer<Gray8Pixel>, software: bool) -> Self {
        if !software {
            return Self::Coverage(mask);
        }
        let mut rgba = SharedPixelBuffer::<slint::Rgba8Pixel>::new(mask.width(), mask.height());
        for (px, &a) in rgba.make_mut_slice().iter_mut().zip(mask.as_bytes()) {
            *px = [a; 4].into();
        }
        Self::Rgba(rgba)
    }
}

struct Tile {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    data: Plate,
}
#[derive(Default)]
struct Layers {
    tiles: Option<Vec<Tile>>,
    moving: bool,
}
fn publish(u: &Studio, tiles: Vec<Tile>) {
    lyrics::begin();
    let model = u.get_verses();
    let rows = tiles.into_iter().map(|t| crate::ui::VerseImage {
        pic: match t.data {
            Plate::Coverage(mask) => Image::from_gray8(mask),
            Plate::Shader(ink, style) => lyrics::cue(ink, style),
            Plate::Rgba(pixels) => Image::from_rgba8_premultiplied(pixels),
        },
        left: t.x,
        top: t.y,
        span: t.w,
        extent: t.h,
    });
    if model.row_count() != rows.len() {
        u.set_verses(ModelRc::new(VecModel::from(rows.collect::<Vec<_>>())));
    } else {
        for (i, row) in rows.enumerate() {
            if model.row_data(i).as_ref() != Some(&row) {
                model.set_row_data(i, row);
            }
        }
    }
    lyrics::end();
}
// Equal visual state means there is no work to send to the layout thread.
// Test the whole overlapping voice window, including gaps before a start.
#[derive(Clone, Copy, PartialEq)]
struct StillLine {
    active: usize,
    voices: u8,
    width: usize,
    height: usize,
    scale: f32,
    fs: f32,
    clear: bool,
    bilingual: bool,
    playing: bool,
    still: bool,
}
impl StillLine {
    fn at(sheet: &Sheet, job: &Sample) -> Option<Self> {
        let active = lyric_index(sheet, job.time).unwrap_or_else(|| sheet.active(job.time));
        let mut voices = 0u8;
        if !sheet.plain && !sheet.cues.is_empty() {
            for i in active.saturating_sub(5)..=active {
                let cue = &sheet.cues[i];
                if cue.start <= job.time && job.time < cue.end {
                    if cue.dots || !cue.words.is_empty() {
                        return None;
                    }
                    voices |= 1 << (active - i);
                }
            }
        }
        Some(Self {
            active,
            voices,
            width: job.width,
            height: job.height,
            scale: job.scale,
            fs: job.fs,
            clear: job.clear,
            bilingual: job.bilingual,
            playing: job.playing,
            still: job.still,
        })
    }
}

#[derive(Default)]
pub(super) struct Pipe {
    last_line: Option<StillLine>,
    sender: Option<mpsc::Sender<Sample>>,
    instance: u64,
    revision: Option<u64>,
    in_flight: usize,
    busy: bool,
    last: Option<Instant>,
    pub(super) redraw: bool,
    events: Vec<(String, f32)>,
}
impl Pipe {
    pub(super) fn event(&mut self, k: &str, y: f32) {
        if let Some((name, value)) = self.events.last_mut().filter(|(name, _)| name == k) {
            if name == "move" {
                *value = y;
                return;
            }
            if name == "scroll" {
                *value += y;
                return;
            }
        }
        if self.events.len() < 64 {
            self.events.push((k.to_string(), y))
        }
    }
    fn start(&mut self, u: &Studio) {
        static GENERATION: AtomicU64 = AtomicU64::new(0);
        let instance = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
        let (tx, rx) = mpsc::channel::<Sample>();
        let weak = u.as_weak();
        let software = u.get_flat_bar();
        std::thread::spawn(move || {
            let mut painter = Reader {
                software,
                ..Reader::default()
            };
            let mut sheet = Sheet::default();
            while let Ok(mut job) = rx.recv() {
                if let Some(new) = job.update.take() {
                    sheet = new;
                    painter.hover = None;
                    painter.hold = 0.;
                }
                let mut click = None;
                for (k, y) in &job.inputs {
                    if let Some(i) = painter.event(k, *y) {
                        click = Some((i, k == "context"))
                    }
                }
                painter.redraw |= job.redraw;
                let mut out = Layers::default();
                #[cfg(feature = "view-tests")]
                let started = Instant::now();
                let busy = painter.paint(&sheet, &job, &mut out);
                let rev = job.rev;
                if weak
                    .upgrade_in_event_loop(move |u| {
                        let valid = VIEW.with_borrow_mut(|v| {
                            if v.reader.instance != instance {
                                return false;
                            }
                            v.reader.in_flight -= 1;
                            v.reader.busy = busy;
                            true
                        });
                        if !valid || u.get_page() != 2 || !APP.with_borrow(|a| a.d.revision == rev)
                        {
                            return;
                        }
                        if let Some(tiles) = out.tiles {
                            #[cfg(feature = "view-tests")]
                            crate::validation::layer(
                                if out.moving { "rows" } else { "karaoke" },
                                started.elapsed(),
                            );
                            publish(&u, tiles);
                        }
                        if let Some((i, context)) = click {
                            if context {
                                crate::actions::verse(&u, i)
                            } else {
                                crate::dispatch(&u, "verse", i as i32)
                            }
                        }
                        if busy && !u.get_playing() {
                            request(&u)
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        self.sender = Some(tx);
        self.instance = instance;
        self.revision = None;
    }
    pub(super) fn paint(&mut self, u: &Studio, d: &Deck, time: f32) -> bool {
        if self.in_flight >= 2 {
            return true;
        }
        if self.sender.is_none() {
            self.start(u)
        }
        let factor = u.window().scale_factor();
        let size = u.window().size();
        let scale = factor.min(2200. / (size.height as f32 / factor).max(1.));
        let update = if self.revision != Some(d.revision) {
            self.revision = Some(d.revision);
            self.events.clear();
            Some(d.sheet.clone())
        } else {
            None
        };
        let now = Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(0., |prev| (now - prev).as_secs_f32().min(0.12));
        let sample = Sample {
            update,
            rev: d.revision,
            dt,
            time,
            scale,
            width: (u.get_column_width() * scale).round().max(160.) as usize,
            height: (size.height as f32 / factor * scale).round().max(140.) as usize,
            fs: (u.get_song_size() * scale * (1. + d.s.lyric_zoom as f32 * 0.08)).clamp(16., 124.),
            still: u.get_still(),
            clear: d.s.clear_lyrics,
            playing: d.playing(),
            bilingual: !d.s.hide_translation,
            inputs: std::mem::take(&mut self.events),
            redraw: std::mem::take(&mut self.redraw),
        };
        let motion =
            self.busy || sample.redraw || !sample.inputs.is_empty() || sample.update.is_some();
        let line = StillLine::at(&d.sheet, &sample);
        if !motion && line.is_some() && self.last_line == line {
            return false;
        }
        self.last_line = line;
        if self.sender.as_ref().unwrap().send(sample).is_err() {
            *self = Self::default();
            return true;
        }
        self.in_flight += 1;
        motion
    }
}

impl Reader {
    fn paint(&mut self, sheet: &Sheet, job: &Sample, out: &mut Layers) -> bool {
        if sheet.cues.is_empty() {
            return false;
        }
        let Sample {
            time,
            dt,
            scale,
            bilingual,
            fs,
            width,
            height,
            still,
            ..
        } = *job;
        let pad = (fs * 0.34).round() as usize;
        let reset =
            self.width != width || self.height != height || self.rev != job.rev || self.fs != fs;
        if reset {
            self.width = width;
            self.height = height;
            self.fs = fs;
            self.rev = job.rev;
            self.drawer = if bilingual { 1. } else { 0. };
            self.scale = scale;
            self.cache.clear();
            self.plates.clear();
            self.full_rows = self.fonts.get_or_insert_with(Typesetter::new).measure(
                &sheet.cues,
                (width - 2 * pad) as f32,
                fs,
                true,
            );
            self.layout.clone_from(&self.full_rows);
            self.motion = vec![RowMotion::default(); self.layout.len()];
            self.hold = 0.;
            self.last = None;
        }
        let previous = self.drawer;
        let goal = if bilingual { 1. } else { 0. };
        self.drawer = if still {
            goal
        } else {
            let step = dt.min(0.032) / 0.22;
            previous + (goal - previous).clamp(-step, step)
        };
        let unfolding = previous != self.drawer || self.drawer != goal;
        if reset || unfolding {
            // Slide the lower clip edge, retaining the shaped glyphs and word clock.
            let open = self.drawer * self.drawer * (3. - 2. * self.drawer);
            let mut removed = 0.;
            for (row, full) in self.layout.iter_mut().zip(&self.full_rows) {
                let hidden = if full.main > 0. {
                    (full.height - full.main) * (1. - open)
                } else {
                    0.
                };
                row.height = full.height - hidden;
                row.center = full.center - removed - hidden * 0.5;
                removed += hidden;
            }
        }
        let lyric = lyric_index(sheet, time);
        let active = lyric.unwrap_or_else(|| sheet.active(time));
        let anchor = height as f32 * 0.38;
        let snap = reset
            || still
            || self
                .last
                .is_none_or(|j| j.abs_diff(active) > 5 && self.hold <= 0.);
        if self.last != Some(active) {
            self.redraw = true;
        }
        self.last = Some(active);
        if self.hold > 0. && !sheet.plain {
            self.hold = (self.hold - dt).max(0.);
        }
        let reading = self.hold > 0. || self.hover.is_some() || sheet.plain || job.clear;
        let mut dirty = reset || unfolding || self.redraw;
        self.redraw = false;
        let focusing = fade(&mut self.clarity, reading, dt, snap);
        dirty |= focusing;
        // Keep concurrently sung voices lit, including a shorter backing part
        // that ends before the lead. Prefer the centre of the audible group.
        let singing =
            |i: usize| !sheet.plain && sheet.cues[i].start <= time && time < sheet.cues[i].end;
        let voices = active.saturating_sub(5)..=active;
        let first = voices.clone().find(|&i| singing(i));
        let held = first.is_none() && lyric.is_some();
        let first_voice = first.unwrap_or(active);
        let last_voice = voices.clone().rfind(|&i| singing(i)).unwrap_or(active);
        let open_gap = if sheet.cues[active].dots && self.hold <= 0. {
            fs * if active == 0 { 1.27 } else { 0.73 }
        } else {
            0.
        };
        let at = if self.hold > 0. {
            self.manual
        } else {
            let first = self.layout[first_voice];
            let last = self.layout[last_voice];
            (first.center - first.height / 2. + last.center - last.height / 2.
                + if last.main > 0. {
                    last.main
                } else {
                    last.height
                })
                / 2.
        };
        let mut animating = focusing || self.drawer != goal;
        let mut visible = vec![];
        for (i, (&m, row)) in self.layout.iter().zip(&mut self.motion).enumerate() {
            let dist = i as i32 - active as i32;
            let target = m.center - at + anchor + dist.signum() as f32 * open_gap;
            let reach = m.height / 2. + fs;
            if (row.y + reach < 0. && target + reach < 0.)
                || (row.y - reach > height as f32 && target - reach > height as f32)
            {
                row.y = target;
                row.v = 0.;
                row.light = 0.;
                row.hover = 0.;
                continue;
            }
            let old = row.y;
            if snap || unfolding {
                row.y = target;
                row.v = 0.
            } else {
                let hz = if self.hold > 0. {
                    23.
                } else {
                    17.8 / (1. + 0.105 * dist.clamp(-1, 5) as f32)
                };
                row.slide(target, hz, dt);
            }
            let hover = !sheet.cues[i].dots
                && self
                    .hover
                    .is_some_and(|y| (y - row.y).abs() < m.height / 2. + fs * 0.35);
            let bright = (held && i == active) || (voices.contains(&i) && singing(i));
            let changing =
                fade(&mut row.light, bright, dt, snap) | fade(&mut row.hover, hover, dt, snap);
            dirty |= changing || old.round() != row.y.round();
            animating |= changing || row.y != target;
            if row.y + reach >= 0. && row.y - reach <= height as f32 {
                visible.push(i);
            }
        }
        let dynamic = job.playing
            && voices
                .clone()
                .any(|i| singing(i) && (sheet.cues[i].dots || !sheet.cues[i].words.is_empty()));
        // Complete the word sweep once on entry to a gap, then reuse the
        // frozen plate instead of repainting it for every background frame.
        if held && let Some((key, _)) = self.plates.get(&active) {
            dirty |= !sheet.cues[active].words.is_empty() && key.time < sheet.cues[active].end;
        }
        if !dirty && !dynamic {
            return animating || self.hold > 0. && !sheet.plain;
        }
        if self.cache.len() > visible.len() + 1 || self.plates.len() > visible.len() + 2 {
            let lo = visible.first().copied().unwrap_or(0).saturating_sub(1);
            let hi = visible.last().copied().unwrap_or(0) + 1;
            self.cache.retain(|i, _| (*i >= lo) && (*i <= hi));
            // Plates include absolute viewport position and edge fades. Once
            // outside the viewport they cannot be reused on scrolling.
            self.plates.retain(|i, _| visible.contains(i));
        }
        // Keep each line as a tight texture. The GPU positions static lines
        // while the CPU only changes glyph coverage or edge fade when needed.
        let mut layers = Vec::with_capacity(visible.len() + 1);
        for i in visible {
            let c = &sheet.cues[i];
            let row = self.motion[i];
            let m = self.layout[i];
            if c.dots && i != active && row.light < 0.01 {
                continue;
            }
            let hover = row.hover;
            let top = (row.y - m.height / 2.).round() as i32;
            let low = (top - pad as i32).max(0) as usize;
            let full = self.full_rows[i];
            let bottom_pad = if full.height > full.main && full.main > 0. {
                (pad as f32 * self.drawer.powi(4)) as i32
            } else {
                pad as i32
            };
            let glyphs = if c.dots {
                None
            } else {
                Some(self.cache.entry(i).or_insert_with(|| {
                    self.fonts
                        .as_mut()
                        .unwrap()
                        .ink(c, full, width, pad, fs)
                        .into()
                }))
            };
            // Closing the translation must never clip the original's descenders.
            let body = glyphs.as_ref().map_or(0, |g| g.body_height());
            let bottom = (m.height.ceil() as i32 + bottom_pad).max(body);
            let ink_high = (top + bottom).clamp(0, height as i32) as usize;
            // The drawer clips the text, but the hover plate extends below it.
            // The first line already includes its leading. Add padding only
            // below the last line, keeping the drawer's lower edge stationary.
            let plate_top = row.y - m.height / 2.;
            let plate_height = m.height + fs * 0.275;
            let high = if hover > 0. {
                let edge = (plate_top + plate_height).ceil() as usize;
                ink_high.max(edge.min(height))
            } else {
                ink_high
            };
            if low >= high {
                continue;
            }
            let cols = if hover > 0. {
                width
            } else {
                glyphs
                    .as_ref()
                    .map_or((2.0 * fs).ceil() as usize, |g| g.extent)
                    .clamp(1, width)
            };
            let dim = 0.23 + 0.23 * self.clarity;
            let opacity = (dim + (1. - dim) * row.light) * if c.backing { 0.85 } else { 1. };
            let blur = (1. - row.light)
                * (1. - self.clarity)
                * (0.70 + 0.28 * i.abs_diff(active) as f32).min(2.);
            let time_sensitive = c.dots || (!c.words.is_empty() && row.light > 0.001);
            let key = PaintKey {
                top: top - low as i32,
                height: high - low,
                ink_height: ink_high.saturating_sub(low),
                width: cols,
                edge: if low.min(height - high) as f32 >= height as f32 * 0.173 {
                    None
                } else {
                    Some(low)
                },
                light: row.light,
                opacity,
                blur: if singing(i) { 0. } else { blur },
                time: if held && i == active {
                    c.end
                } else if time_sensitive {
                    time
                } else {
                    0.
                },
                hover,
            };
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
            if !self.plates.get(&i).is_some_and(|p| p.0 == key) {
                let mut pixels =
                    SharedPixelBuffer::<Gray8Pixel>::new(cols as u32, (high - low) as u32);
                let mut canvas = Canvas {
                    pixels: pixels.make_mut_bytes(),
                    width: cols,
                    height: high - low,
                    fs,
                    origin: low,
                    viewport: height,
                };
                if hover > 0. {
                    canvas.round(
                        width as f32 / 2.,
                        plate_top + plate_height / 2. - low as f32,
                        width as f32,
                        plate_height,
                        fs * 0.32,
                        0.10 * hover,
                    );
                }
                if let Some(ink) = glyphs {
                    canvas.height = key.ink_height;
                    ink.draw(
                        &mut canvas,
                        Style {
                            over_hover: hover > 0.,
                            top: key.top as f32,
                            light: key.light,
                            blur: key.blur,
                            opacity: key.opacity,
                            time,
                        },
                    );
                } else {
                    let progress = ((time - c.start) / (c.end - c.start).max(0.1)).clamp(0., 1.);
                    let pulse = if still {
                        1.
                    } else {
                        1. - 0.12 * (time * 3.3).cos()
                    };
                    for j in 0..3 {
                        let p = (progress * 3. - j as f32).clamp(0., 1.);
                        let size = fs * (0.26 + 0.046 * p) * pulse;
                        canvas.round(
                            pad as f32 + fs * (0.13 + j as f32 * 0.46),
                            row.y - low as f32,
                            size,
                            size,
                            size / 2.,
                            (0.19 + p * 0.8) * row.light,
                        )
                    }
                }
                self.plates
                    .insert(i, (key, Plate::new(pixels, self.software)));
            }
            let data = self.plates[&i].1.clone();
            layers.push(Tile {
                x: 0.,
                y: low as f32 / height as f32,
                w: cols as f32 / width as f32,
                h: (high - low) as f32 / height as f32,
                data,
            });
        }
        if self.hold > 0.
            && let Some(last) = self.layout.last()
        {
            let track_h = height as f32 * 0.82;
            let thumb_h = (track_h * track_h / (last.center + track_h)).max(32.);
            let cols = (scale * 5.).ceil().max(4.) as usize;
            let mut data = SharedPixelBuffer::<Gray8Pixel>::new(cols as u32, height as u32);
            let mut canvas = Canvas {
                pixels: data.make_mut_bytes(),
                width: cols,
                height,
                fs,
                origin: 0,
                viewport: height,
            };
            canvas.round(
                cols as f32 - 2. * scale,
                height as f32 * 0.09
                    + thumb_h / 2.
                    + (track_h - thumb_h) * (self.manual / last.center.max(1.)),
                3. * scale,
                thumb_h,
                1.5 * scale,
                self.hold.min(0.32),
            );
            let w = cols as f32 / width as f32;
            layers.push(Tile {
                x: 1. - w,
                y: 0.,
                w,
                h: 1.,
                data: Plate::new(data, self.software),
            })
        }
        out.moving = animating;
        out.tiles = Some(layers);
        animating || dynamic || self.hold > 0. && !sheet.plain
    }
}

#[cfg(test)]
mod idle_tests {
    use super::*;
    #[test]
    fn drawer_reverses_without_moving_the_main_line() {
        let mut sheet = Sheet::default();
        sheet.cues.resize_with(1, Default::default);
        sheet.cues[0].text = "First line\nSecond line".into();
        sheet.cues[0].secondary = "声音".into();
        sheet.cues[0].end = 10.;
        let mut job = Sample {
            update: None,
            rev: 1,
            time: 1.,
            dt: 1. / 120.,
            scale: 1.,
            width: 500,
            height: 768,
            fs: 44.,
            still: false,
            playing: false,
            clear: false,
            bilingual: false,
            redraw: false,
            inputs: vec![],
        };
        let mut reader = Reader::default();
        let mut frame = Layers::default();
        reader.paint(&sheet, &job, &mut frame);
        let top = reader.motion[0].y - reader.layout[0].height / 2.;
        let body = reader.layout[0].height;
        job.bilingual = true;
        for _ in 0..12 {
            reader.paint(&sheet, &job, &mut frame);
        }
        let partial = reader.layout[0].height;
        assert!(partial > body && partial < reader.full_rows[0].height);
        assert!((reader.motion[0].y - reader.layout[0].height / 2. - top).abs() < 0.01);
        job.bilingual = false;
        reader.paint(&sheet, &job, &mut frame);
        assert!(reader.layout[0].height < partial && reader.layout[0].height > body);
        job.still = true;
        reader.paint(&sheet, &job, &mut frame);
        assert_eq!(reader.drawer, 0.);
        reader.event("move", reader.motion[0].y);
        reader.paint(&sheet, &job, &mut frame);
        let key = &reader.plates[&0].0;
        assert!(key.light > 0. && key.hover > 0.);
        let Plate::Coverage(mask) = &reader.plates[&0].1 else {
            panic!("expected a hover mask");
        };
        let edge = (reader.motion[0].y + (body + job.fs * 0.55) / 2.).ceil() as usize;
        let rows = mask.as_bytes().chunks_exact(job.width);
        let first = rows
            .clone()
            .position(|line| line[job.width / 2] > 0)
            .unwrap();
        assert!((first as i32 - key.top).abs() <= 1);
        let last = rows.last().unwrap();
        assert_eq!(key.height, edge - top.round() as usize + key.top as usize);
        assert_eq!(last[0], 0);
        assert!(last[job.width / 2] > 0);
        let extra = &mask.as_bytes()[key.ink_height * job.width..];
        assert!(!extra.is_empty() && extra.iter().all(|&a| a <= 26));
        reader.event("leave", 0.);
        reader.paint(&sheet, &job, &mut frame);
        assert_eq!(reader.motion[0].hover, 0.);
        sheet.cues.push(Default::default());
        sheet.cues[1].text = "Next".into();
        sheet.cues[1].start = 10.;
        sheet.cues[1].end = 15.;
        job.rev += 1;
        reader.paint(&sheet, &job, &mut frame);
        reader.event("move", reader.motion[1].y);
        reader.paint(&sheet, &job, &mut frame);
        let key = &reader.plates[&1].0;
        assert_eq!(key.light, 0.);
        assert!(key.hover > 0.);
    }
    #[test]
    fn mask_and_software_plate_preserve_every_coverage_value() {
        let mut data = SharedPixelBuffer::<Gray8Pixel>::new(16, 16);
        for (n, v) in data.make_mut_bytes().iter_mut().enumerate() {
            *v = n as u8;
        }
        let Plate::Coverage(mask) = Plate::new(data.clone(), false) else {
            panic!()
        };
        let Plate::Rgba(expanded) = Plate::new(data, true) else {
            panic!()
        };
        assert_eq!(expanded.as_bytes().len(), mask.as_bytes().len() * 4);
        for (px, &v) in expanded
            .as_bytes()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(mask.as_bytes())
        {
            assert_eq!(*px, [v; 4]);
        }
    }
    #[test]
    fn skip_unchanged_lines_but_observe_each_onset_overlap_end_and_animation() {
        let mut sheet = Sheet::default();
        sheet.cues.resize_with(2, Default::default);
        sheet.cues[0].text = "first".into();
        sheet.cues[1].text = "second".into();
        sheet.cues[0].start = 1.;
        sheet.cues[0].end = 3.;
        sheet.cues[1].start = 2.;
        sheet.cues[1].end = 5.;
        let mut job = Sample {
            update: None,
            rev: 1,
            time: 0.,
            dt: 0.005,
            scale: 1.,
            width: 550,
            height: 768,
            fs: 44.,
            still: false,
            playing: true,
            clear: false,
            bilingual: true,
            redraw: false,
            inputs: vec![],
        };
        let mut check = |t, mask| {
            job.time = t;
            let line = StillLine::at(&sheet, &job).unwrap();
            assert_eq!(line.voices, mask);
            line
        };
        check(0., 0);
        let early = check(1., 1);
        assert!(check(1.997, 1) == early);
        let overlap = check(2., 3);
        assert!(overlap != check(3., 1));
        let gap = check(5., 0);
        sheet.cues.push(lyric_api::Cue {
            start: 5.1,
            end: 8.,
            dots: true,
            ..Default::default()
        });
        job.time = 6.;
        assert!(StillLine::at(&sheet, &job) == Some(gap));
        sheet.cues.pop();
        sheet.cues[0].dots = true;
        job.time = 2.5;
        assert!(StillLine::at(&sheet, &job).is_none());
        sheet.cues[0].dots = false;
        sheet.cues[0].words.push(side_b::lyrics::Word {
            bytes: 0..1,
            start: 1.,
            end: 3.,
        });
        assert!(StillLine::at(&sheet, &job).is_none());
        job.time = 3.5;
        let clean = StillLine::at(&sheet, &job);
        job.width += 1;
        assert!(clean.is_some() && StillLine::at(&sheet, &job) != clean);
    }
}
