//! Navigate an actual offline marketplace snapshot. Do not download or request
//! network access. The only operation is enabling an already installed engine.
use super::folders::click;
use super::*;

const REQUESTER: &str = "aggregate-lyrics";
const DEPENDENCY: &str = "javascript";

pub(super) fn run(u: &Studio) {
    assert!(home().join("test-ui.flag").is_file());
    assert!(!plugins::has(plugins::Kind::Javascript));
    let index = std::fs::read(home().join("example-index.json")).unwrap();
    let notice = market::replace_index(&plugins::Store::local(), &index).unwrap();
    dispatch(u, "page", 15);
    until(
        u,
        160,
        |u| !u.get_installing(),
        move |u| {
            u.set_market_open(true);
            u.set_addon_notice(notice.into());
            extensions::manage(u, "reload".into(), String::new(), String::new(), None);
            until(
                u,
                160,
                |u| !u.get_installing() && u.get_addons().row_count() > 1,
                |u| {
                    after(u, 220, select);
                },
            );
        },
    );
}

fn select(u: &Studio) {
    let size = u.window().size().to_logical(u.window().scale_factor());
    let side = (size.width * 0.19).round().clamp(197., 238.);
    let width = (size.width - side - 82.).min(804.);
    let left = side + 31. + ((size.width - side - 62. - width) * 0.5).floor();
    let right = left + width;
    let catalog = u.get_addons();
    let rows = u.invoke_filter_addons(catalog.clone(), "".into(), 0);
    assert_eq!(rows.iter().filter(|p| p.id == REQUESTER).count(), 1);
    assert!(rows.iter().all(|p| p.id == p.key));
    // The published index has two versions of this plugin. An older pin
    // remains a valid dependency destination without duplicating search rows.
    let historical = catalog
        .iter()
        .find(|p| p.id == REQUESTER && p.key != p.id)
        .unwrap();
    let detail = u.invoke_filter_addons(catalog, historical.key.clone(), -1);
    assert_eq!(detail.row_count(), 1);
    assert_eq!(detail.row_data(0).unwrap().key, historical.key);
    let app = rows
        .iter()
        .position(|p| p.id == REQUESTER)
        .expect("missing marketplace sample");
    let entry = rows.row_data(app).unwrap();
    assert!(entry.blocked && entry.related.row_count() == 1);
    assert_eq!(entry.related.row_data(0).unwrap().key, DEPENDENCY);
    let choices = rows.iter().find(|p| p.id == "translation").unwrap().related;
    assert!(choices.row_count() > 1 && choices.iter().any(|x| x.key == "lyrics"));
    let engine = rows.iter().find(|p| p.id == DEPENDENCY).unwrap();
    assert!(engine.installed && !engine.enabled && !engine.repair && !engine.blocked);
    shot(u, "market");
    click(u, left + 106., 166. + 76. * app as f32);
    after(u, 160, move |u| {
        shot(u, "required");
        click(u, right - 66., 175.);
        after(u, 160, move |u| {
            shot(u, "engine");
            click(u, right - 66., 175.);
            until(
                u,
                160,
                |u| !u.get_installing() && plugins::has(plugins::Kind::Javascript),
                move |u| {
                    let updated = u.get_addons().iter().find(|p| p.id == REQUESTER).unwrap();
                    assert!(!updated.blocked && !updated.installed);
                    click(u, left + 53., 95.);
                    after(u, 220, move |u| alternatives(u, left, right));
                },
            );
        });
    });
}

fn alternatives(u: &Studio, left: f32, right: f32) {
    shot(u, "resolved");
    assert_eq!(plugins::current().len(), 1);
    assert!(plugins::current().iter().all(|p| p.active()));
    click(u, left + 53., 95.);
    after(u, 160, move |u| {
        let i = u
            .invoke_filter_addons(u.get_addons(), "".into(), 0)
            .iter()
            .position(|p| p.id == "translation")
            .unwrap();
        click(u, left + 90., 166. + i as f32 * 76.);
        after(u, 160, move |u| {
            click(u, right - 66., 175.);
            after(u, 170, move |u| {
                shot(u, "providers");
                click(u, right - 120., 235.);
                after(u, 210, |u| {
                    shot(u, "alternative");
                    assert_eq!(plugins::current().len(), 1);
                    complete();
                });
            });
        });
    });
}
