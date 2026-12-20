//! One display texture per song. Keep a bounded trail of recently seen
//! covers so a quick change of direction never drains and refills the cache.
use super::super::thumbnail::EDGE;
use super::{Job, View, camera::Point, layout::Square};
use crate::Deck;
use i_slint_renderer_skia::moving_cover;
use slint::Image;
use std::collections::HashMap;

const SPARE_BYTES: usize = 5 * 1024 * 1024;
const SPARE_ENTRIES: usize = 32;

#[derive(Default)]
pub(super) struct Thumb {
    pub image: Image,
    pub loaded: u32,
    wanted: u32,
    distance: u32,
    seen: u64,
    original: bool,
}

impl Thumb {
    fn bytes(&self) -> usize {
        let size = self.image.size();
        let bytes = size.width as usize * size.height as usize * 4;
        if size.width >= 224 {
            bytes + bytes / 3
        } else {
            bytes
        }
    }

    fn needs_image(&self, moving: bool) -> bool {
        if self.wanted == 0 {
            return false;
        }
        if self.loaded == 0 {
            return true;
        }
        // Neither re-decode missing art nor re-read a small original.
        if self.image.size().width == 0 {
            return false;
        }
        (self.loaded < self.wanted && !self.original)
            || (!moving && self.image.size().width > self.wanted * 5 / 4)
    }
}

/// While zooming, spend the largest read on the one cover that is
/// guaranteed to stay under the pointer. The adjacent covers only cross
/// a few resolution tiers, rather than one resize per wheel notch.
fn resolution(view: &View, s: Square, distance: u32, loaded: u32) -> u32 {
    let pixels = (s.span as u32 * view.bucket)
        .next_multiple_of(8)
        .clamp(40, EDGE);
    let Some(zoom) = view.zoom else {
        // Keep textures stable during pans and when shrinking the grid.
        return if view.moving && loaded != 0 {
            loaded
        } else {
            pixels
        };
    };
    if distance == 0 {
        return EDGE;
    }
    // Don't decode a larger copy merely because it appears in the
    // off-screen pan margin. In particular it must not raise the demand
    // for a smaller, on-screen copy of the same song.
    if !zoom.viewport.intersects(s) {
        return if loaded == 0 {
            pixels.min(128)
        } else {
            loaded.min(pixels)
        };
    }
    if !view.moving {
        return pixels;
    }
    // While the wheel is turning keep up with the nearest three grid
    // units and with large, visibly undersampled covers. Smaller distant
    // covers go straight to the final size once the scale is within 1.8%.
    if loaded > 0
        && (pixels <= loaded || (distance > 900 && (pixels < 320 || pixels * 2 < loaded * 3)))
    {
        return loaded;
    }
    let step = (pixels.next_power_of_two() / 4).max(32);
    pixels.next_multiple_of(step).min(EDGE)
}

#[derive(Default)]
pub(super) struct Thumbnails {
    pub items: HashMap<usize, Thumb>,
    epoch: u64,
}

impl Thumbnails {
    pub fn plan(
        &mut self,
        d: &Deck,
        squares: &[Square],
        center: Point,
        view: &View,
        warm: &HashMap<usize, super::super::Artwork>,
    ) -> Vec<Job> {
        self.epoch += 1;
        for t in self.items.values_mut() {
            t.wanted = 0;
            t.distance = u32::MAX;
        }
        // A short library can repeat on the wall. Decode each ID only once,
        // at the largest visible size, and give the nearest copy priority.
        let center = view.zoom.map_or(center, |zoom| zoom.center());
        for s in squares {
            let id = d.view[s.index];
            let t = self.items.entry(id).or_insert_with(|| {
                let image = warm
                    .get(&id)
                    .map(|a| moving_cover(a.image.clone()))
                    .unwrap_or_default();
                Thumb {
                    loaded: image.size().width,
                    image,
                    distance: u32::MAX,
                    ..Thumb::default()
                }
            });
            t.seen = self.epoch;
            let span = s.span as f64;
            let dx = (center[0] - s.x as f64).clamp(0., span) + s.x as f64 - center[0];
            let dy = (center[1] - s.y as f64).clamp(0., span) + s.y as f64 - center[1];
            let distance = ((dx * dx + dy * dy) * 100.) as u32;
            t.distance = t.distance.min(distance);
            t.wanted = t.wanted.max(resolution(view, *s, distance, t.loaded));
        }
        self.trim();
        let mut jobs: Vec<_> = self
            .items
            .iter()
            .filter(|(_, t)| t.needs_image(view.moving))
            .map(|(&id, t)| Job {
                id,
                limit: t.wanted,
                path: d.tracks[id].path.clone(),
            })
            .collect();
        jobs.sort_unstable_by_key(|j| self.items[&j.id].distance);
        jobs
    }

    fn trim(&mut self) {
        let mut spare = Vec::new();
        let mut bytes = 0;
        self.items.retain(|&id, t| {
            if t.wanted > 0 {
                return true;
            }
            if t.loaded == 0 {
                return false;
            }
            let size = t.bytes();
            spare.push((t.seen, id, size));
            bytes += size;
            true
        });
        if bytes <= SPARE_BYTES && spare.len() <= SPARE_ENTRIES {
            return;
        }
        spare.sort_unstable();
        let count = spare.len();
        for (i, (_, id, size)) in spare.into_iter().enumerate() {
            if bytes <= SPARE_BYTES && count - i <= SPARE_ENTRIES {
                break;
            }
            self.items.remove(&id);
            bytes -= size;
        }
    }

    pub fn publish(&mut self, id: usize, limit: u32, image: Option<Image>) -> Option<&Image> {
        let t = self.items.get_mut(&id)?;
        if t.wanted == 0 || (t.loaded != 0 && limit != t.wanted) {
            return None;
        }
        t.loaded = limit;
        if let Some(image) = image {
            t.original = image.size().width < limit;
            t.image = image;
        }
        Some(&t.image)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Bounds, Zoom};
    use super::*;

    fn target() -> (View, Square) {
        let viewport = Bounds {
            left: -3,
            top: -4,
            right: 7,
            bottom: 4,
        };
        let view = View {
            bounds: viewport.padded(2),
            songs: 12,
            bucket: 108,
            moving: true,
            zoom: Some(Zoom {
                focus: [1, 0],
                viewport,
            }),
        };
        (
            view,
            Square {
                x: 0,
                y: -1,
                span: 2,
                index: 0,
            },
        )
    }

    #[test]
    fn the_focal_cover_gets_a_single_full_resolution_read_across_zoom_ticks() {
        let (mut view, tile) = target();
        for bucket in [52, 84, 112, 184, 288, 352] {
            view.bucket = bucket;
            assert_eq!(resolution(&view, tile, 0, 88), EDGE);
            assert_eq!(resolution(&view, tile, 0, EDGE), EDGE);
        }
        view.moving = false;
        view.bucket = 120;
        assert_eq!(resolution(&view, tile, 0, EDGE), EDGE);
    }

    #[test]
    fn zoom_prefers_visible_neighbors_without_enlarging_offscreen_copies() {
        let (mut view, tile) = target();
        let near = Square { x: 2, ..tile };
        let far = Square { x: 6, ..tile };
        let outside = Square {
            x: 7,
            span: 5,
            ..tile
        };
        assert!(resolution(&view, near, 25, 88) >= 216);
        assert_eq!(resolution(&view, far, 2025, 160), 160);
        assert_eq!(resolution(&view, outside, 3025, 160), 160);
        assert!(resolution(&view, outside, 3025, 0) <= 128);
        view.moving = false;
        assert_eq!(resolution(&view, far, 2025, 160), 216);
        assert_eq!(resolution(&view, outside, 3025, 160), 160);
    }

    #[test]
    fn shrinking_never_replaces_a_sharp_texture_in_flight() {
        let (mut view, tile) = target();
        view.zoom = None;
        assert_eq!(resolution(&view, tile, 0, EDGE), EDGE);
        assert_eq!(resolution(&view, tile, 0, 0), 216);
        view.moving = false;
        assert_eq!(resolution(&view, tile, 0, EDGE), 216);
    }
}
