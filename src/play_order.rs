//! The displayed queue is always the playback order. Only shuffle needs the
//! inverse permutation, so equal track IDs can still be edited independently.
use super::{Deck, Result, Session};
use rand::seq::SliceRandom;

const SHUFFLE: usize = 2;
#[cfg(test)]
#[path = "play_order_tests.rs"]
mod tests;

impl Session {
    fn shuffle(&mut self) {
        let len = self.queue.len();
        if len == 0 || !self.original_order.is_empty() {
            return;
        }
        let mut order: Vec<_> = (0..len).collect();
        order.swap(0, self.cursor);
        order[1..].shuffle(&mut rand::rng());
        self.queue = order.iter().map(|&i| self.queue[i]).collect();
        self.original_order = order;
        self.cursor = 0;
    }

    fn restore_order(&mut self) {
        let mut order = std::mem::take(&mut self.original_order);
        if order.is_empty() {
            return;
        }
        self.cursor = order[self.cursor];
        // Resolve each cycle in place. Each swap fixes at least one position.
        for i in 0..order.len() {
            while order[i] != i {
                let target = order[i];
                self.queue.swap(i, target);
                order.swap(i, target);
            }
        }
    }

    pub(super) fn retain_queue(&mut self, keep: impl Fn(usize) -> bool) {
        let len = self.queue.len();
        let order = &mut self.original_order;
        // Validate the saved permutation before ever using it as an index.
        let mut ranks = Vec::new();
        if !order.is_empty() {
            ranks.resize(len, 0);
            if self.mode != SHUFFLE
                || order.len() != len
                || order
                    .iter()
                    .any(|&p| p >= len || std::mem::replace(&mut ranks[p], 1) != 0)
            {
                order.clear();
            }
        }
        let mut before = 0;
        let mut at = 0;
        self.queue.retain(|&id| {
            let keep = keep(id);
            if keep {
                before += usize::from(at < self.cursor);
            } else if !order.is_empty() {
                ranks[order[at]] = usize::MAX;
            }
            at += 1;
            keep
        });
        self.cursor = before.min(self.queue.len().saturating_sub(1));
        if !order.is_empty() && self.queue.len() != len {
            let mut next = 0;
            for rank in &mut ranks {
                if *rank != usize::MAX {
                    *rank = next;
                    next += 1;
                }
            }
            order.retain_mut(|p| {
                *p = ranks[*p];
                *p != usize::MAX
            });
        }
    }

    pub(crate) fn enqueue(&mut self, id: usize, next: bool) {
        let len = self.queue.len();
        let at = if next {
            (self.cursor + 1).min(len)
        } else {
            len
        };
        if self.mode == SHUFFLE {
            self.shuffle();
            let rank = if next && len != 0 {
                self.original_order[self.cursor] + 1
            } else {
                len
            };
            if rank != len {
                for p in &mut self.original_order {
                    *p += usize::from(*p >= rank);
                }
            }
            self.original_order.insert(at, rank);
        }
        self.queue.insert(at, id);
    }

    pub(crate) fn unqueue(&mut self, at: usize) {
        self.queue.remove(at);
        self.cursor -= usize::from(at < self.cursor);
        if !self.original_order.is_empty() {
            let rank = self.original_order.remove(at);
            for p in &mut self.original_order {
                *p -= usize::from(*p > rank);
            }
        }
    }
}

impl Deck {
    /// Selecting a song in the same collection moves only the playhead.
    /// Compare positions as well as track IDs to distinguish duplicate rows.
    pub(super) fn existing_slot(&self, index: usize) -> Option<usize> {
        if self.kind == "播放队列" && self.query.is_empty() && self.view == self.s.queue {
            return Some(index);
        }
        let order = &self.s.original_order;
        if self.s.mode != SHUFFLE || self.view.len() != order.len() {
            return None;
        }
        let mut slot = None;
        for (at, &rank) in order.iter().enumerate() {
            if self.view[rank] != self.s.queue[at] {
                return None;
            }
            if rank == index {
                slot = Some(at);
            }
        }
        slot
    }

    pub(crate) fn prepare_order(&mut self) {
        // Provider page cursors refer to the original order until the last
        // page is attached. A deferred skip runs after this single shuffle.
        if self.s.mode == SHUFFLE && !self.window.incomplete() {
            self.s.shuffle();
        }
    }

    fn refresh_queue_view(&mut self) {
        if self.kind == "播放队列" {
            self.refresh();
            if self.query.is_empty() {
                self.focus = self.s.cursor;
            }
        }
    }

    pub fn replace_queue(&mut self, ids: Vec<usize>, index: usize) {
        self.queue_revision = self.queue_revision.wrapping_add(1);
        self.s.original_order.clear();
        self.s.cursor = index.min(ids.len().saturating_sub(1));
        self.s.queue = ids;
        self.prepare_order();
        self.refresh_queue_view();
    }

    pub fn set_mode(&mut self, mode: usize) {
        let mode = mode.min(3);
        if mode == self.s.mode {
            return;
        }
        if mode == SHUFFLE || self.s.mode == SHUFFLE {
            self.queue_revision = self.queue_revision.wrapping_add(1);
        }
        self.s.mode = mode;
        if mode == SHUFFLE {
            self.prepare_order();
        } else {
            self.s.restore_order();
        }
        self.refresh_queue_view();
        self.save();
    }

    pub fn play_all(&mut self, random: bool) -> Result<()> {
        if self.view.is_empty() {
            return Ok(());
        }
        let (index, mode) = if random {
            (rand::random_range(0..self.view.len()), SHUFFLE)
        } else {
            (
                0,
                if self.s.mode == SHUFFLE {
                    3
                } else {
                    self.s.mode
                },
            )
        };
        self.start_view(index, mode)
    }

    pub(super) fn start_view(&mut self, index: usize, mode: usize) -> Result<()> {
        let id = self.view[index];
        self.start(id, 0.)?;
        self.window.clear();
        if !crate::catalog::online(id) && self.tracks.has_remote() {
            self.tracks.prune(|_| false);
        }
        self.s.mode = mode;
        self.focus = index;
        self.replace_queue(self.view.clone(), index);
        self.save();
        Ok(())
    }
}
