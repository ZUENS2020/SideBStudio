//! Local IDs persist in SQLite. Online IDs are opaque, process-local and fit
//! Slint's signed integer models. Library enumeration only sees local files.
use crate::media::Track;
use std::{
    collections::HashMap,
    ops::{Index, IndexMut},
};

const REMOTE: usize = 1 << 30;
pub fn online(id: usize) -> bool {
    id >= REMOTE
}

#[derive(Default)]
pub struct Catalog {
    pub local: Vec<Track>,
    remote: HashMap<usize, Track>,
    paths: HashMap<String, usize>,
    next: usize,
}

impl From<Vec<Track>> for Catalog {
    fn from(local: Vec<Track>) -> Self {
        Self {
            local,
            ..Self::default()
        }
    }
}
impl FromIterator<Track> for Catalog {
    fn from_iter<T: IntoIterator<Item = Track>>(it: T) -> Self {
        Vec::from_iter(it).into()
    }
}
impl std::ops::Deref for Catalog {
    type Target = [Track];
    fn deref(&self) -> &[Track] {
        &self.local
    }
}
impl Catalog {
    pub fn get(&self, id: usize) -> Option<&Track> {
        if online(id) {
            self.remote.get(&id)
        } else {
            self.local.get(id)
        }
    }
    pub(crate) fn insert(&mut self, t: Track) -> usize {
        let id = *self.paths.entry(t.path.clone()).or_insert_with(|| {
            let id = REMOTE + self.next;
            self.next += 1;
            id
        });
        self.remote.insert(id, t);
        id
    }
    pub(crate) fn prune(&mut self, keep: impl Fn(&str) -> bool) {
        self.remote.retain(|_, t| keep(&t.path));
        self.paths.retain(|_, i| self.remote.contains_key(i));
    }
    pub fn has_remote(&self) -> bool {
        !self.remote.is_empty()
    }
}
impl Index<usize> for Catalog {
    type Output = Track;
    fn index(&self, id: usize) -> &Track {
        self.get(id).expect("invalid track index")
    }
}
impl IndexMut<usize> for Catalog {
    fn index_mut(&mut self, id: usize) -> &mut Track {
        if online(id) {
            self.remote.get_mut(&id).expect("invalid online index")
        } else {
            &mut self.local[id]
        }
    }
}
