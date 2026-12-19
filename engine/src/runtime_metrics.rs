//! In-memory counters only. Never keep inputs, names of songs, URLs, paths or accounts.
use std::{
    collections::BTreeMap,
    sync::{LazyLock, Mutex},
    time::Duration,
};

#[derive(Default, Clone, Copy)]
pub struct Metrics {
    pub calls: u64,
    pub launches: u64,
    pub first: Duration,
    pub last: Duration,
    pub queue: Duration,
    pub errors: u64,
    pub timeouts: u64,
    pub merged: u64,
    pub dropped: u64,
    pub active: usize,
    pub source: bool,
}

static RECORDS: LazyLock<Mutex<BTreeMap<String, Metrics>>> = LazyLock::new(Default::default);

fn record(id: &str, update: impl FnOnce(&mut Metrics)) {
    let mut stats = RECORDS.lock().unwrap();
    if let Some(m) = stats.get_mut(id) {
        update(m);
        return;
    }
    // A large collection of test plugins cannot grow diagnostics without bound.
    if stats.len() >= 256 {
        stats.pop_first();
    }
    update(stats.entry(id.to_owned()).or_default());
}

pub enum QueueEvent {
    Waited(Duration),
    Replaced,
    Rejected,
}
pub fn queue_event(id: &str, event: QueueEvent) {
    record(id, |m| match event {
        QueueEvent::Waited(delta) => m.queue = delta,
        QueueEvent::Replaced => m.merged += 1,
        QueueEvent::Rejected => m.dropped += 1,
    });
}

pub(super) fn sampled(
    id: &str,
    duration: Duration,
    source: bool,
    launched: bool,
    failed: bool,
    timeout: bool,
) {
    record(id, |m| {
        if m.calls == 0 {
            m.first = duration;
        }
        m.source = source;
        m.last = duration;
        m.calls += 1;
        m.errors += u64::from(failed);
        m.timeouts += u64::from(timeout);
        m.launches += u64::from(launched);
    });
}

pub fn metrics(id: &str) -> Option<Metrics> {
    let mut m = *LazyLock::get(&RECORDS)?.lock().ok()?.get(id)?;
    if let Some(pool) = LazyLock::get(&super::POOL) {
        m.active = pool
            .entries
            .lock()
            .ok()?
            .iter()
            .filter(|w| w.owner.info.id == id)
            .count();
    }
    Some(m)
}

pub(super) fn forget(id: &str) {
    if let Some(records) = LazyLock::get(&RECORDS) {
        records.lock().unwrap().remove(id);
    }
}
