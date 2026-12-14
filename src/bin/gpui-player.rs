#![windows_subsystem = "windows"]
use gpui::{prelude::*, *};
use side_b::{deck::*, jewel, media};
use std::{sync::Arc, time::Duration};
struct Player {
    deck: Deck,
    photo: Option<image::RgbImage>,
    key: Option<usize>,
    case: Option<Arc<RenderImage>>,
    mouse: (f32, f32),
    dirty: bool,
}
impl Player {
    fn action(&mut self, k: &str, i: i32, cx: &mut Context<Self>) {
        if let Err(e) = self.deck.action(k, i) {
            self.deck.error = e.to_string()
        }
        cx.notify()
    }
    fn button(
        &self,
        text: &str,
        key: &'static str,
        n: i32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .cursor_pointer()
            .child(text.to_string())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |v, _, _, cx| v.action(key, n, cx)),
            )
    }
}
impl Render for Player {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sz = w.viewport_size();
        let wide = f32::from(sz.width);
        let d = &self.deck;
        if d.preview() != self.key {
            self.key = d.preview();
            self.photo = self.key.and_then(|i| media::cover(&d.tracks[i].path));
            self.dirty = true
        }
        if self.dirty {
            if let Some(old) = self.case.take() {
                let _ = w.drop_image(old);
            }
            let mut pic = jewel::render(self.photo.as_ref(), self.mouse.0, self.mouse.1);
            for p in pic.pixels_mut() {
                p.0.swap(0, 2)
            }
            self.case = Some(Arc::new(RenderImage::new(vec![image::Frame::new(pic)])));
            self.dirty = false;
        }
        let pink = rgb(0xfa486e);
        let cream = rgb(0xf8f7d6);
        let mut rows = div().flex().flex_col().w(px(wide * 0.47));
        for j in -2..4i32 {
            let idx = d.focus as i32 + j;
            let mut item = div().h(px(69.)).flex().items_center().overflow_hidden();
            if let Some(id) = d.view.get(idx as usize) {
                let t = &d.tracks[*id];
                item = item
                    .child(
                        div()
                            .w(px(75.))
                            .text_size(px(if j == 0 { 38. } else { 24. }))
                            .font_weight(FontWeight::BLACK)
                            .child(format!("{:02}", idx + 1)),
                    )
                    .child(
                        div()
                            .when(j == 0, |e| e.bg(rgb(0x191619)).text_color(cream))
                            .px_2()
                            .text_size(px(if j == 0 { 24. } else { 18. }))
                            .whitespace_nowrap()
                            .child(format!("//  {}", t.title)),
                    )
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, _, _, cx| s.action("play", idx, cx)),
                    )
            }
            rows = rows.child(item)
        }
        let now = d
            .current()
            .map(|i| d.tracks[i].title.clone())
            .unwrap_or("SIDE B  /  LOCAL AUDIO".into());
        div()
            .size_full()
            .bg(cream)
            .p_6()
            .text_color(pink)
            .flex()
            .flex_col()
            .justify_between()
            .on_scroll_wheel(cx.listener(|s, e: &ScrollWheelEvent, _, cx| {
                s.action(
                    "step",
                    if e.delta.pixel_delta(px(20.)).y > px(0.) {
                        -1
                    } else {
                        1
                    },
                    cx,
                )
            }))
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                s.mouse = (
                    f32::from(e.position.x) / wide * 2. - 1.,
                    f32::from(e.position.y) / f32::from(sz.height) * 2. - 1.,
                );
                s.dirty = true;
                cx.notify()
            }))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(23.))
                    .font_weight(FontWeight::BOLD)
                    .child(format!(
                        "SIDE B    /    SONG SELECT     +     {:03}",
                        d.view.len()
                    ))
                    .child("01    //    GPUI"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(rows)
                    .child(
                        img(self.case.clone().unwrap())
                            .size(px((wide * 0.42).min(f32::from(sz.height) * 0.70))),
                    ),
            )
            .child(
                div().child(d.error.clone()).child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(format!("RADIO    //   {now}     {}", clock(d.s.pos)))
                        .child(
                            div()
                                .flex()
                                .bg(pink)
                                .text_color(cream)
                                .child(self.button("PREV", "next", -1, cx))
                                .child(self.button(
                                    if d.playing() { "PAUSE" } else { "PLAY" },
                                    "toggle",
                                    0,
                                    cx,
                                ))
                                .child(self.button("NEXT", "next", 1, cx)),
                        ),
                ),
            )
    }
}
fn main() {
    if std::env::var_os("SIDEB_HOME").is_none() {
        let base = home().join("gpui");
        std::fs::create_dir_all(&base).unwrap();
        unsafe { std::env::set_var("SIDEB_HOME", base) }
    }
    Application::new().run(|cx| {
        cx.on_window_closed(|cx| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(1120.), px(690.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| {
                cx.new(|cx| {
                    let mut deck = Deck::new();
                    if std::env::args().any(|x| x == "--bench") {
                        cx.spawn(async move |_, cx| {
                            Timer::after(Duration::from_millis(1)).await;
                            let _ = std::fs::write(home().join("ready"), "ok");
                            Timer::after(Duration::from_millis(2250)).await;
                            let _ = cx.update(|cx| cx.quit());
                        })
                        .detach();
                    }
                    if deck.tracks.is_empty() {
                        let t = scan(deck.s.roots.clone(), vec![]);
                        deck.install(t)
                    }
                    cx.spawn(async move |weak, cx| {
                        loop {
                            Timer::after(Duration::from_millis(350)).await;
                            if weak
                                .update(cx, |s: &mut SelfPlayer, cx| {
                                    if s.deck.playing() {
                                        if let Err(e) = s.deck.tick() {
                                            s.deck.error = e.to_string()
                                        }
                                        cx.notify()
                                    }
                                })
                                .is_err()
                            {
                                break;
                            }
                        }
                    })
                    .detach();
                    Player {
                        deck,
                        photo: None,
                        key: None,
                        case: None,
                        mouse: (0., 0.),
                        dirty: true,
                    }
                })
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
type SelfPlayer = Player;
