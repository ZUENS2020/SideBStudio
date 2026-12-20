//! Stable, gapless square dissections. The camera only visits blocks that
//! intersect the viewport. No geometry or playlist is allocated per library.
const WIDTH: i64 = 16;
const HEIGHT: i64 = 11;
const COUNT: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Square {
    pub x: i64,
    pub y: i64,
    pub span: i64,
    pub index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Bounds {
    pub left: i64,
    pub top: i64,
    pub right: i64,
    pub bottom: i64,
}

impl Bounds {
    pub fn padded(self, n: i64) -> Self {
        Self {
            left: self.left - n,
            top: self.top - n,
            right: self.right + n,
            bottom: self.bottom + n,
        }
    }

    pub fn intersects(self, tile: Square) -> bool {
        tile.x < self.right
            && tile.y < self.bottom
            && tile.x + tile.span > self.left
            && tile.y + tile.span > self.top
    }

    // A small guard region absorbs sub-cell motion and reversals. Also
    // shed excess off-screen cells when zooming in on a dense grid.
    pub fn window(self, previous: Option<Self>) -> Self {
        let covers = |a: Self, b: Self| {
            a.left <= b.left && a.top <= b.top && a.right >= b.right && a.bottom >= b.bottom
        };
        previous
            .filter(|&old| covers(old, self) && covers(self.padded(5), old))
            .unwrap_or_else(|| self.padded(2))
    }

    pub fn squares(self, count: usize) -> Vec<Square> {
        if count == 0 {
            return Vec::new();
        }
        let step = stride(count);
        let mut result = Vec::new();
        for row in self.top.div_euclid(HEIGHT)..=(self.bottom - 1).div_euclid(HEIGHT) {
            for col in self.left.div_euclid(WIDTH)..=(self.right - 1).div_euclid(WIDTH) {
                let block = spiral(col, row);
                let variant = block.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 60;
                // Mirroring changes the geometry, never the reading order.
                // Stagger the sequence on subsequent laps of a small library.
                let offset = block * COUNT as u64;
                let first = (offset % count as u64) as usize;
                let rotation = ((offset / count as u64) % COUNT as u64) as usize * 5;
                for (slot, (mut x, mut y, span)) in pattern(variant).into_iter().enumerate() {
                    if variant & 1 != 0 {
                        x = WIDTH - x - span;
                    }
                    if variant & 2 != 0 {
                        y = HEIGHT - y - span;
                    }
                    x += col * WIDTH;
                    y += row * HEIGHT;
                    let ordinal = first + (slot + rotation) % COUNT;
                    let square = Square {
                        x,
                        y,
                        span,
                        index: ordinal * step % count,
                    };
                    if self.intersects(square) {
                        result.push(square);
                    }
                }
            }
        }
        result
    }
}

// Preserve each surviving square's Slint repeater slot. Only vacant slots
// and the truncated tail may move when the viewport crosses a boundary.
pub(super) fn reuse_slots(previous: &[Square], incoming: &mut [Square]) {
    use std::collections::HashMap;
    if previous.is_empty() || previous == incoming {
        return;
    }
    let mut positions: HashMap<_, _> = incoming
        .iter()
        .copied()
        .enumerate()
        .map(|(i, s)| (s, i))
        .collect();
    for (i, key) in previous.iter().take(incoming.len()).enumerate() {
        if let Some(j) = positions.remove(key)
            && i != j
        {
            incoming.swap(i, j);
            positions.insert(incoming[j], j);
        }
    }
}

// All five sizes share integer boundaries. Across variants, the top strip
// occupies the same cells while the lower six rows can change independently.
fn pattern(variant: u64) -> [(i64, i64, i64); COUNT] {
    let mut slots = [
        (0, 0, 3),
        (3, 0, 3),
        (6, 0, 5),
        (11, 0, 5),
        (0, 3, 4),
        (4, 3, 2),
        (4, 5, 3),
        (7, 5, 6),
        (13, 5, 3),
        (0, 7, 4),
        (4, 8, 3),
        (13, 8, 3),
    ];
    match (variant >> 2) % 3 {
        1 => {
            slots[7].0 = 4;
            slots[6].0 = 10;
            slots[10].0 = 10;
        }
        2 => {
            slots[7].0 = 10;
            slots[8].0 = 7;
            slots[11].0 = 7;
        }
        _ => {}
    }
    slots
}

// Number complete blocks in expanding rings. The first lap visits every
// track, even when the library isn't a multiple of the block size.
fn spiral(x: i64, y: i64) -> u64 {
    let r = x.abs().max(y.abs());
    let edge = if y == -r {
        r - x
    } else if x == -r {
        3 * r + y
    } else if y == r {
        5 * r + x
    } else {
        7 * r - y
    };
    ((2 * r + 1).pow(2) - 1 - edge) as u64
}

// Adjacent tracks often share an album. Permute by a coprime stride to
// separate them without sorting, cloning, or shuffling the playback queue.
fn stride(n: usize) -> usize {
    let mut step = (n as f64 * 0.618_033_988_75).round() as usize;
    while step > 1 {
        let (mut a, mut b) = (n, step);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        if a == 1 {
            break;
        }
        step -= 1;
    }
    step.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn panning_reuses_surviving_slots_and_keeps_the_right_songs() {
        let mut previous = Vec::new();
        let mut window = None;
        for n in -200i64..200 {
            let view = Bounds {
                left: n,
                top: n / 2,
                right: n + 34 + (n % 11),
                bottom: n / 2 + 18,
            };
            let b = view.window(window);
            let mut next = b.squares(400);
            assert!(view.squares(400).iter().all(|s| next.contains(s)));
            let expected = next.iter().copied().collect::<HashSet<_>>();
            reuse_slots(&previous, &mut next);
            for (old, new) in previous.iter().zip(&next) {
                if expected.contains(old) {
                    assert_eq!(old, new)
                }
            }
            assert_eq!(expected, next.iter().copied().collect());
            previous = next;
            window = Some(b);
        }
    }

    #[test]
    fn every_unit_is_covered_exactly_once_even_at_negative_seams() {
        let b = Bounds {
            left: -57,
            top: -40,
            right: 63,
            bottom: 49,
        };
        let mut pixels = HashSet::new();
        for s in b.squares(19) {
            assert!(s.index < 19);
            for y in s.y.max(b.top)..(s.y + s.span).min(b.bottom) {
                for x in s.x.max(b.left)..(s.x + s.span).min(b.right) {
                    assert!(pixels.insert((x, y)), "overlap at ({x},{y})");
                }
            }
        }
        assert_eq!(pixels.len() as i64, (b.right - b.left) * (b.bottom - b.top));
        assert!(b.squares(0).is_empty());
    }

    #[test]
    fn every_song_is_reachable_and_first_screen_has_no_duplicates() {
        let first = Bounds {
            left: 0,
            top: 0,
            right: WIDTH,
            bottom: HEIGHT,
        };
        for n in [1, 2, 7, 12, 13, 17, 24, 37, 72, 100_003] {
            let step = stride(n);
            let mut first_lap = HashSet::new();
            for i in 0..n {
                assert!(first_lap.insert(i * step % n));
            }
            assert_eq!(
                first
                    .squares(n)
                    .iter()
                    .map(|s| s.index)
                    .collect::<HashSet<_>>()
                    .len(),
                COUNT.min(n)
            );
        }
        let mut ids = HashSet::new();
        for y in -15..=15 {
            for x in -15..=15 {
                assert!(ids.insert(spiral(x, y)));
            }
        }
        assert_eq!(ids.len(), 31 * 31);
        assert_eq!(ids.iter().copied().max(), Some(31 * 31 - 1));
    }
}
