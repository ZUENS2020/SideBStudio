//! Invoke only in an isolated UI test home with trusted SDK example packages.
use super::*;
use plugins::Store;
const ID: &str = "native-panel";
fn install(file: &str) {
    let store = Store::local();
    let info = store.install(&home().join(file)).unwrap();
    assert_eq!(info.id, ID);
    store.enable(ID, true).unwrap();
}
pub(super) fn run(u: &Studio) {
    assert!(home().join("test-ui.flag").is_file());
    assert_eq!(u.get_dock_layout().row_count(), 0);
    install("ui-v1.sbp");
    until(u, 140, |u| u.get_dock_layout().row_count() == 7, opened);
}
fn opened(u: &Studio) {
    assert!(u.get_widget_key().is_empty());
    if home().join("navigation.flag").is_file() {
        assert!(u.get_nav_custom());
        assert_eq!(u.get_lists_rank(), 1);
        assert_eq!(u.get_nav_rows().row_data(1).unwrap().route, 4);
        assert_eq!(u.get_home_label(), "探索");
    }
    assert_eq!(u.get_inline_heading(), "我的主页");
    assert_eq!(u.get_cover_lines(), 2);
    assert_eq!(u.get_lyric_lines(), 3);
    assert_eq!(u.get_custom_rank(), 0);
    assert_eq!(u.get_recent_rank(), 1);
    assert_eq!(u.get_featured_rank(), 2);
    after(u, 400, |u| {
        shot(u, "home");
        u.invoke_inline_event("event:detail".into(), "true".into());
        until(
            u,
            100,
            |u| u.get_inline_blocks().row_count() == 5,
            |u| {
                shot(u, "detail");
                dispatch(u, "nav", 3);
                until(
                    u,
                    80,
                    |u| u.get_inline_heading() == "我的歌曲",
                    |u| after(u, 400, library),
                );
            },
        );
    });
}
fn library(u: &Studio) {
    assert_eq!(u.get_browser(), 1);
    assert_eq!(u.get_inline_lines(), 1);
    assert!(u.get_widget_key().is_empty());
    shot(u, "songs");
    dispatch(u, "nav", 7);
    until(
        u,
        80,
        |u| u.get_inline_heading() == "我的主页",
        |u| {
            install("ui-v2.sbp");
            until(
                u,
                140,
                |u| u.get_inline_heading() == "音乐空间",
                |u| after(u, 400, disable),
            );
        },
    );
}
fn disable(u: &Studio) {
    assert!(!u.get_nav_custom());
    assert_eq!(u.get_featured_rank(), -1);
    assert_eq!(u.get_lyric_lines(), 0);
    assert!(u.get_widget_key().is_empty());
    shot(u, "updated");
    Store::local().enable(ID, false).unwrap();
    until(
        u,
        140,
        |u| u.get_dock_layout().row_count() == 0 && u.get_inline_lines() == 0,
        |u| {
            assert_eq!(
                u.get_lyric_lines() + u.get_cover_lines() + u.get_widget_lines(),
                0
            );
            assert_eq!(u.get_featured_rank(), 0);
            assert_eq!(u.get_recent_rank(), 1);
            assert!(u.get_inline_heading().is_empty());
            shot(u, "restored");
            complete();
        },
    );
}
