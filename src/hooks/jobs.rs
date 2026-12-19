//! Background notifications never occupy the interaction queue. Both lanes
//! are dormant until first use, and disappear when their hub is retired.
use super::*;
use plugins::runtime::{QueueEvent, queue_event};
use std::{
    collections::VecDeque,
    sync::{Arc, Condvar, Mutex},
    time::Instant,
};

#[derive(Default)]
struct Pending {
    jobs: VecDeque<(Instant, u64, Job)>,
    running: bool,
    closed: bool,
}
#[derive(Default)]
struct Lane {
    state: Mutex<Pending>,
    wake: Condvar,
}
pub(super) struct Queue {
    ui: slint::Weak<Studio>,
    epochs: BTreeMap<String, u64>,
    input: Arc<Lane>,
    events: Arc<Lane>,
}
impl Queue {
    pub fn new(u: &Studio) -> Self {
        Self {
            ui: u.as_weak(),
            epochs: BTreeMap::new(),
            input: Default::default(),
            events: Default::default(),
        }
    }
    // Keep queued input and in-flight replies for unaffected owners only.
    // Removing and immediately reinstalling an identical manifest is a new owner.
    pub fn reconcile(&mut self, generation: u64, old: &[Plugin], extensions: &[Plugin]) {
        let previous = std::mem::take(&mut self.epochs);
        for p in extensions.iter().filter(|p| !p.info.declarative) {
            let epoch = previous
                .get(&p.info.id)
                .filter(|_| old.iter().any(|o| o.info == p.info))
                .copied()
                .unwrap_or(generation);
            self.epochs.insert(p.info.id.clone(), epoch);
        }
        for lane in [&self.input, &self.events] {
            lane.state
                .lock()
                .unwrap()
                .jobs
                .retain(|(_, epoch, job)| self.accepts(&job.plugin.info.id, *epoch));
        }
    }
    pub fn accepts(&self, id: &str, generation: u64) -> bool {
        self.epochs.get(id) == Some(&generation)
    }
    pub fn try_send(&self, job: Job) -> Result<(), ()> {
        let Some(&epoch) = self.epochs.get(&job.plugin.info.id) else {
            return Err(());
        };
        let queued = Instant::now();
        let background = job.key.is_empty() || job.input["event"] == "ui.refresh";
        let lane = if background {
            &self.events
        } else {
            &self.input
        };
        let mut q = lane.state.lock().unwrap();
        if q.closed {
            return Err(());
        }
        if background
            && let Some(old) = q.jobs.iter().position(|(_, _, old)| {
                old.plugin.info.id == job.plugin.info.id
                    && old.key == job.key
                    && old.input["event"] == job.input["event"]
                    && old.input["trigger"] == job.input["trigger"]
            })
        {
            q.jobs.remove(old);
            queue_event(&job.plugin.info.id, QueueEvent::Replaced);
        }
        if q.jobs.len() >= if background { 64 } else { 24 } {
            queue_event(&job.plugin.info.id, QueueEvent::Rejected);
            return Err(());
        }
        if !q.running {
            let inbox = lane.clone();
            let ui = self.ui.clone();
            std::thread::Builder::new()
                .name("sideb-ui-commands".into())
                .spawn(move || {
                    loop {
                        let mut p = inbox.state.lock().unwrap();
                        if p.jobs.is_empty() && !p.closed {
                            p = inbox
                                .wake
                                .wait_timeout(p, Duration::from_secs(2))
                                .unwrap()
                                .0;
                        }
                        let Some((queued, generation, job)) = p.jobs.pop_front() else {
                            p.running = false;
                            return;
                        };
                        drop(p);
                        queue_event(&job.plugin.info.id, QueueEvent::Waited(queued.elapsed()));
                        dispatch_job(&ui, generation, job);
                    }
                })
                .map_err(|_| ())?;
            q.running = true;
        }
        q.jobs.push_back((queued, epoch, job));
        lane.wake.notify_one();
        Ok(())
    }
}
impl Drop for Queue {
    fn drop(&mut self) {
        for lane in [&self.input, &self.events] {
            let mut q = lane.state.lock().unwrap();
            q.closed = true;
            q.jobs.clear();
            lane.wake.notify_one();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_does_not_replace_input_and_reload_only_retires_changed_owners() {
        let make_plugin = |id: &str| Plugin {
            info: plugins::Manifest {
                id: id.into(),
                version: "1.0.0".into(),
                ..Default::default()
            },
            dir: Default::default(),
            enabled: true,
            problem: String::new(),
        };
        let a = make_plugin("queue-a");
        let b = make_plugin("queue-b");
        let old = [a.clone(), b.clone()];
        // Hold both lanes as if the workers were blocked in a call. No timer
        // or thread scheduling is required to reproduce queue pressure.
        let busy = || {
            let lane = Arc::<Lane>::default();
            lane.state.lock().unwrap().running = true;
            lane
        };
        let mut queue = Queue {
            ui: Default::default(),
            epochs: Default::default(),
            input: busy(),
            events: busy(),
        };
        queue.reconcile(1, &[], &old);
        let job = |plugin: &Plugin, key: &str, ticket: u64| Job {
            plugin: plugin.clone(),
            key: key.into(),
            ticket,
            input: json!({"event": if key.is_empty() { "track.changed" } else { "ui.input" }}),
        };
        for i in 0..100 {
            queue.try_send(job(&a, "", i)).unwrap();
        }
        queue.try_send(job(&b, "", 0)).unwrap();
        {
            let bg = queue.events.state.lock().unwrap();
            assert_eq!(bg.jobs.len(), 2);
            assert_eq!(bg.jobs.front().unwrap().2.ticket, 99);
        }
        for i in 0..24 {
            queue.try_send(job(&a, "@page", i)).unwrap();
        }
        assert!(queue.try_send(job(&a, "@page", 24)).is_err());
        assert_eq!(queue.input.state.lock().unwrap().jobs.len(), 24);
        let metrics = plugins::runtime::metrics("queue-a").unwrap();
        assert_eq!((metrics.dropped, metrics.merged), (1, 99));
        let mut current = old.clone();
        current[0].info.version = "1.1.0".into();
        queue.reconcile(2, &old, &current);
        assert!(!queue.accepts("queue-a", 1));
        assert!(queue.accepts("queue-b", 1));
        assert!(queue.input.state.lock().unwrap().jobs.is_empty());
        assert_eq!(queue.events.state.lock().unwrap().jobs.len(), 1);
        queue.reconcile(3, &current, std::slice::from_ref(&b));
        queue.reconcile(4, std::slice::from_ref(&b), &current);
        assert!(!queue.accepts("queue-a", 2));
        assert!(queue.accepts("queue-a", 4));
    }
}
