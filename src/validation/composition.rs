//! Native, isolated probe. All modifications stay within the fixture home.
use super::*;
use plugins::Store;
use slint::Global;

fn cells(u: &Studio, prefix: &str) -> usize {
    u.get_inline_blocks()
        .iter()
        .filter(|b| b.action.starts_with(prefix))
        .count()
}
fn toggle(id: &str, enabled: bool) {
    Store::local().enable(id, enabled).unwrap();
}
fn mark_state(name: &str) {
    std::fs::write(home().join("phase"), name).unwrap();
}
pub(super) fn run(u: &Studio) {
    assert!(home().join("test-ui.flag").is_file());
    assert!(!plugins::has(plugins::Kind::Javascript));
    assert!(side_b::provider::active("folder-mount").is_some());
    assert!(u.get_nav_custom() && ui::Skin::get(u).get_dark());
    assert!(ui::Skin::get(u).get_dark_side());
    assert_eq!(cells(u, "cmd:quick-controls."), 3);
    assert_eq!(u.get_inline_blocks().row_count(), 4);
    assert_eq!(u.get_inline_blocks().row_data(3).unwrap().bind, "volume");
    assert_eq!(u.get_key_names().row_count(), actions::CORE.len() + 3);
    assert!(u.get_mini_commands() && u.get_player_commands());
    assert!(u.get_key_note().is_empty(), "{}", u.get_key_note());
    shot(u, "theme");
    let mode = u.get_mode();
    u.invoke_inline_event("cmd:quick-controls.mode".into(), "".into());
    assert_ne!(u.get_mode(), mode);
    let mode = u.get_mode();
    assert!(u.invoke_shortcut("m".into(), true, true, false, false));
    assert_ne!(u.get_mode(), mode);
    // User override must survive a dependency outage and a hot remount.
    u.invoke_configure_key((actions::CORE.len() as i32 + 2) * 2);
    assert!(u.invoke_shortcut("b".into(), true, true, false, false));
    assert!(!u.invoke_shortcut("m".into(), true, true, false, false));
    u.invoke_command_menu("mini".into());
    assert!(u.get_command_items().row_count() >= 2);
    u.set_drawer(false);
    dispatch(u, "nav", 3);
    after(u, 320, |u| {
        shot(u, "library");
        dispatch(u, "nav", 7);
        toggle("javascript", true);
        until(
            u,
            150,
            |u| cells(u, "event:native-panel:detail") == 1,
            merged,
        );
    });
}
fn merged(u: &Studio) {
    assert_eq!(u.get_inline_blocks().row_count(), 7);
    assert_eq!(u.get_ui_choices().row_count(), 2);
    let first = u.get_ui_choices().row_data(0).unwrap();
    let chosen = first.options.row_data(1).unwrap();
    u.invoke_choose_owner(first.slot.clone(), "removed".into());
    assert!(!home().join("ui-owners.json").exists());
    dispatch(u, "page", 15);
    after(u, 540, move |u| {
        let width = u
            .window()
            .size()
            .to_logical(u.window().scale_factor())
            .width;
        let x = width * 0.60;
        folders::click(u, x, 180.);
        after(u, 250, move |u| {
            shot(u, "owner-options");
            folders::click(u, x, 259.);
            let selected = u.get_ui_choices().row_data(0).unwrap();
            assert_eq!(selected.options.row_data(0).unwrap().key, chosen.key);
            dispatch(u, "settings-back", 0);
            dispatch(u, "nav", 7);
            after(u, 380, move |u| verify_choice(u, chosen));
        });
    });
}

fn verify_choice(u: &Studio, chosen: OwnerOption) {
    let selected = u.get_ui_choices().row_data(0).unwrap();
    assert_eq!(selected.options.row_data(0).unwrap().key, chosen.key);
    assert!(home().join("ui-owners.json").exists());
    mark_state("mounted");
    after(u, 350, |u| {
        shot(u, "merged");
        mark_state("interaction");
        u.invoke_inline_event("event:native-panel:detail".into(), "true".into());
        until(
            u,
            120,
            |u| u.get_inline_blocks().row_count() == 9,
            |u| {
                shot(u, "expanded");
                toggle("quick-controls", false);
                until(u, 120, |u| cells(u, "cmd:quick-controls.") == 0, suspended);
            },
        );
    });
}
fn suspended(u: &Studio) {
    assert_eq!(u.get_inline_blocks().row_count(), 5);
    assert_eq!(u.get_key_names().row_count(), actions::CORE.len());
    assert!(!u.get_mini_commands());
    assert!(!u.invoke_shortcut("b".into(), true, true, false, false));
    assert!(
        plugins::current()
            .iter()
            .any(|p| p.info.id == "dependent" && p.enabled && !p.active())
    );
    let mode = u.get_mode();
    u.invoke_extension_command("cmd:quick-controls.mode".into());
    assert_eq!(u.get_mode(), mode);
    toggle("quick-controls", true);
    until(
        u,
        120,
        |u| u.get_inline_blocks().row_count() == 9,
        |u| {
            let mode = u.get_mode();
            assert!(u.invoke_shortcut("b".into(), true, true, false, false));
            assert_ne!(u.get_mode(), mode);
            assert!(
                u.get_inline_blocks()
                    .iter()
                    .any(|b| b.kind == "switch" && b.value == "true")
            );
            shot(u, "restored");
            let info = u.invoke_addon_details("native-panel".into());
            assert!(info.contains("调用") && info.contains("排队"), "{info}");
            assert!(
                u.invoke_addon_details("quick-controls".into())
                    .contains("原生声明")
            );
            mark_state("idle");
            after(u, 5600, |u| {
                mark_state("cold");
                u.invoke_inline_event("event:native-panel:detail".into(), "false".into());
                until(
                    u,
                    120,
                    |u| u.get_inline_blocks().row_count() == 7,
                    |u| {
                        toggle("javascript", false);
                        until(
                            u,
                            120,
                            |u| u.get_inline_blocks().row_count() == 4,
                            |u| {
                                assert!(u.get_nav_custom());
                                assert!(ui::Skin::get(u).get_dark());
                                assert!(u.get_widget_key().is_empty());
                                mark_state("retired");
                                after(u, 350, |_| complete());
                            },
                        );
                    },
                );
            });
        },
    );
}
