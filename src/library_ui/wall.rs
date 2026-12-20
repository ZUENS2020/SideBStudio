//! The home wall is a projection of the normal song view. Cells remember
//! their view index for playback and their catalog ID for artwork.
mod cache;
mod camera;
mod layout;

use super::loader::{Job, Loader, Target};
use super::{Artwork, artist};
use crate::{APP, Deck, Studio, WallCell, WallGesture};
use cache::Thumbnails;
use camera::{Camera, Point, Zoom};
use layout::{Bounds, Square};
use slint::{ComponentHandle, Model, VecModel};
use std::{
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(PartialEq, Eq)]
struct View {
    bounds: Bounds,
    songs: usize,
    bucket: u32,
    moving: bool,
    zoom: Option<Zoom>,
}

// Keep only the user's location between visits. The model, decoded covers
// and worker queue share one lifetime, independent of the library shelves.
#[derive(Default)]
pub(super) struct Wall {
    location: Option<(Point, f64)>,
    scene: Option<Box<Scene>>,
    retire: slint::Timer,
}

impl Wall {
    fn mount(&mut self) -> &mut Scene {
        self.scene.get_or_insert_with(|| {
            self.retire.stop();
            let mut scene = Box::<Scene>::default();
            if let Some((center, unit)) = self.location {
                scene.camera.center = center;
                scene.camera.unit = unit;
            }
            scene
        })
    }

    pub(super) fn publish(&mut self, d: &Deck, job: Job, image: Option<slint::Image>) {
        if let Some(scene) = self.scene.as_mut() {
            scene.publish(d, job.id, job.limit, image);
        }
    }

    pub fn pause(&mut self) {
        if let Some(scene) = self.scene.as_mut()
            && scene.window.take().is_some()
        {
            scene.camera.stop();
            scene.pointer = None;
            scene.reveal.stop();
            // Leave the current frame intact only while it fades under the player.
            scene.decoder = Loader::default();
        }
    }

    pub fn unmount(&mut self, u: &Studio) {
        if let Some(scene) = self.scene.take() {
            self.location = Some((scene.camera.center, scene.camera.unit));
            u.set_wall_cells(Default::default());
            u.set_wall_highlight(-1);
            u.set_wall_preview(-1);
            u.set_wall_marker(-1);
            u.set_wall_dragging(false);
            drop(scene);
            // Coalesce fast reversals. Once old frames have left the GPU
            // queue, run the same one-shot retirement as the player.
            let weak = u.as_weak();
            self.retire.start(
                slint::TimerMode::SingleShot,
                std::time::Duration::from_millis(1200),
                move || {
                    let Some(u) = weak.upgrade() else {
                        return;
                    };
                    if u.get_page() == 12 && u.get_wall_active() {
                        return;
                    }
                    #[cfg(windows)]
                    {
                        i_slint_renderer_skia::flow::returning();
                        crate::reclaim_unused_heap();
                    }
                    if u.window().is_visible() && !u.window().is_minimized() {
                        u.window().request_redraw();
                    }
                },
            );
        }
    }

    #[cfg(feature = "view-tests")]
    pub fn ready(&self) -> bool {
        self.scene
            .as_ref()
            .is_none_or(|s| s.decoder.idle() && s.thumbs.items.values().all(|t| t.loaded != 0))
    }

    #[cfg(feature = "view-tests")]
    pub fn mounted(&self) -> bool {
        self.scene.is_some()
    }
}

#[derive(Default)]
struct Scene {
    camera: Camera,
    pointer: Option<Point>,
    hover_anchor: Point,
    reveal: slint::Timer,
    window: Option<View>,
    origin: [i64; 2],
    pinned: Option<Square>,
    squares: Vec<Square>,
    cells: Rc<VecModel<WallCell>>,
    thumbs: Thumbnails,
    decoder: Loader,
}

impl Scene {
    fn publish(&mut self, d: &Deck, id: usize, limit: u32, image: Option<slint::Image>) {
        let Some(image) = self.thumbs.publish(id, limit, image) else {
            return;
        };
        for (i, square) in self.squares.iter().enumerate() {
            if d.view.get(square.index) == Some(&id)
                && let Some(mut cell) = self.cells.row_data(i)
                && cell.id == id as i32
            {
                cell.art = image.clone();
                cell.ready = true;
                self.cells.set_row_data(i, cell);
            }
        }
    }

    fn populate(&mut self, u: &Studio, d: &Deck, next: View, warm: &HashMap<usize, Artwork>) {
        let mut squares = next.bounds.squares(next.songs);
        let jobs = self
            .thumbs
            .plan(d, &squares, self.camera.center, &next, warm);
        self.decoder.submit(u, jobs, Target::Wall);
        // Retain nearby absolute coordinates across pans, but don't feed
        // very large floats to the renderer on a long trip across the wall.
        let origin = self.camera.center.map(|x| (x / 512.).round() as i64 * 512);
        layout::reuse_slots(&self.squares, &mut squares);
        let make = |s: &Square| {
            let id = d.view[s.index];
            let song = &d.tracks[id];
            let thumb = &self.thumbs.items[&id];
            WallCell {
                col: (s.x - origin[0]) as i32,
                row: (s.y - origin[1]) as i32,
                span: s.span as i32,
                index: s.index as i32,
                id: id as i32,
                title: song.title.as_str().into(),
                artist: artist(song).into(),
                art: thumb.image.clone(),
                ready: thumb.loaded != 0,
            }
        };
        for (i, (old, new)) in self.squares.iter().zip(&squares).enumerate() {
            if old != new
                || self.origin != origin
                || self.window.as_ref().is_some_and(|v| v.songs != next.songs)
            {
                self.cells.set_row_data(i, make(new));
            }
        }
        let previous = self.squares.len();
        if previous < squares.len() {
            self.cells.extend(squares[previous..].iter().map(make));
        } else {
            for i in (squares.len()..previous).rev() {
                self.cells.remove(i);
            }
        }
        if self.window.is_none() {
            u.set_wall_cells(self.cells.clone().into());
        }
        self.origin = origin;
        self.squares = squares;
        self.window = Some(next);
    }

    /// Keep the hit target live throughout inertia. The outline reacts to
    /// crossings, but a fast sweep should not trail a row of play buttons.
    /// Only one dwell timer belongs to the scene, never one per sleeve.
    fn hover(&mut self, u: &Studio) {
        let hit = self
            .pointer
            .filter(|_| !self.camera.dragging())
            .and_then(|p| self.slot(p).map(|i| (p, i as i32)));
        let next = hit.map_or(-1, |(_, slot)| slot);
        if next != u.get_wall_highlight() {
            self.reveal.stop();
            u.set_wall_highlight(next);
            u.set_wall_preview(-1);
        }
        let Some((point, _)) = hit else { return };
        if self.camera.zooming() {
            self.reveal.stop();
            if u.get_wall_preview() >= 0 {
                u.set_wall_preview(-1);
            }
            return;
        }
        if u.get_wall_preview() == next {
            return;
        }
        if u.get_still() {
            u.set_wall_preview(next);
            return;
        }
        // Passing through a large cover can take longer than the dwell.
        // Measure travel relative to the artwork, including during inertia.
        // Once open, keep the caption steady as the pointer approaches it.
        let anchor = self.camera.world(point);
        if self.reveal.running() {
            if !self.camera.near(self.hover_anchor, anchor) {
                self.hover_anchor = anchor;
                self.reveal.restart();
            }
            return;
        }
        self.hover_anchor = anchor;
        let weak = u.as_weak();
        self.reveal.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(95),
            move || {
                // If a busy event loop batches a move and an expiry, the
                // move may already have restarted this timer on the same tile.
                let valid = APP.with_borrow(|a| {
                    a.shelf.wall.scene.as_ref().is_some_and(|scene| {
                        scene.pointer.is_some()
                            && !scene.reveal.running()
                            && !scene.camera.zooming()
                    })
                });
                if valid && let Some(u) = weak.upgrade().filter(|u| u.get_wall_highlight() == next)
                {
                    u.set_wall_preview(next);
                }
            },
        );
    }

    // The infinite grid may contain many copies of a track. Keep one badge
    // on the copy the user clicked until it leaves the visible area.
    fn marker(&mut self, u: &Studio, d: &Deck) -> i32 {
        if !u.get_playing() {
            return -1;
        }
        let Some(current) = d.current() else {
            return -1;
        };
        let pick = self.camera.marker(&self.squares, self.pinned, |i| {
            d.view.get(i) == Some(&current)
        });
        if let Some(i) = pick {
            self.pinned = Some(self.squares[i]);
            i as i32
        } else {
            -1
        }
    }

    fn slot(&self, point: Point) -> Option<usize> {
        let c = &self.camera;
        if (0..2).any(|i| point[i] < 0. || point[i] >= c.size[i]) {
            return None;
        }
        let [x, y] = c.world(point);
        let gap = seam(c.unit) * 0.5 / c.unit;
        self.squares.iter().position(|s| {
            let left = s.x as f64;
            let top = s.y as f64;
            let span = s.span as f64;
            (left + gap..left + span - gap).contains(&x)
                && (top + gap..top + span - gap).contains(&y)
        })
    }

    fn project(
        &mut self,
        u: &Studio,
        d: &Deck,
        warm: &HashMap<usize, Artwork>,
        now: Instant,
    ) -> bool {
        let size = [
            f64::from(u.get_wall_width()),
            f64::from(u.get_wall_height()),
        ];
        if d.view.is_empty() || size.iter().any(|&s| s < 1.) {
            return false;
        }
        self.camera.resize(size, d.view.len());
        let again = self.camera.advance(now);
        let previous = self.window.as_ref();
        let visible = self.camera.bounds();
        let scale = f64::from(u.window().scale_factor());
        let zoom = self.camera.zoom;
        // Do not wait for the subpixel tail of zoom-in to finish the rest
        // of the viewport. Pan and zoom-out still defer texture reductions.
        let moving = self.camera.moving() && (zoom.is_none() || self.camera.zooming());
        // A former five-cell pan margin can become wider than the screen
        // at high zoom. Release it before the last round of detail uploads.
        let bounds = if zoom.is_some() && !moving {
            visible.padded(1)
        } else {
            visible.window(previous.map(|v| v.bounds))
        };
        let wanted = ((self.camera.requested_unit() * scale).ceil() as u32).next_multiple_of(4);
        let bucket = previous
            .filter(|v| moving && zoom.is_none() && v.bucket <= wanted * 3 / 2)
            .map_or(wanted, |v| v.bucket);
        let next = View {
            bounds,
            songs: d.view.len(),
            bucket,
            moving,
            zoom,
        };
        if previous != Some(&next) {
            self.populate(u, d, next, warm);
        }
        let camera = &self.camera;
        let offset = |i: usize| {
            (size[i] * 0.5 + (self.origin[i] as f64 - camera.center[i]) * camera.unit) as f32
        };
        if u.get_wall_x() != offset(0) {
            u.set_wall_x(offset(0));
        }
        if u.get_wall_y() != offset(1) {
            u.set_wall_y(offset(1));
        }
        if u.get_wall_unit() != camera.unit as f32 {
            u.set_wall_unit(camera.unit as f32);
            u.set_wall_seam(seam(camera.unit) as f32);
        }
        if u.get_wall_dragging() != camera.dragging() {
            u.set_wall_dragging(camera.dragging());
        }
        let marker = self.marker(u, d);
        if marker != u.get_wall_marker() {
            u.set_wall_marker(marker);
        }
        self.hover(u);
        again
    }
}

fn seam(unit: f64) -> f64 {
    (unit * 0.042).clamp(1., 4.)
}

pub fn frame(u: &Studio, now: Instant) -> bool {
    #[cfg(windows)]
    i_slint_renderer_skia::opengl_surface::cover_frame();
    APP.with(|state| {
        let Ok(mut app) = state.try_borrow_mut() else {
            return false;
        };
        let a = &mut *app;
        a.shelf.wall.mount().project(u, &a.d, &a.shelf.cache, now)
    })
}

pub fn bind(u: &Studio) {
    let weak = u.as_weak();
    u.on_wall_input(move |kind, x, y, delta| {
        let Some(u) = weak
            .upgrade()
            .filter(|u| u.get_page() == 12 && u.get_wall_active())
        else {
            return -1;
        };
        let point = [f64::from(x), f64::from(y)];
        let now = Instant::now();
        APP.with_borrow_mut(|a| {
            let Some(wall) = a.shelf.wall.scene.as_mut() else {
                return -1;
            };
            wall.pointer = Some(point);
            match kind {
                WallGesture::Hover => {
                    wall.hover(&u);
                    return -1;
                }
                WallGesture::Press => {
                    wall.camera.press(point, now);
                    wall.hover(&u);
                }
                WallGesture::Drag => wall.camera.drag(point, now),
                WallGesture::Leave | WallGesture::Cancel => {
                    if kind == WallGesture::Cancel {
                        wall.camera.stop();
                    }
                    wall.pointer = None;
                    wall.hover(&u);
                }
                WallGesture::Wheel => wall.camera.wheel(point, delta.into(), now, u.get_still()),
                WallGesture::Release | WallGesture::Context => {
                    let menu = kind == WallGesture::Context;
                    let start = if menu {
                        wall.camera.menu_origin(point)
                    } else {
                        wall.camera.release(point, now, u.get_still())
                    };
                    if let Some(start) = start
                        && let Some(hit) = wall.slot(point)
                        && wall.slot(start) == Some(hit)
                    {
                        if menu {
                            wall.pointer = None;
                        } else {
                            wall.pinned = Some(wall.squares[hit]);
                        }
                        wall.hover(&u);
                        return hit as i32;
                    }
                }
            }
            u.window().request_redraw();
            -1
        })
    });
}
