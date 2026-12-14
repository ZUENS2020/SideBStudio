use crate::{player::time, ui::Song};
use sideb_engine::media::Track;
use slint::{Model, ModelTracker};
use std::sync::Arc;

/// Convert text to UI strings only for visible rows.
pub struct Rows {
    tracks: Arc<Vec<Track>>,
    ids: Vec<usize>,
}
impl Rows {
    pub fn new(tracks: Arc<Vec<Track>>, query: &str) -> Self {
        let q = query.trim().to_lowercase();
        let ids = tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                q.is_empty()
                    || [&t.title, &t.artist, &t.album]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect();
        Self { tracks, ids }
    }
}
impl Model for Rows {
    type Data = Song;
    fn row_count(&self) -> usize {
        self.ids.len()
    }
    fn row_data(&self, index: usize) -> Option<Song> {
        let &i = self.ids.get(index)?;
        let t = &self.tracks[i];
        Some(Song {
            id: i as i32,
            name: t.title.as_str().into(),
            author: if !t.artist.is_empty() {
                t.artist.as_str().into()
            } else if !t.album.is_empty() {
                t.album.as_str().into()
            } else {
                "未知艺人".into()
            },
            length: if t.seconds > 0. {
                time(t.seconds).into()
            } else {
                "–:––".into()
            },
        })
    }
    fn model_tracker(&self) -> &dyn ModelTracker {
        &()
    }
}
