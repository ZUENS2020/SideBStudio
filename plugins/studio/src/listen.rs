//! The now-playing view owns no player. Its clock is read directly from Deck.
mod field;
#[path = "listen/type.rs"]
mod lettering;
use crate::{APP, Studio};
use lettering::{Canvas, Ink, Metrics, Style, Typesetter};
use side_b::deck::Deck;
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode};
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

#[derive(Default, Clone, Copy)]
struct RowMotion {
    y: f32,
    v: f32,
    light: f32,
    hover: f32,
}
impl RowMotion {
    fn slide(&mut self, target: f32, hz: f32, dt: f32) {
        // Analytical damped spring, stable across missed frames or short lines.
        let t = dt.min(0.1);
        let a = self.y - target;
        let damp = hz * 0.90;
        let f = hz * 0.43589;
        let b = (self.v + damp * a) / f;
        let (s, c) = (f * t).sin_cos();
        let e = (-damp * t).exp();
        self.y = target + e * (a * c + b * s);
        self.v = e * (self.v * c - (damp * b + f * a) * s);
        if (self.y - target).abs() < 0.12 && self.v.abs() < 1.0 {
            self.y = target;
            self.v = 0.;
        }
    }
}
fn fade(value: &mut f32, on: bool, dt: f32, snap: bool) -> bool {
    let target = if on { 1. } else { 0. };
    let old = *value;
    *value += (target - *value) * (1. - (-dt * 16.).exp());
    if snap || (target - *value).abs() < 0.008 {
        *value = target
    }
    old != *value
}
#[derive(Default)]
struct Reader {
    fonts: Option<Typesetter>,
    layout: Vec<Metrics>,
    motion: Vec<RowMotion>,
    cache: HashMap<usize, Ink>,
    band: Option<(usize, usize, usize, usize)>,
    width: usize,
    height: usize,
    fs: f32,
    bilingual: bool,
    rev: u64,
    scale: f32,
    hover: Option<f32>,
    manual: f32,
    hold: f32,
    clarity: f32,
    last: Option<usize>,
    redraw: bool,
    invalid: bool,
}
impl Reader {
    fn event(&mut self, key: &str, value: f32) -> Option<usize> {
        let y = value * self.scale;
        match key {
            "leave" => self.hover = None,
            "move" => self.hover = Some(y),
            "scroll" => {
                if self.hold <= 0. {
                    self.manual = self
                        .last
                        .and_then(|i| self.layout.get(i))
                        .map_or(0., |m| m.center)
                }
                let (Some(first), Some(last)) = (self.layout.first(), self.layout.last()) else {
                    return None;
                };
                let edge = (self.height as f32 * 0.25).max(self.fs);
                let lo = first.center - (first.height / 2. - edge).max(0.);
                let hi = last.center + (last.height / 2. - edge).max(0.);
                self.manual = (self.manual - y).clamp(lo, hi.max(lo));
                self.hold = 3.;
            }
            "click" => {
                for (idx, (row, m)) in self.motion.iter().zip(&self.layout).enumerate() {
                    if m.main > 0. && (y - row.y).abs() < m.height / 2. + self.fs * 0.35 {
                        self.hold = 0.;
                        self.redraw = true;
                        return Some(idx);
                    }
                }
            }
            "reset" => {
                self.hold = 0.;
                self.hover = None;
            }
            _ => {}
        }
        self.redraw = true;
        None
    }
    fn paint(&mut self, u: &Studio, d: &Deck, time: f32, dt: f32) -> bool {
        let sheet = &d.sheet;
        if sheet.cues.is_empty() {
            return false;
        }
        let factor = u.window().scale_factor();
        let size = u.window().size();
        let scale = factor.min(2200. / (size.height as f32 / factor).max(1.));
        let width = (u.get_column_width() * scale).round().max(160.) as usize;
        let height = (size.height as f32 / factor * scale).round().max(140.) as usize;
        let fs = (u.get_song_size() * scale * (1. + d.s.lyric_zoom as f32 * 0.08)).clamp(16., 124.);
        let pad = (fs * 0.34).round() as usize;
        let bilingual = !d.s.hide_translation;
        let reset = self.width != width
            || self.height != height
            || self.rev != d.revision
            || self.bilingual != bilingual
            || self.fs != fs
            || self.invalid;
        if reset {
            self.width = width;
            self.height = height;
            self.fs = fs;
            self.rev = d.revision;
            self.bilingual = bilingual;
            self.scale = scale;
            self.cache.clear();
            self.layout = self.fonts.get_or_insert_with(Typesetter::new).measure(
                &sheet.cues,
                (width - 2 * pad) as f32,
                fs,
                bilingual,
            );
            self.motion = vec![RowMotion::default(); self.layout.len()];
            self.hold = 0.;
            self.last = None;
            self.invalid = false;
        }
        let still = u.get_still();
        let active = sheet.active(time);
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
        let reading = self.hold > 0. || self.hover.is_some() || sheet.plain || d.s.clear_lyrics;
        let mut dirty = reset || self.redraw;
        self.redraw = false;
        let focusing = fade(&mut self.clarity, reading, dt, snap);
        dirty |= focusing;
        // Keep concurrently sung voices lit, including a shorter backing part
        // that ends before the lead. Prefer the centre of the audible group.
        let singing =
            |i: usize| !sheet.plain && sheet.cues[i].start <= time && time < sheet.cues[i].end;
        let voices = active.saturating_sub(5)..=active;
        let first_voice = voices.clone().find(|&i| singing(i)).unwrap_or(active);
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
            (first.center - first.height / 2. + last.center + last.height / 2.) / 2.
        };
        let mut animating = focusing;
        let mut visible = vec![];
        let mut hits = vec![];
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
            if snap {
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
            let bright = voices.contains(&i) && singing(i);
            let changing =
                fade(&mut row.light, bright, dt, snap) | fade(&mut row.hover, hover, dt, snap);
            dirty |= changing || old.round() != row.y.round();
            animating |= changing || row.y != target;
            if row.y + reach >= 0. && row.y - reach <= height as f32 {
                visible.push(i);
                if row.hover > 0. && !bright {
                    hits.push(i);
                }
            }
        }
        let dynamic = d.playing()
            && voices
                .clone()
                .any(|i| singing(i) && (sheet.cues[i].dots || !sheet.cues[i].words.is_empty()));
        if !dirty && !dynamic {
            return animating || self.hold > 0. && !sheet.plain;
        }
        // When the spring settles, only a narrow band of the image is changing.
        // Keep the surrounding rows in Slint until their layout/opacity changes.
        let band = if dynamic && !animating && self.hold <= 0. && hits.is_empty() {
            let lo = (self.motion[first_voice].y - self.layout[first_voice].height / 2. - fs * 0.55)
                .floor() as usize;
            let hi = ((self.motion[last_voice].y + self.layout[last_voice].height / 2. + fs * 0.55)
                .ceil() as usize)
                .min(height);
            (lo < hi && hi - lo < height * 2 / 3).then_some((first_voice, last_voice, lo, hi))
        } else {
            None
        };
        dirty |= self.band != band || band.is_none();
        self.band = band;
        let mut buf =
            dirty.then(|| SharedPixelBuffer::<Rgba8Pixel>::new(width as u32, height as u32));
        let mut base = buf.as_mut().map(|b| Canvas {
            pixels: b.make_mut_slice(),
            width,
            height,
            fs,
            origin: 0,
            viewport: height,
        });
        let mut partial = band.map(|(_, _, lo, hi)| {
            SharedPixelBuffer::<Rgba8Pixel>::new(width as u32, (hi - lo) as u32)
        });
        let mut lit = partial
            .as_mut()
            .zip(band)
            .map(|(b, (_, _, lo, hi))| Canvas {
                pixels: b.make_mut_slice(),
                width,
                height: hi - lo,
                fs,
                origin: lo,
                viewport: height,
            });
        if let Some(canvas) = base.as_mut() {
            for i in hits {
                let r = self.motion[i];
                let m = self.layout[i];
                canvas.round(
                    width as f32 / 2.,
                    r.y,
                    width as f32,
                    m.height + fs * 0.55,
                    fs * 0.32,
                    0.10 * r.hover,
                );
            }
        }
        if self.cache.len() > visible.len() + 7 {
            let lo = visible.first().copied().unwrap_or(0).saturating_sub(2);
            let hi = visible.last().copied().unwrap_or(0) + 3;
            self.cache.retain(|i, _| (*i >= lo) && (*i <= hi));
        }
        for i in visible {
            let c = &sheet.cues[i];
            let foreground = band.is_some() && (first_voice..=last_voice).contains(&i);
            let Some(canvas) = (if foreground {
                lit.as_mut()
            } else {
                base.as_mut()
            }) else {
                continue;
            };
            let mut row = self.motion[i];
            row.y -= canvas.origin as f32;
            let m = self.layout[i];
            let dim = 0.23 + 0.23 * self.clarity;
            let opacity = (dim + (1. - dim) * row.light) * if c.backing { 0.85 } else { 1. };
            if c.dots {
                if i != active && row.light < 0.01 {
                    continue;
                }
                let progress = ((time - c.start) / (c.end - c.start).max(0.1)).clamp(0., 1.);
                let pulse = if still {
                    1.
                } else {
                    1. - 0.12 * (time * 3.3).cos()
                };
                for j in 0..3 {
                    let p = (progress * 3. - j as f32).clamp(0., 1.);
                    let diameter = fs * (0.26 + 0.046 * p) * pulse;
                    canvas.round(
                        pad as f32 + fs * (0.13 + j as f32 * 0.46),
                        row.y,
                        diameter,
                        diameter,
                        diameter / 2.,
                        (0.19 + p * 0.8) * row.light,
                    );
                }
                continue;
            }
            let bitmap = self
                .cache
                .entry(i)
                .or_insert_with(|| self.fonts.as_mut().unwrap().ink(c, m, width, pad, fs));
            let blur = (1. - row.light)
                * (1. - self.clarity)
                * (0.70 + 0.28 * i.abs_diff(active) as f32).min(2.);
            bitmap.draw(
                canvas,
                Style {
                    top: row.y - m.height / 2.,
                    light: row.light,
                    // Never mix a defocused copy behind the active lyric.
                    blur: if singing(i) { 0. } else { blur },
                    opacity,
                    time,
                },
            );
        }
        if self.hold > 0.
            && let Some(canvas) = base.as_mut()
            && let Some(last) = self.layout.last()
        {
            let track_h = height as f32 * 0.82;
            let thumb_h = (track_h * track_h / (last.center + track_h)).max(32.);
            canvas.round(
                width as f32 - 2. * scale,
                height as f32 * 0.09
                    + thumb_h / 2.
                    + (track_h - thumb_h) * (self.manual / last.center.max(1.)).clamp(0., 1.),
                3. * scale,
                thumb_h,
                1.5 * scale,
                self.hold.min(0.32),
            );
        }
        if let Some(buf) = buf {
            u.set_caption(Image::from_rgba8_premultiplied(buf));
        }
        if let Some((part, (_, _, lo, hi))) = partial.zip(band) {
            u.set_lit_y(lo as f32 / height as f32);
            u.set_lit_h((hi - lo) as f32 / height as f32);
            u.set_lit(Image::from_rgba8_premultiplied(part));
        } else if u.get_lit().size().width > 0 {
            u.set_lit(Image::default());
        }
        animating || dynamic || self.hold > 0. && !sheet.plain
    }
}

#[derive(Default)]
struct View {
    reader: Reader,
    field: field::Field,
    last: Option<Instant>,
    next_color: f32,
    pic: Option<Image>,
    art_path: Option<String>,
    last_time: f32,
}
thread_local! {
 static VIEW:RefCell<View>=RefCell::new(View::default());
 static FRAME:Timer=Timer::default();
}
fn stamp(time: f32) -> slint::SharedString {
    let t = time as usize;
    format!("{}:{:02}", t / 60, t % 60).into()
}
pub fn time_labels(u: &Studio, d: &Deck, time: f32, duration: f32) {
    u.set_duration_s(duration);
    u.set_elapsed(stamp(time));
    u.set_rest(format!("−{}", stamp((duration - time).max(0.))).into());
    u.set_position((time / duration.max(1.)).clamp(0., 1.));
    u.set_playing(d.playing());
}
// Only retain a large image for the track on screen. Late worker results are
// ignored when the queue moves on or the listener has returned to the library.
fn artwork(u: &Studio, path: Option<&str>) {
    let new = VIEW.with_borrow_mut(|v| {
        if v.art_path.as_deref() == path {
            return false;
        }
        let initial = v.art_path.is_none();
        if initial || u.get_still() {
            u.set_large_art(u.get_cover())
        }
        v.art_path = path.map(str::to_owned);
        true
    });
    if !new {
        return;
    }
    let Some(path) = path else {
        u.set_large_art(Image::default());
        return;
    };
    let path = path.to_owned();
    let weak = u.as_weak();
    std::thread::spawn(move || {
        let pixels = side_b::media::cover(&path).map(|art| {
            let size = art.width().min(art.height());
            let square = image::imageops::crop_imm(
                &art,
                (art.width() - size) / 2,
                (art.height() - size) / 2,
                size,
                size,
            )
            .to_image();
            SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(square.as_raw(), size, size)
        });
        let _ = weak.upgrade_in_event_loop(move |u| {
            if u.get_page() != 2 || !VIEW.with_borrow(|v| v.art_path.as_ref() == Some(&path)) {
                return;
            }
            let next = pixels.map(Image::from_rgb8).unwrap_or_default();
            let last = u.get_large_art();
            if !u.get_still() && last.size().width > 0 && next.size().width > 0 {
                u.set_outgoing(last);
                u.set_changing(true);
                let weak = u.as_weak();
                Timer::single_shot(Duration::from_millis(17), move || {
                    if let Some(u) = weak.upgrade() {
                        u.set_changing(false)
                    }
                });
                let weak = u.as_weak();
                Timer::single_shot(Duration::from_millis(490), move || {
                    if let Some(u) = weak.upgrade() {
                        if u.get_dissolve() >= 0.99 {
                            u.set_outgoing(Image::default())
                        }
                    }
                });
            }
            u.set_large_art(next);
        });
    });
}
// Capture only the application's own painted layer. Keep the animated cover
// separate so it appears exactly once during either direction of the transition.
fn base_layer(u: &Studio) -> Option<Image> {
    u.set_lift_cover(true);
    let image = u.window().take_snapshot().ok().map(Image::from_rgba8);
    u.set_lift_cover(false);
    image
}
pub fn leave(u: &Studio) {
    if u.get_still() || !u.window().is_visible() {
        return;
    }
    if let Some(layer) = base_layer(u) {
        u.set_return_view(layer);
        u.set_return_cover(u.get_large_art());
        u.set_return_x(u.get_cover_x());
        u.set_return_size(u.get_cover_size());
        u.set_retracting(true);
        let weak = u.as_weak();
        Timer::single_shot(Duration::from_millis(16), move || {
            if let Some(u) = weak.upgrade() {
                u.set_retracting(false)
            }
        });
        let weak = u.as_weak();
        Timer::single_shot(Duration::from_millis(530), move || {
            if let Some(u) = weak.upgrade() {
                if u.get_retreat() < 0.001 {
                    u.set_return_view(Image::default());
                    u.set_return_cover(Image::default());
                }
            }
        });
    }
}
pub fn enter(u: &Studio) {
    if u.get_still() || !u.window().is_visible() {
        return;
    }
    if let Some(layer) = base_layer(u) {
        u.set_previous_view(layer);
        u.set_unfolding(true);
        let weak = u.as_weak();
        Timer::single_shot(Duration::from_millis(16), move || {
            if let Some(u) = weak.upgrade() {
                u.set_unfolding(false)
            }
        });
        let weak = u.as_weak();
        Timer::single_shot(Duration::from_millis(620), move || {
            if let Some(u) = weak.upgrade() {
                if u.get_expansion() > 0.999 {
                    u.set_previous_view(Image::default())
                }
            }
        });
    }
}
/// The deck revision is a request token. Completion for a previous selection
/// cannot replace a freshly matched sheet, even after A → B → A.
pub fn read_sheet(u: &Studio, d: &mut Deck, id: Option<usize>) {
    d.revision = d.revision.wrapping_add(1);
    d.sheet = Default::default();
    d.lyric_id = id;
    let Some(t) = id.and_then(|i| d.tracks.get(i)) else {
        return;
    };
    if !u.get_can_read() {
        return;
    }
    let rev = d.revision;
    let path = t.path.clone();
    let manual = d.s.lyric_files.get(&path).cloned();
    let w = u.as_weak();
    std::thread::spawn(move || {
        let sheet = side_b::lyrics::load(&path, manual.as_ref());
        let _ = w.upgrade_in_event_loop(move |u| {
            APP.with_borrow_mut(|a| {
                let d = &mut a.d;
                if d.revision != rev || d.lyric_id != id || d.current().or(d.preview()) != id {
                    return;
                }
                d.sheet = sheet;
                d.revision = d.revision.wrapping_add(1);
                if u.get_page() == 2 {
                    sync(&u, d);
                    reset(&u);
                }
            })
        });
    });
}
pub fn sync(u: &Studio, d: &mut Deck) {
    if u.get_page() != 2 {
        FRAME.with(|t| t.stop());
        VIEW.with_borrow_mut(|v| {
            if v.last.is_some() {
                *v = View::default();
                u.set_caption(Image::default());
                u.set_lit(Image::default());
                u.set_field(Image::default());
                u.set_large_art(Image::default());
                u.set_outgoing(Image::default());
                u.set_frosted(Image::default());
                u.set_queue_glass(Image::default());
            }
        });
        return;
    }
    let id = d.current().or(d.preview());
    if d.lyric_id != id {
        read_sheet(u, d, id)
    }
    let track = id.and_then(|i| d.tracks.get(i));
    artwork(u, track.map(|t| t.path.as_str()));
    u.set_performer(
        track
            .map(side_b::deck::performer)
            .unwrap_or_default()
            .into(),
    );
    u.set_has_lyrics(!d.sheet.cues.is_empty());
    u.set_has_translation(d.sheet.bilingual());
    u.set_translation(!d.s.hide_translation);
    u.set_crisp(d.s.clear_lyrics);
    u.set_zoom(d.s.lyric_zoom);
    u.set_attached(track.is_some_and(|t| d.s.lyric_files.contains_key(&t.path)));
    VIEW.with_borrow_mut(|v| v.reader.redraw = true);
    if VIEW.with_borrow(|v| v.last.is_none()) && u.window().is_visible() {
        frame(u, d);
    }
    request(u);
}
pub fn reset(u: &Studio) {
    VIEW.with_borrow_mut(|v| {
        v.reader.redraw = true;
        v.reader.hold = 0.;
    });
    request(u)
}
pub fn request(u: &Studio) {
    if u.get_page() == 2 {
        schedule(u, 1)
    }
}
fn schedule(u: &Studio, ms: u64) {
    FRAME.with(|timer| {
        if timer.running() {
            return;
        }
        let weak = u.as_weak();
        timer.start(
            TimerMode::SingleShot,
            Duration::from_millis(ms),
            move || {
                let Some(u) = weak.upgrade() else { return };
                if u.get_page() != 2 || !u.window().is_visible() || u.window().is_minimized() {
                    return;
                }
                APP.with_borrow(|a| {
                    let start = Instant::now();
                    let active = frame(&u, &a.d);
                    #[cfg(feature = "view-tests")]
                    crate::validation::record(start.elapsed());
                    if active || a.d.playing() {
                        let budget: u64 = if active {
                            16
                        } else if u.get_still() {
                            150
                        } else {
                            42
                        };
                        schedule(
                            &u,
                            budget
                                .saturating_sub(start.elapsed().as_millis() as u64)
                                .max(2),
                        );
                    }
                })
            },
        )
    });
}
pub fn frame(u: &Studio, d: &Deck) -> bool {
    if u.get_page() != 2 {
        return false;
    }
    VIEW.with_borrow_mut(|v| {
        let now = Instant::now();
        let dt = v
            .last
            .map_or(0., |prev| (now - prev).as_secs_f32().min(0.12));
        let first = v.last.is_none();
        v.last = Some(now);
        let p = d.playback_time();
        if !d.playing() && p != v.last_time {
            v.reader.redraw = true;
        }
        let duration = d
            .current()
            .or(d.preview())
            .map(|i| d.tracks[i].seconds)
            .unwrap_or_default();
        if (p - v.last_time).abs() > 2.0 && !first {
            v.reader.hold = 0.;
        }
        v.last_time = p;
        time_labels(u, d, p, duration);
        let pic = u.get_cover();
        let changed = v.pic.as_ref() != Some(&pic);
        let still = u.get_still();
        if changed {
            v.field.change(
                &pic,
                first || still || v.pic.as_ref().is_none_or(|p| p.size().width == 0),
            );
            v.pic = Some(pic);
        }
        v.next_color += dt;
        let playing = d.playing() && !still;
        if first || changed || ((v.field.moving() || playing) && v.next_color >= 0.048) {
            let level = d
                .audio
                .as_ref()
                .map(|a| f32::from_bits(a.level.load(Ordering::Relaxed)))
                .unwrap_or_default();
            u.set_field(v.field.render(v.next_color, level, playing));
            v.next_color = 0.;
        }
        let captions = u.get_has_lyrics() && u.get_show_words() && !u.get_panel();
        let busy = if captions {
            v.reader
                .paint(u, d, p + d.s.lyric_offset as f32 / 1000., dt)
        } else {
            v.reader.invalid = true;
            false
        };
        busy || v.field.moving()
    })
}
pub fn bind(u: &Studio) {
    let weak = u.as_weak();
    u.on_reader(move |key, y| {
        if let Some(u) = weak.upgrade() {
            let index = VIEW.with_borrow_mut(|v| v.reader.event(&key, y));
            if let Some(i) = index {
                crate::dispatch(&u, "verse", i as i32)
            }
            request(&u);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn springs_preserve_order_and_converge_after_a_stall() {
        let mut front = RowMotion {
            y: 200.,
            ..Default::default()
        };
        let mut next = RowMotion {
            y: 300.,
            ..Default::default()
        };
        for dt in [0.016, 0.017, 0.180]
            .into_iter()
            .chain(std::iter::repeat_n(0.016, 160))
        {
            front.slide(100., 17.8, dt);
            next.slide(200., 16.1, dt);
            assert!(next.y - front.y > 98. && front.y >= 99.);
        }
        assert_eq!((front.y, front.v, next.y, next.v), (100., 0., 200., 0.));
    }
    #[test]
    fn scroll_changes_the_reading_anchor_only_click_requests_seek() {
        let mut r = Reader {
            scale: 1.5,
            fs: 40.,
            last: Some(1),
            ..Default::default()
        };
        for center in [80., 170., 260.] {
            r.layout.push(Metrics {
                height: 50.,
                main: 50.,
                center,
            });
            r.motion.push(RowMotion {
                y: center,
                ..Default::default()
            });
        }
        assert!(r.event("scroll", -600.).is_none());
        assert_eq!(r.manual, 260.);
        assert_eq!(r.last, Some(1));
        assert!(r.event("scroll", 600.).is_none());
        assert_eq!(r.manual, 80.);
        assert!(r.hold > 0.);
        assert!(r.event("click", 0.).is_none());
        assert_eq!(r.event("click", 170.), Some(2));
        assert_eq!(r.hold, 0.);
    }
}
