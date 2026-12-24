//! The now-playing view owns no player. Its clock is read directly from Deck.
mod field;
#[path = "listen/type.rs"]
mod lettering;
mod painter;
use crate::{APP, Studio};
use lettering::{Canvas, Ink, Metrics, Style, Typesetter};
use side_b::deck::Deck;
use slint::{ComponentHandle, Gray8Pixel, Image, SharedPixelBuffer, Timer};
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
    cache: HashMap<usize, std::sync::Arc<Ink>>,
    plates: HashMap<usize, (painter::PaintKey, painter::Plate)>,
    software: bool,
    width: usize,
    height: usize,
    fs: f32,
    full_rows: Vec<Metrics>,
    drawer: f32,
    rev: u64,
    scale: f32,
    hover: Option<f32>,
    manual: f32,
    hold: f32,
    clarity: f32,
    last: Option<usize>,
    redraw: bool,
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
            "click" | "context" => {
                for (idx, (row, m)) in self.motion.iter().zip(&self.layout).enumerate() {
                    if m.main > 0. && (y - row.y).abs() < m.height / 2. + self.fs * 0.35 {
                        if key == "click" {
                            self.hold = 0.;
                            self.redraw = true;
                        }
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
}

#[derive(Default)]
struct View {
    reader: painter::Pipe,
    field: field::Field,
    last: Option<Instant>,
    smooth: f32,
    was_playing: bool,
    pic: Option<Image>,
    art_path: Option<String>,
    resolution: u32,
    last_time: f32,
}
thread_local! {
 static VIEW:RefCell<View>=RefCell::new(View::default());
}
fn stamp(time: f32) -> slint::SharedString {
    let t = time as usize;
    format!("{}:{:02}", t / 60, t % 60).into()
}
pub fn time_labels(u: &Studio, d: &Deck, time: f32, duration: f32) {
    if crate::hooks::needs_line() && u.get_page() != 4 {
        mini_clock(u, d);
    }
    let previous = u.get_duration_s();
    let old = u.get_position() * previous;
    u.set_duration_s(duration);
    if time as u32 != old as u32 || u.get_elapsed().is_empty() {
        u.set_elapsed(stamp(time));
    }
    if previous != duration
        || (duration - time) as i32 != (duration - old) as i32
        || u.get_rest().is_empty()
    {
        u.set_rest(format!("−{}", stamp((duration - time).max(0.))).into());
    }
    u.set_position((time / duration.max(1.)).clamp(0., 1.));
    u.set_playing(d.playing());
}
// Only retain a large image for the track on screen. Late worker results are
// ignored when the queue moves on or the listener has returned to the library.
fn artwork(u: &Studio, path: Option<&str>) {
    // Work in physical pixels. Keep extra sampling headroom for the cover
    // transition and reuse a larger decode when the user shrinks the window.
    let viewport = u.window().size();
    let limit =
        ((viewport.width as f32 * 0.37).min(viewport.height as f32 * 0.42) * 1.6).ceil() as u32;
    let limit = (limit.div_ceil(128) * 128).clamp(512, 1440);
    let new = VIEW.with_borrow_mut(|v| {
        if v.art_path.as_deref() == path && v.resolution >= limit {
            return false;
        }
        v.resolution = limit;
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
        let pixels = crate::library_ui::cover_pixels(&path, limit);
        let _ = weak.upgrade_in_event_loop(move |u| {
            if u.get_page() != 2
                || !VIEW
                    .with_borrow(|v| v.art_path.as_ref() == Some(&path) && v.resolution == limit)
            {
                return;
            }
            let next = pixels.map(Image::from_rgba8).unwrap_or_default();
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
                    if let Some(u) = weak.upgrade()
                        && u.get_dissolve() >= 0.99
                    {
                        u.set_outgoing(Image::default())
                    }
                });
            }
            u.set_large_art(next);
        });
    });
}
// The SDK sheet has no PartialEq. Compare only on reload, never per frame.
fn same_sheet(a: &lyric_api::Sheet, b: &lyric_api::Sheet) -> bool {
    a.plain == b.plain
        && a.cues.len() == b.cues.len()
        && a.cues.iter().zip(&b.cues).all(|(x, y)| {
            x.start == y.start
                && x.end == y.end
                && x.text == y.text
                && x.secondary == y.secondary
                && x.right == y.right
                && x.backing == y.backing
                && x.dots == y.dots
                && x.words.len() == y.words.len()
                && x.words
                    .iter()
                    .zip(&y.words)
                    .all(|(a, b)| a.bytes == b.bytes && a.start == b.start && a.end == b.end)
        })
}

/// Request tokens cancel stale reads. Only a change to the displayed sheet
/// should invalidate the painter, including during a library rescan.
pub fn read_sheet(u: &Studio, d: &mut Deck, id: Option<usize>) {
    read_lyrics(u, d, id, false)
}

pub fn reload_cache(u: &Studio, d: &mut Deck, id: Option<usize>) {
    read_lyrics(u, d, id, true)
}

fn read_lyrics(u: &Studio, d: &mut Deck, id: Option<usize>, cached_only: bool) {
    if d.lyric_id != id && u.get_lyric_tools() {
        u.set_song_menu(false);
        u.set_lyric_tools(false);
    }
    let token = side_b::lyrics::invalidate();
    let track = id
        .and_then(|i| d.tracks.get(i))
        .filter(|_| u.get_can_read());
    let refreshing = track.is_some() && d.lyric_id == id && !d.sheet.cues.is_empty();
    if !refreshing {
        d.revision = d.revision.wrapping_add(1);
        d.sheet = Default::default();
        u.set_verses(slint::ModelRc::default());
    }
    d.lyric_note.clear();
    d.lyric_online = false;
    u.set_matching(false);
    u.set_sheet_note("".into());
    d.lyric_id = id;
    let Some(t) = track else { return };
    let rev = d.revision;
    let track = t.clone();
    let manual = d.s.lyric_files.get(&t.path).cloned();
    let directory = d.s.lyric_directory.clone();
    let online =
        (!t.offline && d.current() == id && (d.playing() || matches!(u.get_page(), 2 | 4)))
            .then_some(token);
    let cached_only = cached_only || d.lyrics_cleared == id;
    d.lyric_online = cached_only || online.is_some();
    d.lyric_note = "正在匹配时间轴…".into();
    u.set_matching(true);
    let w = u.as_weak();
    std::thread::spawn(move || {
        let deliver = |sheet: lyric_api::Sheet, note: String, previewed: bool| {
            let expected = rev.wrapping_add(u64::from(previewed));
            let _ = w.upgrade_in_event_loop(move |u| {
                APP.with_borrow_mut(|a| {
                    let d = &mut a.d;
                    if !side_b::lyrics::is_current_request(token)
                        || d.revision != expected
                        || d.lyric_id != id
                        || d.current_or_preview() != id
                    {
                        return;
                    }
                    d.lyric_note = note;
                    u.set_matching(false);
                    u.set_sheet_note(d.lyric_note.as_str().into());
                    if !previewed
                        && !sheet.cues.is_empty()
                        && let Some(i) = id
                    {
                        d.tracks[i].sidecar = true;
                        d.refresh_lyric_filter();
                    }
                    if !previewed && !refreshing || !same_sheet(&d.sheet, &sheet) {
                        if sheet.cues.is_empty() {
                            u.set_verses(slint::ModelRc::default());
                        }
                        d.sheet = sheet;
                        d.revision = d.revision.wrapping_add(1);
                    }
                    crate::hooks::notify(&u, d, None);
                    if u.get_page() == 4 {
                        mini_clock(&u, d);
                    } else if u.get_page() == 2 {
                        sync(&u, d);
                    }
                })
            });
        };
        if cached_only {
            let (sheet, note) =
                side_b::lyrics::resolve_cached(&track, manual.as_ref(), &directory, token);
            deliver(sheet, note, false);
            return;
        }
        let mut previewed = false;
        let (sheet, note) = side_b::lyrics::resolve_progressive(
            &track,
            manual.as_ref(),
            &directory,
            online,
            |sheet, status| {
                if !refreshing {
                    deliver(sheet.clone(), status.to_owned(), false);
                    previewed = true;
                }
            },
        );
        deliver(sheet, note, previewed);
    });
}
// Both players anchor on the same lyric onset. A seek into an interlude
// resolves from the timeline, never from stale state on the previous frame.
fn lyric_index(sheet: &lyric_api::Sheet, at: f32) -> Option<usize> {
    if sheet.plain {
        return None;
    }
    let next = sheet.cues.partition_point(|line| line.start <= at);
    sheet.cues[..next]
        .iter()
        .rposition(|line| !line.dots && !line.text.trim().is_empty())
}
fn mini_lines(sheet: &lyric_api::Sheet, at: f32) -> (&str, &str) {
    lyric_index(sheet, at).map_or(("", ""), |i| {
        let line = &sheet.cues[i];
        (&line.text, &line.secondary)
    })
}

#[test]
fn mini_holds_both_languages_until_the_next_line() {
    use lyric_api::{Cue, Sheet};
    let mut sheet = Sheet {
        plain: false,
        cues: vec![
            Cue {
                start: 1.,
                end: 2.,
                text: "first".into(),
                secondary: "第一句".into(),
                ..Default::default()
            },
            Cue {
                start: 2.1,
                end: 3.,
                dots: true,
                text: "...".into(),
                ..Default::default()
            },
            Cue {
                start: 3.,
                end: 4.,
                text: " ".into(),
                ..Default::default()
            },
            Cue {
                start: 4.,
                end: 5.,
                text: "next".into(),
                ..Default::default()
            },
        ],
    };
    assert_eq!(mini_lines(&sheet, 0.99), ("", ""));
    for at in [1., 2., 2.3, 3.99] {
        assert_eq!(mini_lines(&sheet, at), ("first", "第一句"));
    }
    assert_eq!(mini_lines(&sheet, 4.), ("next", ""));
    assert_eq!(mini_lines(&sheet, 8.), ("next", ""));
    assert_eq!(mini_lines(&sheet, 2.5), ("first", "第一句"));
    sheet.plain = true;
    assert_eq!(mini_lines(&sheet, 4.), ("", ""));
}
pub fn mini_clock(u: &Studio, d: &Deck) {
    let (line, second) = mini_lines(
        &d.sheet,
        d.playback_time() + d.s.lyric_offset as f32 / 1000.,
    );
    if u.get_mini_line().as_str() != line {
        u.set_mini_line(line.into());
    }
    if u.get_mini_secondary().as_str() != second {
        u.set_mini_secondary(second.into());
    }
}
pub fn sync(u: &Studio, d: &mut Deck) {
    let id = d.current_or_preview();
    if u.get_can_read()
        && (matches!(u.get_page(), 2 | 4) || d.playing())
        && (d.lyric_id != id
            || !d.lyric_online
                && d.current().is_some_and(|i| !d.tracks[i].offline)
                && (d.sheet.cues.is_empty() || d.sheet.plain || !d.sheet.bilingual())
                && !u.get_matching())
    {
        read_sheet(u, d, id);
    }
    if u.get_page() == 4 {
        mini_clock(u, d);
    }
    if u.get_page() != 2 {
        if VIEW.with_borrow(|v| v.last.is_some()) {
            let weak = u.as_weak();
            // The same live layers animate back to the dock. Release large
            // buffers only when the reverse animation has settled.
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
        }
        return;
    }
    u.set_sheet_note(d.lyric_note.as_str().into());
    let track = id.and_then(|i| d.tracks.get(i));
    artwork(u, track.map(|t| t.path.as_str()));
    u.set_performer(
        track
            .map(side_b::deck::performer)
            .unwrap_or_default()
            .into(),
    );
    let has_lyrics = !d.sheet.cues.is_empty();
    u.set_has_lyrics(has_lyrics);
    if !u.get_matching() {
        u.set_lyrics_column(has_lyrics);
    }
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
        v.reader.event("reset", 0.);
    });
    request(u)
}
pub fn request(u: &Studio) {
    if u.get_page() == 2 && u.window().is_visible() && !u.window().is_minimized() {
        u.window().request_redraw()
    }
}
// Share one capped presentation clock across the player and all UI motion.
pub fn connect(u: &Studio, validating: bool) {
    use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent};
    let weak = u.as_weak();
    let mut pacer = crate::cadence::Pacer::new(weak.clone());
    #[cfg(windows)]
    let mut chrome_state = None;
    let mut display = Instant::now()
        .checked_sub(Duration::from_secs(3))
        .unwrap_or_else(Instant::now);
    let mut file_drop = crate::drop_files::FileDrop::default();
    // Some platforms also report a fully covered window. Loss of focus
    // alone must not pause a player still visible on a second monitor.
    let mut occluded = false;
    let mut pointer = None;
    let mut pressed = false;
    let mut surface_changed = false;
    let art_resize = Timer::default();
    #[cfg(windows)]
    let settle = Timer::default();
    u.window().on_winit_window_event(move |window, event| {
        if let Some(u) = weak.upgrade() {
            file_drop.handle(&u, event);
            let update = match event {
                WindowEvent::CursorMoved { position, .. } => {
                    pointer = Some((position.x as f32, position.y as f32));
                    true
                }
                WindowEvent::CursorLeft { .. } if pressed => {
                    pointer = None;
                    true
                }
                WindowEvent::CursorLeft { .. } | WindowEvent::Focused(false) => {
                    pointer = None;
                    pressed = false;
                    true
                }
                WindowEvent::MouseInput {
                    state,
                    button: slint::winit_030::winit::event::MouseButton::Left,
                    ..
                } => {
                    pressed = state.is_pressed();
                    true
                }
                _ => false,
            };
            // Only cross a binding boundary when the pointer changes zones.
            // A captured slider must stay visible even outside its hover area.
            if matches!(event, WindowEvent::Resized(_) | WindowEvent::Focused(false)) {
                u.set_hover_zone(0);
            } else if update && !pressed {
                let zone = if u.get_page() == 2 {
                    let scale = window.scale_factor();
                    let size = window.size().to_logical(scale);
                    match pointer.map(|(x, y)| (x / scale, y / scale)) {
                        Some((x, y)) if x < 196. && y < 94. => 1,
                        Some((x, y)) if x > size.width - 248. && y < 94. => 2,
                        Some((x, y)) if x > size.width - 190. && y > size.height - 98. => 3,
                        _ => 0,
                    }
                } else {
                    0
                };
                if zone != u.get_hover_zone() {
                    u.set_hover_zone(zone);
                }
            }
            if update {
                let pos = pointer
                    .filter(|_| !u.get_still())
                    .map(|(x, y)| (x, y, pressed));
                if i_slint_renderer_skia::liquid::pointer(pos) {
                    window.request_redraw();
                }
            }
            if let WindowEvent::Resized(size) = event {
                if u.get_page() == 2 && !window.is_minimized() {
                    let player = u.as_weak();
                    art_resize.start(
                        slint::TimerMode::SingleShot,
                        Duration::from_millis(200),
                        move || {
                            if let Some(u) = player.upgrade().filter(|u| u.get_page() == 2) {
                                let path = VIEW.with_borrow(|v| v.art_path.clone());
                                if path.is_some() {
                                    artwork(&u, path.as_deref())
                                }
                            }
                        },
                    );
                }
                let regular = u.get_page() != 4
                    && !window.is_fullscreen()
                    && !window.is_maximized()
                    && !window.is_minimized()
                    && window.with_winit_window(|w| !w.is_maximized() && w.fullscreen().is_none())
                        == Some(true);
                if regular {
                    let normal = slint::PhysicalSize::new(size.width, size.height)
                        .to_logical(window.scale_factor());
                    if normal.width >= 929. && normal.height >= 609. {
                        APP.with(|a| {
                            if let Ok(mut a) = a.try_borrow_mut() {
                                a.previous = normal;
                            }
                        });
                    }
                }
                // A resized swap chain must receive a frame at its new pixel size.
                surface_changed = size.width > 0 && size.height > 0;
                if surface_changed {
                    // A static page stops drawing before the renderer can retire
                    // the old swap chain. Coalesce a drag into one final present.
                    #[cfg(windows)]
                    {
                        let weak = weak.clone();
                        settle.start(
                            slint::TimerMode::SingleShot,
                            Duration::from_millis(1250),
                            move || {
                                if let Some(ui) = weak.upgrade() {
                                    let window = ui.window();
                                    if window.is_visible() && !window.is_minimized() {
                                        window.request_redraw();
                                    }
                                }
                            },
                        );
                    }
                    window.request_redraw();
                }
            }
            if let WindowEvent::Focused(active) = event {
                u.set_window_focused(*active);
            }
            match event {
                WindowEvent::Occluded(true) => occluded = true,
                WindowEvent::Occluded(false) | WindowEvent::Focused(true) if occluded => {
                    occluded = false;
                    window.request_redraw();
                }
                _ => {}
            }
            #[cfg(windows)]
            if matches!(
                event,
                WindowEvent::Resized(_)
                    | WindowEvent::Moved(_)
                    | WindowEvent::ScaleFactorChanged { .. }
                    | WindowEvent::Focused(true)
            ) || (chrome_state.is_none() && matches!(event, WindowEvent::RedrawRequested))
            {
                use slint::winit_030::winit::platform::windows::{
                    CornerPreference, WindowExtWindows,
                };
                window.with_winit_window(|w| {
                    // Fill every pixel of the monitor. Physical display corners
                    // are clipped by the device, never by a second window mask.
                    let fill = w.is_maximized() || w.fullscreen().is_some();
                    let next = Some((w.id(), fill));
                    if chrome_state != next {
                        chrome_state = next;
                        w.set_corner_preference(if fill {
                            CornerPreference::DoNotRound
                        } else {
                            CornerPreference::Round
                        });
                        w.set_undecorated_shadow(!fill);
                    }
                });
            }
            if matches!(
                event,
                WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. }
            ) || display.elapsed() > Duration::from_secs(2)
            {
                display = Instant::now();
                let monitor = window.with_winit_window(|w| w.current_monitor()).flatten();
                let hz = monitor
                    .as_ref()
                    .and_then(|m| m.refresh_rate_millihertz())
                    .unwrap_or(0);
                #[cfg(windows)]
                {
                    use slint::winit_030::winit::platform::windows::MonitorHandleExtWindows;
                    let target = monitor.map_or(0, |m| m.hmonitor() as usize);
                    #[cfg(feature = "view-tests")]
                    let target = if validating && std::env::var_os("SIDEB_QA_TIMER").is_some() {
                        0
                    } else {
                        target
                    };
                    pacer.update(hz, target);
                }
                #[cfg(not(windows))]
                pacer.update(hz, 0);
                u.set_display_hz((hz as f32 / 1000.).round() as i32);
            }
            if matches!(event, WindowEvent::RedrawRequested) {
                let start = Instant::now();
                let drawable = !occluded && !window.is_minimized() && window.is_visible();
                if !std::mem::take(&mut surface_changed) && drawable && pacer.too_early(start) {
                    return EventResult::PreventDefault;
                }
                let mut again = false;
                if drawable && u.get_page() == 2 {
                    APP.with_borrow(|a| {
                        let active = frame(&u, &a.d);
                        let reading = u.get_has_lyrics()
                            && u.get_show_words()
                            && !u.get_panel()
                            && !a.d.sheet.plain;
                        again = active
                            || a.d.playing() && !u.get_still() && (u.get_flow() > -2 || reading);
                    });
                    #[cfg(feature = "view-tests")]
                    if validating {
                        crate::validation::record(start.elapsed());
                    }
                }
                if drawable && u.get_page() == 12 && u.get_wall_active() {
                    again = crate::library_ui::wall::frame(&u, start);
                }
                if pacer.arm(start, drawable && (again || window.has_active_animations())) {
                    again = false;
                }
                if again || validating {
                    let weak = weak.clone();
                    // Request the next vsync after Slint clears its pending
                    // redraw bit. Wait for user input when the scene is still.
                    Timer::single_shot(Duration::ZERO, move || {
                        #[cfg(feature = "view-tests")]
                        if validating {
                            crate::validation::draw(start.elapsed());
                        }
                        let _ = start;
                        if again && let Some(u) = weak.upgrade() {
                            request(&u)
                        }
                    });
                }
            }
        }
        EventResult::Propagate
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
        // Device position advances in audio blocks. Interpolate within a
        // block and gently phase-lock to the sink; seeks always snap.
        let raw = d.playback_time();
        let predict = v.smooth + dt * d.speed();
        let p = if !first
            && d.playing()
            && v.was_playing
            && !u.get_still()
            && (raw - predict).abs() < 0.08
        {
            let correction = (raw - predict) * (1. - (-dt * 9.).exp());
            (predict + correction).clamp(v.smooth, (raw + 0.033).max(v.smooth))
        } else {
            raw
        };
        v.was_playing = d.playing();
        v.smooth = p;
        if !d.playing() && p != v.last_time {
            v.reader.redraw = true;
        }
        let duration = d
            .current_or_preview()
            .map(|i| d.tracks[i].seconds)
            .unwrap_or_default();
        if (p - v.last_time).abs() > 2.0 && !first {
            v.reader.event("reset", 0.);
        }
        v.last_time = p;
        time_labels(u, d, p, duration);
        let pic = u.get_cover();
        let changed = !u.get_cover_pending() && v.pic.as_ref() != Some(&pic);
        let still = u.get_still();
        if changed {
            v.field.change(&pic, first || still);
            v.pic = Some(pic);
        }
        let playing = d.playing() && !still && u.get_flow() > -2;
        v.field.rate = match u.get_flow() {
            -1 => 0.52,
            1 => 1.72,
            _ => 1.,
        };
        if first || changed || v.field.moving() || playing {
            let level = d
                .audio
                .as_ref()
                .map(|a| f32::from_bits(a.level.load(Ordering::Relaxed)))
                .unwrap_or_default();
            #[cfg(feature = "view-tests")]
            let begin = Instant::now();
            u.set_field(v.field.render(dt, level, playing, still));
            #[cfg(feature = "view-tests")]
            crate::validation::layer("flow", begin.elapsed());
        }
        let captions = u.get_has_lyrics() && u.get_show_words() && !u.get_panel();
        let busy = if captions && u.get_lyric_lines() == 0 {
            v.reader.paint(u, d, p + d.s.lyric_offset as f32 / 1000.)
        } else {
            v.reader.redraw = true;
            false
        };
        busy || v.field.moving()
    })
}
pub fn bind(u: &Studio) {
    let weak = u.as_weak();
    u.on_reader(move |key, y| {
        if let Some(u) = weak.upgrade() {
            VIEW.with_borrow_mut(|v| v.reader.event(&key, y));
            request(&u);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reload_keeps_identical_lyrics_but_detects_translation_and_word_edits() {
        let a = lyric_api::Sheet {
            plain: false,
            cues: vec![lyric_api::Cue {
                text: "test".into(),
                secondary: "测试".into(),
                words: vec![lyric_api::Word {
                    bytes: 0..4,
                    start: 1.,
                    end: 2.,
                }],
                ..Default::default()
            }],
        };
        let mut b = a.clone();
        assert!(same_sheet(&a, &b));
        b.cues[0].secondary.clear();
        assert!(!same_sheet(&a, &b));
        b = a.clone();
        b.cues[0].words[0].end += 0.1;
        assert!(!same_sheet(&a, &b));
        assert!(!same_sheet(&a, &Default::default()));
    }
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
        let hold = r.hold;
        assert_eq!(r.event("context", 170.), Some(2));
        assert_eq!(r.hold, hold, "a context menu must not resume auto-scroll");
        assert_eq!(r.event("click", 170.), Some(2));
        assert_eq!(r.hold, 0.);
    }
}
