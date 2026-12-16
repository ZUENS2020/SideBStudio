//! Exercise visible controls via the isolated window, without a system pointer.
use super::*;
use folders::click;
use slint::platform::WindowEvent;

fn bounds(u: &Studio) -> (f32, f32, f32) {
    let s = u.window().size().to_logical(u.window().scale_factor());
    let side = (s.width * 0.19).clamp(197., 238.);
    let w = (s.width - side - 82.).min(774.);
    let left = side + 31. + ((s.width - side - 62. - w) * 0.5).floor();
    (left, left + w, s.height)
}

pub(super) fn run(u: &Studio) {
    dispatch(u, "nav", 3);
    let (_, _, h) = bounds(u);
    click(u, 72., h - 29.);
    assert_eq!(u.get_page(), 16);
    after(u, 380, general);
}

fn general(u: &Studio) {
    let (l, r, h) = bounds(u);
    let toggle_y = if h < 663. { 324. } else { 338. };
    shot(u, "settings");
    assert_eq!(u.invoke_drop_at(85., 532.), -1);
    click(u, l + 142., 150.);
    assert_eq!(u.get_source_dialog(), 1);
    dispatch(u, "cancel-source", 0);
    assert_eq!(u.get_source_dialog(), 0);
    let was = u.get_folders_collapsed();
    click(u, r - 36., toggle_y);
    assert_ne!(u.get_folders_collapsed(), was);
    assert_eq!(Deck::new().s.folders_collapsed, !was);
    click(u, r - 36., toggle_y);
    click(u, 83., 229.);
    assert_eq!(u.get_page(), 8);
    after(u, 370, |u| {
        until(u, 150, |u| !u.get_checking_outputs(), playback)
    });
}

fn playback(u: &Studio) {
    let (_, r, _) = bounds(u);
    shot(u, "settings-playback");
    let before = u.get_speed();
    click(u, r - 33., 199.);
    assert_ne!(u.get_speed(), before);
    click(u, r - 95., 199.);
    assert_eq!(u.get_speed(), before);
    dispatch(u, "set-mode", 0);
    for expected in ["单曲循环", "随机播放", "顺序播放", "列表循环"] {
        click(u, r - 60., 144.);
        assert_eq!(u.get_mode(), expected);
    }
    click(u, 82., 272.);
    assert_eq!(u.get_page(), 3);
    after(u, 370, equalizer);
}

fn equalizer(u: &Studio) {
    let (l, r, h) = bounds(u);
    assert_eq!(u.get_preset(), 0);
    click(u, r - 217., 116.);
    assert_eq!(u.get_preset(), 2);
    assert_eq!(Deck::new().s.eq, preferences::PRESETS[2]);
    after(u, 260, move |u| {
        shot(u, "settings-equalizer");
        let band = l + 52. + (r - l - 78.) * 0.05;
        let y = 88. + 77. + 55. + ((h - 351.).clamp(220., 345.) - 86.) * 0.25;
        click(u, band, y);
        assert_eq!(u.get_preset(), -1);
        assert_eq!(Deck::new().s.eq[0], 6);
        click(u, r - 52., 48.);
        assert_eq!(u.get_preset(), 0);
        assert_eq!(Deck::new().s.eq, [0; 10]);
        click(u, 82., 315.);
        assert_eq!(u.get_page(), 14);
        after(u, 360, display)
    });
}

fn display(u: &Studio) {
    let (_, r, _) = bounds(u);
    shot(u, "settings-display");
    let motion = u.get_still();
    click(u, r - 36., 150.);
    assert_ne!(u.get_still(), motion);
    click(u, r - 36., 150.);
    assert_eq!(u.get_still(), motion);
    click(u, r - 50., 212.);
    assert_eq!(u.get_flow(), 1);
    click(u, r - 113., 212.);
    assert_eq!(u.get_flow(), 0);
    if u.get_can_read() {
        let show = u.get_translation();
        click(u, r - 36., 325.);
        assert_ne!(u.get_translation(), show);
        click(u, r - 36., 325.);
        assert_eq!(u.get_translation(), show);
    }
    click(u, 82., 367.);
    assert_eq!(u.get_page(), 15);
    after(u, 400, |u| until(u, 180, indexed, plugins_page));
}

fn plugins_page(u: &Studio) {
    shot(u, "settings-plugins");
    assert!(u.get_addons().row_count() > 0);
    let y = 410.
        + 43.
            * (u.get_can_effect() as i32
                + u.get_can_script() as i32
                + u.get_widgets_settings() as i32) as f32;
    click(u, 82., y);
    assert_eq!(u.get_page(), 5);
    after(u, 370, |u| {
        shot(u, "settings-about");
        click(u, 71., 88.);
        assert_eq!(u.get_page(), 1);
        let (_, _, h) = bounds(u);
        click(u, 72., h - 29.);
        assert_eq!(u.get_page(), 16);
        u.window().dispatch_event(WindowEvent::KeyPressed {
            text: slint::platform::Key::Escape.into(),
        });
        assert_eq!(u.get_page(), 1);
        assert_eq!(u.get_heading(), "全部歌曲");
        complete()
    })
}
