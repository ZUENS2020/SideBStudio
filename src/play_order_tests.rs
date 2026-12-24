use super::*;
use crate::media::Track;
use rusqlite::Connection;

fn deck(len: usize) -> Deck {
    let mut d = Deck::load(Connection::open_in_memory().unwrap());
    d.install(
        (0..len)
            .map(|id| Track {
                path: format!("{id}.wav"),
                ..Default::default()
            })
            .collect(),
    );
    d
}

#[test]
fn shuffle_uses_the_visible_queue_in_both_directions_and_across_wrap() {
    let mut d = deck(36);
    let (tx, rx) = std::sync::mpsc::channel();
    d.loader = Some(tx);
    d.play_view(13).unwrap();
    d.s.pos = 16.5;
    assert_eq!(rx.recv().unwrap().id, 13);
    d.set_mode(2);
    assert!(rx.try_recv().is_err());
    let order = d.s.queue.clone();
    assert_eq!(order[0], 13);
    assert_eq!(d.s.pos, 16.5);
    let mut sorted = order.clone();
    sorted.sort();
    assert_eq!(sorted, d.view);
    for n in 1..=order.len() {
        d.skip(1).unwrap();
        assert_eq!(rx.recv().unwrap().id, order[n % order.len()]);
    }
    for i in (0..order.len()).rev() {
        d.skip(-1).unwrap();
        assert_eq!(d.current(), Some(order[i]));
    }
    d.action("queued", 5).unwrap();
    d.play_view(order[9]).unwrap();
    assert_eq!(d.s.cursor, 9);
    assert_eq!(d.s.queue, order);
    d.play_view(order[5]).unwrap();
    d.skip(-1).unwrap();
    d.skip(1).unwrap();
    d.set_mode(2);
    assert_eq!(d.s.queue, order);
    assert_eq!(d.current(), Some(order[5]));
    d.set_mode(3);
    assert_eq!(d.s.queue, d.view);
    assert_eq!(d.current(), Some(order[5]));
}

#[test]
fn resume_repair_and_duplicate_edits_preserve_occurrences() {
    let mut d = deck(8);
    d.replace_queue(vec![0, 1, 2, 1, 3, 4, 5], 3);
    d.set_mode(2);
    d.s.pos = 5.5;
    d.focus = 6;
    d.arrange("insert", "").unwrap();
    d.focus = 7;
    d.action("add", 0).unwrap();
    assert_eq!(d.s.queue[1], 6);
    assert_eq!(d.s.queue.last(), Some(&7));
    d.select("播放队列");
    d.focus = d.s.original_order.iter().position(|&r| r == 1).unwrap();
    d.arrange("unqueue", "").unwrap();
    let order = d.s.queue.clone();
    d.save();
    let db = std::mem::replace(&mut d.db, Connection::open_in_memory().unwrap());
    let mut restored = Deck::load(db);
    assert_eq!(restored.s.queue, order);
    assert_eq!(restored.s.pos, 5.5);
    restored.tracks[0].offline = true;
    restored.tracks[3].offline = true;
    restored.repair_queue();
    assert_eq!(
        restored.s.queue,
        order
            .into_iter()
            .filter(|id| !matches!(id, 0 | 3))
            .collect::<Vec<_>>()
    );
    restored.set_mode(0);
    assert_eq!(restored.s.queue, [2, 1, 6, 4, 5, 7]);
    assert_eq!(restored.s.cursor, 1);
    assert_eq!(restored.s.pos, 5.5);
}

#[test]
fn repeated_scans_and_wraps_do_not_rebuild_a_large_queue() {
    let mut session = Session {
        queue: (0..100_000).collect(),
        mode: SHUFFLE,
        cursor: 48_536,
        ..Default::default()
    };
    session.shuffle();
    assert_eq!(session.queue[0], 48_536);
    let ptr = session.queue.as_ptr();
    let original = session.queue.clone();
    for _ in 0..5 {
        session.retain_queue(|_| true);
        session.shuffle();
        assert_eq!(ptr, session.queue.as_ptr());
        assert_eq!(original, session.queue);
    }
    session.restore_order();
    assert_eq!(session.cursor, 48_536);
    assert!(session.queue.into_iter().eq(0..100_000));
}

#[test]
fn queue_buttons_and_legacy_profiles_normalize_once() {
    let mut d = deck(6);
    let (tx, _rx) = std::sync::mpsc::channel();
    d.loader = Some(tx);
    d.play_all(true).unwrap();
    assert_eq!(d.s.mode, 2);
    assert_eq!(d.s.cursor, 0);
    assert_eq!(d.s.original_order.len(), 6);
    d.select("播放队列");
    let order = d.s.queue.clone();
    d.play_view(4).unwrap();
    assert_eq!(d.s.queue, order);
    assert_eq!(d.s.cursor, 4);
    d.s.original_order = vec![999; 6];
    d.repair_queue();
    assert_eq!(d.current(), Some(order[4]));
    d.set_mode(0);
    assert_eq!(d.s.queue, order);
    d.s.mode = 2;
    d.repair_queue();
    assert_eq!(d.s.cursor, 0);
    assert_eq!(d.current(), Some(order[4]));
    d.select(super::super::ALL);
    d.play_all(false).unwrap();
    assert_eq!(d.s.mode, 3);
    assert_eq!(d.s.queue, d.view);
    let mut one = deck(1);
    one.set_mode(2);
    one.focus = 0;
    one.action("add", 0).unwrap();
    one.set_mode(3);
    assert_eq!(one.s.queue, [0]);
}

#[test]
fn paginated_shuffle_waits_for_complete_source_then_preserves_order() {
    use crate::source_queue::{Cursor, Pagination};
    let mut d = deck(0);
    let (tx, _rx) = std::sync::mpsc::channel();
    d.loader = Some(tx);
    d.set_mode(2);
    let rows = |range: std::ops::Range<usize>| {
        range
            .map(|i| Track {
                path: format!("sideb-source:demo/a/{i}"),
                ..Default::default()
            })
            .collect()
    };
    let mut pages = Pagination::default();
    pages.next = Some(Cursor {
        offset: 3,
        token: Some("b".into()),
    });
    pages.advance().unwrap();
    pages.next = Some(Cursor {
        offset: 6,
        token: Some("c".into()),
    });
    d.play_source_window(rows(3..6), 1, Some(("demo/a", "all", &pages)))
        .unwrap();
    let first = d.current().unwrap();
    d.skip(1).unwrap();
    assert!(d.s.original_order.is_empty());
    let page = d.window.request(1, 3, true).unwrap();
    d.extend_source(&page, rows(6..8), 2, None).unwrap();
    assert_eq!(d.current(), Some(first));
    let previous = d.window.request(1, 5, true).unwrap();
    d.extend_source(&previous, rows(0..3), 3, None).unwrap();
    assert_eq!(d.s.queue[0], first);
    assert_eq!(d.s.cursor, 1);
    let next = d.current();
    d.skip(-1).unwrap();
    assert_eq!(d.current(), Some(first));
    d.skip(1).unwrap();
    assert_eq!(d.current(), next);
    d.set_mode(3);
    for (i, &id) in d.s.queue.iter().enumerate() {
        assert_eq!(d.tracks[id].path, format!("sideb-source:demo/a/{i}"));
    }
}
