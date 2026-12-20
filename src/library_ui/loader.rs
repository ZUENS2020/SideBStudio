//! A short burst of parallel reads feeds one bounded UI mailbox. A library
//! page and the cover wall own independent queues. Dropping the owner cuts off
//! pending deliveries, even if an external decoder is still finishing a read.
use super::{Studio, thumbnail};
use crate::APP;
use i_slint_renderer_skia::PreparedCover;
use slint::ComponentHandle;
use std::{
    collections::{HashSet, VecDeque},
    sync::{Arc, Condvar, Mutex, OnceLock},
    time::{Duration, Instant},
};

pub(super) struct Job {
    pub id: usize,
    pub limit: u32,
    pub path: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Shelf,
    Wall,
}

fn parallelism() -> usize {
    static N: OnceLock<usize> = OnceLock::new();
    *N.get_or_init(|| std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 6)))
}

struct ResultImage {
    job: Job,
    pixels: Option<thumbnail::Pixels>,
    prepared: Option<PreparedCover>,
}

impl ResultImage {
    fn texels(&self) -> u32 {
        self.pixels.as_ref().map_or(0, |p| p.width() * p.height())
    }
}

#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
    needed: HashSet<(usize, u32)>,
    // Includes completed work until the image reaches the model.
    active: HashSet<(usize, u32)>,
    ready: VecDeque<ResultImage>,
    ready_texels: u32,
    workers: usize,
    closed: bool,
}

impl Queue {
    fn schedule(&mut self, jobs: Vec<Job>) {
        // Both callers supply a complete, ordered set of still-needed
        // covers. Replace pending work but retain matching reads in flight.
        self.needed.clear();
        self.jobs.clear();
        for job in jobs {
            let key = (job.id, job.limit);
            if self.needed.insert(key) && !self.active.contains(&key) {
                self.jobs.push_back(job);
            }
        }
    }

    fn batch(&mut self) -> Vec<ResultImage> {
        let mut texels = 0;
        let mut batch = Vec::new();
        while batch.len() < 24 && texels < 768 * 1024 {
            let Some(done) = self.ready.pop_front() else {
                break;
            };
            let key = (done.job.id, done.job.limit);
            self.active.remove(&key);
            self.ready_texels -= done.texels();
            // A fast page change can leave large, already decoded images
            // waiting for delivery. Do not charge those to the next view.
            if self.needed.remove(&key) {
                texels += done.texels();
                batch.push(done);
            }
        }
        batch
    }

    fn spawns(&self, limit: usize) -> usize {
        let running = self.active.len() - self.ready.len();
        let target = (running + self.jobs.len()).min(limit);
        target.saturating_sub(self.workers)
    }

    fn next(&mut self) -> Option<Job> {
        let Some(job) = self.jobs.pop_front() else {
            self.workers -= 1;
            return None;
        };
        self.active.insert((job.id, job.limit));
        Some(job)
    }
}

#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    changed: Condvar,
}

#[derive(Default)]
pub(super) struct Loader(Arc<Shared>);

impl Loader {
    #[cfg(feature = "view-tests")]
    pub fn idle(&self) -> bool {
        let q = self.0.queue.lock().unwrap();
        q.jobs.is_empty() && q.active.is_empty()
    }

    pub fn submit(&self, u: &Studio, jobs: Vec<Job>, target: Target) {
        let count = {
            let mut queue = self.0.queue.lock().unwrap();
            queue.schedule(jobs);
            let count = queue.spawns(parallelism());
            queue.workers += count;
            self.0.changed.notify_all();
            count
        };
        let prepare = target == Target::Wall && i_slint_renderer_skia::liquid::available();
        for _ in 0..count {
            let weak = u.as_weak();
            let shared = Arc::clone(&self.0);
            std::thread::spawn(move || shared.run(weak, target, prepare));
        }
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        let mut q = self.0.queue.lock().unwrap();
        q.closed = true;
        q.jobs.clear();
        q.ready.clear();
        q.ready_texels = 0;
        self.0.changed.notify_all();
    }
}

impl Shared {
    fn run(self: Arc<Self>, weak: slint::Weak<Studio>, target: Target, prepare: bool) {
        loop {
            let job = {
                let mut q = self.queue.lock().unwrap();
                // Reuse readers across nearby viewport changes. No pool
                // remains resident once scrolling and decoding have stopped.
                if q.jobs.is_empty() && !q.closed {
                    q = self
                        .changed
                        .wait_timeout_while(q, Duration::from_millis(180), |q| {
                            q.jobs.is_empty() && !q.closed
                        })
                        .unwrap()
                        .0;
                }
                q = self
                    .changed
                    .wait_while(q, |q| {
                        !q.closed
                            && !q.jobs.is_empty()
                            && (q.ready.len() >= 24 || q.ready_texels >= 2 * 1024 * 1024)
                    })
                    .unwrap();
                let Some(job) = q.next() else {
                    return;
                };
                job
            };
            let pixels = thumbnail::pixels(&job.path, job.limit);
            let prepared = if prepare {
                pixels.as_ref().and_then(PreparedCover::new)
            } else {
                None
            };
            let first = {
                let mut q = self.queue.lock().unwrap();
                if q.closed {
                    return;
                }
                let done = ResultImage {
                    job,
                    pixels,
                    prepared,
                };
                q.ready_texels += done.texels();
                q.ready.push_back(done);
                q.ready.len() == 1
            };
            if first {
                let batch = Arc::clone(&self);
                if weak
                    .upgrade_in_event_loop(move |u| batch.flush(&u, target))
                    .is_err()
                {
                    return;
                }
            }
        }
    }

    fn flush(self: Arc<Self>, u: &Studio, target: Target) {
        let start = Instant::now();
        // Limit both model churn and bytes uploaded before the next draw.
        // Small table icons can arrive together; large artwork is staggered.
        let (batch, more) = {
            let mut q = self.queue.lock().unwrap();
            if q.closed {
                return;
            }
            let batch = q.batch();
            self.changed.notify_all();
            (batch, !q.ready.is_empty())
        };
        APP.with_borrow_mut(|a| {
            for ResultImage {
                job,
                pixels,
                prepared,
            } in batch
            {
                match target {
                    Target::Shelf => super::publish_job(u, a, job, pixels),
                    Target::Wall => {
                        let image = prepared
                            .map(PreparedCover::into_image)
                            .or_else(|| pixels.map(slint::Image::from_rgba8));
                        a.shelf.wall.publish(&a.d, job, image);
                    }
                }
            }
        });
        if more {
            let weak = u.as_weak();
            let delay = Duration::from_millis(7).saturating_sub(start.elapsed());
            slint::Timer::single_shot(delay, move || {
                if let Some(u) = weak.upgrade() {
                    self.flush(&u, target);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: usize, limit: u32) -> Job {
        Job {
            id,
            path: id.to_string(),
            limit,
        }
    }

    #[test]
    fn changing_the_view_replaces_the_backlog_without_repeating_in_flight_reads() {
        let mut q = Queue {
            workers: 1,
            ..Default::default()
        };
        q.schedule(vec![job(7, 80), job(8, 80), job(9, 80)]);
        assert_eq!(q.next().unwrap().id, 7);
        q.schedule(vec![job(1, 80), job(7, 80), job(9, 80)]);
        assert_eq!(q.next().unwrap().id, 1);
        assert_eq!(q.next().unwrap().id, 9);
        assert!(q.next().is_none());
        assert_eq!(q.workers, 0);
        q.schedule(vec![job(7, 320)]);
        assert_eq!(q.jobs.front().unwrap().limit, 320);
    }

    #[test]
    fn a_burst_reuses_idle_workers_and_does_not_count_completed_reads() {
        let mut q = Queue::default();
        q.schedule((0..12).map(|id| job(id, 80)).collect());
        assert_eq!(q.spawns(6), 6);
        q.workers = 4;
        let busy = q.next().unwrap();
        let done = q.next().unwrap();
        q.ready.push_back(ResultImage {
            job: done,
            pixels: None,
            prepared: None,
        });
        q.schedule(vec![busy, job(4, 80), job(5, 80), job(7, 80)]);
        assert_eq!(q.spawns(6), 0);
        q.schedule((9..12).map(|id| job(id, 80)).chain([job(15, 80)]).collect());
        assert_eq!(q.spawns(6), 1);
    }

    #[test]
    fn stale_results_do_not_consume_the_next_pages_upload_budget() {
        let mut q = Queue::default();
        q.schedule(vec![job(7, 640), job(8, 640), job(9, 80), job(9, 80)]);
        assert_eq!(q.jobs.len(), 3);
        for _ in 0..3 {
            let job = q.next().unwrap();
            let side = job.limit;
            q.ready_texels += side * side;
            q.ready.push_back(ResultImage {
                job,
                pixels: Some(thumbnail::Pixels::new(side, side)),
                prepared: None,
            });
        }
        q.schedule(vec![job(9, 80)]);
        let batch = q.batch();
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].job.id, 9);
        assert_eq!(q.ready_texels, 0);
        assert!(q.active.is_empty() && q.jobs.is_empty());
    }

    #[test]
    fn dropping_a_scene_releases_queued_work_and_pixel_buffers() {
        let loader = Loader::default();
        let shared = loader.0.clone();
        {
            let mut queue = shared.queue.lock().unwrap();
            queue.schedule(vec![job(1, 80)]);
            queue.ready.push_back(ResultImage {
                job: job(2, 80),
                pixels: Some(thumbnail::Pixels::new(80, 80)),
                prepared: None,
            });
        }
        drop(loader);
        let queue = shared.queue.lock().unwrap();
        assert!(queue.closed && queue.jobs.is_empty() && queue.ready.is_empty());
    }
}
