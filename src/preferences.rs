//! UI-independent settings operations. Nothing is enumerated at startup.
use super::*;
use std::sync::atomic::Ordering;

pub(super) fn is_pane(id: i32) -> bool {
    matches!(id, 3 | 5..=8 | 14..=16 | 18)
}

// Keep the audio backend out of the UI thread. A slow enumeration must not
// block playback, a pane change, or an animated transition.
pub(super) fn devices(u: &Studio) {
    if u.get_checking_outputs() {
        return;
    }
    u.set_checking_outputs(true);
    let w = u.as_weak();
    std::thread::spawn(move || {
        let rows = side_b::audio::outputs();
        let _ = w.upgrade_in_event_loop(move |u| {
            let current = u.get_device();
            let mut legacy = false;
            let mut found = current.is_empty();
            let options = rows
                .into_iter()
                .map(|o| {
                    let alias = if !legacy && current == o.name.as_str() {
                        legacy = true;
                        o.name
                    } else {
                        String::new()
                    };
                    found |= o.key == current.as_str() || !alias.is_empty();
                    OutputChoice {
                        key: o.key.into(),
                        label: o.label.into(),
                        legacy: alias.into(),
                    }
                })
                .collect::<Vec<_>>();
            u.set_devices(ModelRc::new(VecModel::from(options)));
            u.set_output_missing(!found);
            u.set_checking_outputs(false);
        });
    });
}

pub(super) const PRESETS: [[i32; 10]; 5] = [
    [0; 10],
    [5, 4, 3, 1, 0, 0, 0, 0, 0, 0],
    [-2, -1, 0, 2, 3, 3, 2, 1, 0, -1],
    [0, 0, 0, -1, -1, 0, 1, 2, 3, 4],
    [3, 2, 1, 0, -1, -1, 0, 1, 2, 3],
];

pub(super) fn preset(eq: &[i32; 10]) -> i32 {
    PRESETS
        .iter()
        .position(|a| a == eq)
        .map_or(-1, |n| n as i32)
}

pub(super) fn equalize(u: &Studio, d: &mut Deck, op: &str, n: i32) {
    let mut index = None;
    match op {
        "eq" => {
            let i = (n as usize) / 100;
            let gain = 12 - n % 100;
            if i >= 10 || !(-12..=12).contains(&gain) || d.s.eq[i] == gain {
                return;
            }
            index = Some(i);
            d.s.eq[i] = gain;
        }
        "eq-preset" => {
            let Some(values) = PRESETS.get(n as usize) else {
                return;
            };
            d.s.eq = *values;
        }
        "flat" => d.s.eq = [0; 10],
        "eq-save" => {
            d.save();
            return;
        }
        _ => return,
    }
    for (g, v) in d.gains.iter().zip(d.s.eq) {
        g.store(v, Ordering::Relaxed)
    }
    u.set_preset(preset(&d.s.eq));
    if let Some(i) = index {
        u.get_eq().set_row_data(i, d.s.eq[i]);
    } else {
        d.save();
        u.set_eq(ModelRc::new(VecModel::from(d.s.eq.to_vec())));
    }
}
