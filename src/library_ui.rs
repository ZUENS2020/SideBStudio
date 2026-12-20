mod loader;
mod thumbnail;
pub mod wall;

use loader::{Job, Loader, Target};

use super::*;
use std::collections::{HashMap, HashSet};
const LIMIT: usize = 60;

struct Artwork {
    image: slint::Image,
    tint: slint::Color,
    limit: u32,
    seen: u64,
}

const NEUTRAL: slint::Color = slint::Color::from_rgb_u8(69, 69, 75);

// Sample a fixed grid near the foot of the art while the decoder owns the
// pixels. Chroma weighting keeps a colorful subject from washing out on white.
fn caption_tint(pixels: &SharedPixelBuffer<slint::Rgba8Pixel>) -> slint::Color {
    let (w, h) = (pixels.width() as usize, pixels.height() as usize);
    if w == 0 || h == 0 {
        return NEUTRAL;
    }
    let mut rgb = [0u32; 3];
    let mut total = 0;
    for y in (5..16).step_by(2) {
        for x in (1..20).step_by(2) {
            let p = pixels.as_slice()[(h * y / 16) * w + w * x / 20];
            if p.a < 128 {
                continue;
            }
            let chroma = p.r.max(p.g).max(p.b) - p.r.min(p.g).min(p.b);
            let weight = (16 + u32::from(chroma)) * y as u32;
            for (sum, channel) in rgb.iter_mut().zip([p.r, p.g, p.b]) {
                *sum += weight * u32::from(channel);
            }
            total += weight;
        }
    }
    if total == 0 {
        return NEUTRAL;
    }
    let [r, g, b] = rgb.map(|v| v as f32 / total as f32);
    // Fit the dominant color below the text contrast limit, preserving hue.
    let brightness = (0.213 * r * r + 0.715 * g * g + 0.072 * b * b).sqrt();
    let scale = (94. / brightness.max(1.)).min(0.98);
    let channel = |c: f32| ((c + (c - brightness) * 0.16) * scale).clamp(10., 198.) as u8;
    slint::Color::from_rgb_u8(channel(r), channel(g), channel(b))
}

#[derive(Default)]
pub struct Shelf {
    wall: wall::Wall,
    pub chunk: usize,
    pub listening_from: i32,
    pub back: i32,
    pub detail: String,
    pub source: Vec<Vec<usize>>,
    cache: HashMap<usize, Artwork>,
    loader: Loader,
    requested: Vec<usize>,
    upcoming: Vec<usize>,
    waiting: HashMap<usize, u32>,
    epoch: u64,
    pub last_vol: f32,
    pub detail_ids: Vec<usize>,
    pub keyboard_focus: bool,
}
impl Shelf {
    pub fn release_wall(&mut self, u: &Studio) {
        self.wall.unmount(u);
    }
    #[cfg(feature = "view-tests")]
    pub fn wall_mounted(&self) -> bool {
        self.wall.mounted()
    }
    pub fn reset_art(&mut self, u: &Studio) {
        self.release_wall(u);
        self.cache.clear();
        self.loader = Loader::default();
        self.requested.clear();
        self.upcoming.clear();
        self.waiting.clear();
    }
    #[cfg(feature = "view-tests")]
    pub fn check_artwork(&self, u: &Studio) {
        assert!(self.waiting.is_empty());
        if u.get_panel() {
            for row in u.get_upcoming().iter() {
                let id = row.index as usize;
                if self.upcoming.contains(&id) {
                    assert_eq!(row.art, self.cache[&id].image);
                }
            }
        }
        if matches!(u.get_browser(), 1 | 11) {
            for row in u.get_songs().iter() {
                assert_eq!(row.art, self.cache[&(row.id as usize)].image);
            }
        }
    }
    #[cfg(feature = "view-tests")]
    pub fn home_ready(&self, u: &Studio) -> bool {
        // A window resize queues another request for the newly visible
        // columns. Waiting for the initial model alone undercounts them.
        self.source
            .iter()
            .take(home_count(u))
            .filter_map(|group| group.first())
            .all(|id| self.requested.contains(id) && self.cache.contains_key(id))
    }
    #[cfg(feature = "view-tests")]
    pub fn art_ready(&self) -> bool {
        self.waiting.is_empty() && self.wall.ready()
    }
}
// Home has exactly two rows of recent records. The recommendations may use
// any index in the page, so request them separately and ahead of those rows.
fn home_count(u: &Studio) -> usize {
    // Warm the next column before it starts entering the viewport.
    2 * (u.get_columns().max(3) as usize + 1)
}
fn featured(u: &Studio, a: &App) -> Vec<usize> {
    u.get_picks()
        .iter()
        .take(u.get_home_cols() as usize + 1)
        .filter_map(|i| a.shelf.source.get(i as usize)?.first().copied())
        .collect()
}
pub fn resize_home(u: &Studio, a: &mut App) {
    if u.get_wall_active() {
        return;
    }
    let mut ids: Vec<_> = a.d.current_or_preview().into_iter().collect();
    ids.extend(featured(u, a));
    ids.extend(
        a.shelf
            .source
            .iter()
            .take(home_count(u))
            .filter_map(|v| v.first().copied()),
    );
    load_art(u, a, ids);
}
fn artist(t: &media::Track) -> &str {
    side_b::deck::performer(t)
}
fn lead(t: &media::Track) -> &str {
    artist(t).split(" / ").next().unwrap_or("未知艺人")
}
fn album(t: &media::Track) -> &str {
    if t.album.trim().is_empty() {
        &t.title
    } else {
        &t.album
    }
}
fn publish_job(u: &Studio, a: &mut App, job: Job, pixels: Option<thumbnail::Pixels>) {
    let Job { id, path, limit } = job;
    if a.shelf.waiting.get(&id) != Some(&limit) || a.d.tracks.get(id).is_none_or(|t| t.path != path)
    {
        return;
    }
    a.shelf.waiting.remove(&id);
    let tint = pixels.as_ref().map(caption_tint).unwrap_or(NEUTRAL);
    let pic = pixels.map(slint::Image::from_rgba8).unwrap_or_default();
    if u.get_page() == 11 && a.d.view.first() == Some(&id) {
        u.set_hero(pic.clone())
    }
    let items = u.get_albums();
    for (i, group) in a.shelf.source.iter().enumerate() {
        if group.first() == Some(&id)
            && let Some(mut tile) = items.row_data(i)
            && tile.index == id as i32
        {
            tile.art = pic.clone();
            tile.tint = tint;
            items.set_row_data(i, tile)
        }
    }
    if u.get_panel() {
        let queue = u.get_upcoming();
        for i in 0..queue.row_count() {
            if a.d.s.queue.get(u.get_queue_first() as usize + i) == Some(&id)
                && let Some(mut slot) = queue.row_data(i)
                && slot.index == id as i32
            {
                slot.art = pic.clone();
                queue.set_row_data(i, slot);
            }
        }
    }
    // The table stays mounted while navigating for smooth re-entry. Its
    // offsets are valid only when the active browser uses a song view.
    if matches!(u.get_browser(), 1 | 11) {
        let rows = u.get_songs();
        for i in 0..rows.row_count() {
            if a.d.view.get(a.shelf.chunk * LIMIT + i) == Some(&id)
                && let Some(mut row) = rows.row_data(i)
                && row.id == id as i32
            {
                row.art = pic.clone();
                rows.set_row_data(i, row);
            }
        }
    }
    if a.d.current_or_preview() == Some(id) {
        u.set_cover_pending(false);
        u.set_cover(pic.clone());
        crate::glass::tint(u);
        crate::listen::request(u);
    }
    a.shelf.cache.insert(
        id,
        Artwork {
            image: pic,
            tint,
            limit,
            seen: a.shelf.epoch,
        },
    );
}

pub use thumbnail::pixels as cover_pixels;

// A full table may itself contain 60 covers. Keep its entries even if the
// queue opens, and only evict artwork that neither view needs any more.
fn trim(shelf: &mut Shelf) {
    let mut spare = Vec::new();
    let mut bytes = 0;
    for (&id, art) in &shelf.cache {
        if art.seen == shelf.epoch {
            continue;
        }
        let size = art.image.size();
        let cost = size.width as usize * size.height as usize * 4;
        bytes += cost;
        spare.push((art.seen, id, cost));
    }
    let mut count = spare.len();
    if count <= 48 && bytes <= 8 * 1024 * 1024 {
        return;
    }
    spare.sort_unstable();
    for (_, id, cost) in spare {
        if count <= 48 && bytes <= 8 * 1024 * 1024 {
            break;
        }
        shelf.cache.remove(&id);
        bytes -= cost;
        count -= 1;
    }
}

fn load_art(u: &Studio, a: &mut App, ids: Vec<usize>) {
    a.shelf.requested = ids;
    schedule(u, a, false);
}

fn schedule(u: &Studio, a: &mut App, reprioritize: bool) {
    let full = (304. * u.window().scale_factor()).round().clamp(304., 480.) as u32;
    let small = (64. * u.window().scale_factor()).ceil().clamp(80., 256.) as u32;
    // Sample at or above physical display size, including the hover zoom.
    // Quantize to avoid decoding on every single pixel of a window resize.
    let home = u.get_browser() == 12 && !u.get_wall_active();
    let picks = if home { featured(u, a) } else { Vec::new() };
    let bucket = |logical: f32| {
        ((logical * u.window().scale_factor()).ceil() as u32)
            .div_ceil(32)
            .saturating_mul(32)
            .clamp(96, full)
    };
    let card = bucket(u.get_home_target_tile().max(u.get_home_card_height()) * 1.035);
    let recent = bucket(u.get_target_tile());
    let table = matches!(u.get_browser(), 1 | 11);
    let hero = if u.get_browser() == 11 {
        a.d.view.first().copied()
    } else {
        None
    };
    let current = a.d.current_or_preview();
    let shelf = &mut a.shelf;
    if !u.get_panel() {
        shelf.upcoming.clear();
    }
    shelf.epoch += 1;
    let mut requests = Vec::new();
    let mut seen = HashSet::new();
    for (&id, queued) in shelf
        .requested
        .iter()
        .map(|i| (i, false))
        .chain(shelf.upcoming.iter().map(|i| (i, true)))
    {
        if !seen.insert(id) {
            continue;
        }
        let limit = if queued && Some(id) != current {
            small
        } else if home {
            if picks.contains(&id) { card } else { recent }
        } else if table && Some(id) != hero && Some(id) != current {
            small
        } else {
            full
        };
        if let Some(existing) = shelf.cache.get_mut(&id) {
            existing.seen = shelf.epoch;
            if existing.limit >= limit || existing.image.size().width == 0 {
                continue;
            }
        }
        if a.d.tracks.get(id).is_some() {
            requests.push((id, limit));
        }
    }
    trim(shelf);
    if !reprioritize
        && requests.len() == shelf.waiting.len()
        && requests
            .iter()
            .all(|(id, limit)| shelf.waiting.get(id) == Some(limit))
    {
        return;
    }
    if !shelf.upcoming.is_empty() {
        // The open queue sits in front of the page. Keep the page's larger
        // size for shared rows, but bring visible queue artwork to the front.
        requests.sort_by_cached_key(|&(id, _)| {
            if current == Some(id) {
                0
            } else {
                shelf
                    .upcoming
                    .iter()
                    .position(|&v| v == id)
                    .map_or(usize::MAX, |i| i + 1)
            }
        });
    }
    shelf.waiting.clear();
    let jobs = requests
        .into_iter()
        .map(|(id, limit)| {
            shelf.waiting.insert(id, limit);
            Job {
                id,
                limit,
                path: a.d.tracks[id].path.clone(),
            }
        })
        .collect();
    shelf.loader.submit(u, jobs, Target::Shelf);
}
/// Keep a moving strip of queue rows, even for six-figure libraries. Artwork
/// decoding is limited to the viewport and a few items on either side.
pub fn queue(u: &Studio, a: &mut App, jump: bool) {
    let q = &a.d.s.queue;
    let count = q.len();
    let height = (u.get_queue_height() - 104.).max(1.);
    let rows = (height / 58.).ceil() as usize;
    let cursor = a.d.s.cursor.min(count.saturating_sub(1));
    u.set_cursor(cursor as i32);
    u.set_queue_count(count as i32);
    if jump {
        let offset =
            (cursor.saturating_sub(1) as f32 * 58.).min((count as f32 * 58. - height).max(0.));
        u.set_queue_y(-offset)
    }
    let top = ((-u.get_queue_y() / 58.) as usize).min(count.saturating_sub(1));
    let capacity = LIMIT.max(rows + 12);
    let start = (top / 12 * 12)
        .saturating_sub(12)
        .min(count.saturating_sub(capacity));
    let old = u.get_upcoming();
    if jump
        || start as i32 != u.get_queue_first()
        || old.row_count() != capacity.min(count)
        || old.row_count() > 0
            && old
                .row_data(top - start)
                .is_none_or(|x| q.get(top).copied() != Some(x.index as usize))
    {
        let list = q
            .iter()
            .skip(start)
            .take(capacity)
            .map(|&id| {
                let Some(t) = a.d.tracks.get(id) else {
                    return Tile::default();
                };
                Tile {
                    name: t.title.as_str().into(),
                    sub: artist(t).into(),
                    index: id as i32,
                    art: a
                        .shelf
                        .cache
                        .get(&id)
                        .map(|p| p.image.clone())
                        .unwrap_or_default(),
                    tint: NEUTRAL,
                }
            })
            .collect::<Vec<_>>();
        u.set_queue_first(start as i32);
        u.set_upcoming(ModelRc::new(VecModel::from(list)));
    }
    let pending = q
        .iter()
        .skip(top.saturating_sub(2))
        .take(rows + 5)
        .copied()
        .collect();
    if jump || a.shelf.upcoming != pending {
        a.shelf.upcoming = pending;
        schedule(u, a, true);
    }
}
fn groups(d: &Deck, pg: i32) -> Vec<Vec<usize>> {
    let mut by_key = HashMap::new();
    let mut result: Vec<Vec<usize>> = vec![];
    for &id in &d.view {
        let t = &d.tracks[id];
        let key = if pg == 10 {
            (artist(t), "")
        } else {
            (album(t), lead(t))
        };
        let at = *by_key.entry(key).or_insert_with(|| {
            result.push(vec![]);
            result.len() - 1
        });
        result[at].push(id)
    }
    if pg == 0 || pg == 12 {
        result.sort_by_cached_key(|group| {
            std::cmp::Reverse(
                group
                    .iter()
                    .map(|&id| d.tracks[id].stamp)
                    .max()
                    .unwrap_or(0),
            )
        })
    } else {
        result.sort_by_cached_key(|g| {
            let t = &d.tracks[g[0]];
            if pg == 10 { artist(t) } else { album(t) }.to_lowercase()
        })
    }
    result
}
// Keep the table alive during playback and page changes. A play/pause,
// metadata refresh or a new favorite only invalidates rows that changed.
pub(super) fn reconcile<T: PartialEq + Clone + 'static>(
    old: ModelRc<T>,
    next: Vec<T>,
) -> ModelRc<T> {
    if old.row_count() != next.len() {
        return ModelRc::new(VecModel::from(next));
    }
    for (i, item) in next.into_iter().enumerate() {
        if old.row_data(i).as_ref() != Some(&item) {
            old.set_row_data(i, item)
        }
    }
    old
}
pub fn rebuild(u: &Studio, a: &mut App) {
    let pg = u.get_page();
    let d = &a.d;
    let shelf = &mut a.shelf;
    if pg == 12 {
        u.set_home_has_music(!d.view.is_empty());
        u.set_wall_current(d.current().map_or(-1, |id| id as i32));
    }
    if pg == 2 && u.get_underlay() {
        shelf.wall.pause();
    } else if pg != 12 || !u.get_wall_active() {
        shelf.release_wall(u);
    }
    let img = |i: &usize| {
        shelf
            .cache
            .get(i)
            .map(|p| p.image.clone())
            .unwrap_or_default()
    };
    let actual = d.current_or_preview();
    let mut pending: Vec<_> = actual.into_iter().collect();
    let pic = actual.as_ref().map(img).unwrap_or_default();
    u.set_cover_pending(actual.is_some_and(|i| !shelf.cache.contains_key(&i)));
    if u.get_cover() != pic {
        u.set_cover(pic);
        crate::glass::tint(u);
    }
    crate::listen::request(u);
    u.set_now_fav(actual.is_some_and(|id| d.favorite(id)));
    #[cfg(windows)]
    crate::taskbar::sync(u);
    if pg == 12 && u.get_wall_active() {
        // The wall needs neither a full album grouping nor the two shelves.
        if !shelf.source.is_empty() {
            shelf.source.clear();
            u.set_albums(Default::default());
            u.set_picks(Default::default());
        }
        u.set_heading("主页".into());
        u.set_chunk(0);
        u.set_chunks(1);
        u.window().request_redraw();
        load_art(u, a, pending);
        return;
    }
    if pg == 2 || crate::preferences::is_pane(pg) {
        load_art(u, a, pending);
        return;
    }
    let mut rows = vec![];
    let mut tiles = vec![];
    shelf.source.clear();
    let mut length = d.view.len();
    let title = match pg {
        0 => "最近添加",
        9 => "专辑",
        10 => "艺人",
        11 => shelf.detail.as_str(),
        _ => {
            if !d.query.is_empty() {
                "搜索结果"
            } else if let Some(root) = d.collection.and_then(|i| d.s.roots.get(i)) {
                side_b::collections::name(root)
            } else if d.kind == ALL {
                ALL
            } else if d.kind == "播放队列" {
                "待播清单"
            } else if d.kind == FAV {
                "喜欢的歌曲"
            } else {
                &d.kind
            }
        }
    };
    u.set_heading(title.into());
    if pg == 11
        && let Some(i) = d.view.first()
    {
        u.set_hero(img(i));
        u.set_detail_by(
            if shelf.back == 10 {
                "艺人"
            } else if d.view.len() > 1 {
                lead(&d.tracks[*i])
            } else {
                artist(&d.tracks[*i])
            }
            .into(),
        )
    }
    if matches!(pg, 0 | 9 | 10 | 12 | 13) {
        let groups = groups(d, pg);
        length = groups.len();
        if pg == 12 {
            let mut picks = (0..length.min(LIMIT)).collect::<Vec<_>>();
            picks.sort_by_cached_key(|&i| {
                (
                    std::cmp::Reverse(
                        groups[i]
                            .iter()
                            .map(|id| d.s.counts.get(id).copied().unwrap_or(0))
                            .max()
                            .unwrap_or(0),
                    ),
                    std::cmp::Reverse(i),
                )
            });
            pending.extend(
                picks
                    .iter()
                    .take(u.get_home_cols() as usize + 1)
                    .map(|i| groups[*i][0]),
            );
            u.set_picks(ModelRc::new(VecModel::from(
                picks
                    .into_iter()
                    .take(6)
                    .map(|i| i as i32)
                    .collect::<Vec<_>>(),
            )));
        }
        shelf.chunk = shelf.chunk.min(length.saturating_sub(1) / LIMIT);
        for group in groups.into_iter().skip(shelf.chunk * LIMIT).take(LIMIT) {
            let id = group[0];
            let t = &d.tracks[id];
            if match pg {
                12 => tiles.len() < home_count(u),
                13 => tiles.len() < 9,
                _ => true,
            } {
                pending.push(id);
            }
            tiles.push(Tile {
                name: if pg == 10 { artist(t) } else { album(t) }.into(),
                sub: if pg == 10 {
                    format!("{} 首歌曲", group.len())
                } else if group.len() > 1 {
                    lead(t).to_string()
                } else {
                    artist(t).to_string()
                }
                .into(),
                art: img(&id),
                tint: shelf.cache.get(&id).map(|p| p.tint).unwrap_or(NEUTRAL),
                index: id as i32,
            });
            shelf.source.push(group);
        }
    } else if matches!(pg, 1 | 11) {
        shelf.chunk = shelf.chunk.min(length.saturating_sub(1) / LIMIT);
        let enabled = cfg!(test) || side_b::lyrics::enabled();
        let current = d.current();
        let columns = u.get_track_columns();
        let format = columns.iter().any(|c| c.field == "format");
        let counts = columns.iter().any(|c| c.field == "plays");

        for (i, &id) in d
            .view
            .iter()
            .enumerate()
            .skip(shelf.chunk * LIMIT)
            .take(LIMIT)
        {
            let t = &d.tracks[id];
            pending.push(id);
            rows.push(Row {
                num: (i + 1).to_string().into(),
                plays: if counts {
                    d.s.counts
                        .get(&id)
                        .copied()
                        .unwrap_or_default()
                        .min(i32::MAX as u32) as i32
                } else {
                    0
                },
                file_type: if !format {
                    Default::default()
                } else if side_b::provider::split(&t.path).is_some() {
                    "在线".into()
                } else {
                    media::extension(std::path::Path::new(&t.path))
                        .to_ascii_uppercase()
                        .into()
                },
                id: id as i32,
                words: enabled && d.has_lyrics(t),
                art: img(&id),
                title: t.title.as_str().into(),
                artist: artist(t).into(),
                album: album(t).into(),
                idx: i as i32,
                selected: a.files.marked.contains(&id),
                focused: shelf.keyboard_focus && i == d.focus && a.files.marked.is_empty(),
                active: current == Some(id),
                fav: d.favorite(id),
                sub: clock(t.seconds).into(),
            })
        }
    }
    let minutes = || (d.view.iter().map(|i| d.tracks[*i].seconds).sum::<f32>() / 60.).round();
    u.set_subtitle(
        match pg {
            0 | 9 => format!("{} 张专辑  ·  {} 首歌曲", length, d.view.len()),
            10 => format!("{length} 位艺人"),
            1 if d.collection.is_some() => {
                format!("{length} 首歌曲  ·  {}", d.s.roots[d.collection.unwrap()])
            }
            1 if d.kind == ALL && d.query.is_empty() => format!(
                "{length} 首歌曲  ·  {} 个文件夹  ·  {} 分钟",
                d.s.roots.len(),
                minutes()
            ),
            _ => format!("{length} 首歌曲  ·  {} 分钟", minutes()),
        }
        .into(),
    );
    u.set_chunks(length.div_ceil(LIMIT) as i32);
    u.set_chunk(shelf.chunk as i32);
    if matches!(pg, 1 | 11) {
        u.set_songs(reconcile(u.get_songs(), rows));
    }
    if matches!(pg, 0 | 9 | 10 | 12 | 13) {
        u.set_albums(reconcile(u.get_albums(), tiles));
    }
    load_art(u, a, pending);
}
pub fn navigate(u: &Studio, a: &mut App, n: i32) {
    a.files.clear_selection();
    a.shelf.chunk = 0;
    u.set_query("".into());
    u.set_target("".into());
    a.d.query.clear();
    a.d.select(
        [ALL, ALL, ALL, ALL, FAV, "最近播放", "常听歌曲"]
            .get(n as usize)
            .unwrap_or(&ALL),
    );
    u.set_page(match n {
        0 => 0,
        1 => 10,
        2 => 9,
        7 => 12,
        8 => 13,
        9 => 17,
        _ => 1,
    });
    u.window().set_fullscreen(false);
}
pub fn click(u: &Studio, a: &mut App, k: &str, n: i32) -> media::Result<()> {
    let d = &mut a.d;
    let i = n as usize;
    match k {
        "nav" => navigate(u, a, n),
        "home-view" => u.set_wall_mode(!u.get_wall_mode()),
        "back" => {
            if u.get_page() == 11 {
                let back = a.shelf.back;
                navigate(
                    u,
                    a,
                    if back == 12 {
                        7
                    } else if back == 10 {
                        1
                    } else if back == 9 {
                        2
                    } else {
                        0
                    },
                )
            } else {
                navigate(u, a, 0)
            }
        }
        "chunk" => a.shelf.chunk = a.shelf.chunk.saturating_add_signed(n as isize),
        "album" | "tile-play" => {
            if let Some(v) = a.shelf.source.get(i).cloned() {
                if k == "tile-play" {
                    let old = std::mem::replace(&mut d.view, v);
                    let previous = d.focus;
                    let res = d.play_view(0);
                    d.view = old;
                    d.focus = previous;
                    res?;
                } else {
                    a.shelf.detail = u.get_albums().row_data(i).unwrap().name.into();
                    a.shelf.back = u.get_page();
                    a.shelf.chunk = 0;
                    d.view = v.clone();
                    a.shelf.detail_ids = v;
                    d.focus = 0;
                    u.set_page(11);
                }
            }
        }
        "like" | "like-now" | "fav" => {
            let selected = if k == "fav" {
                d.preview()
            } else if k == "like" {
                d.view.get(i).copied()
            } else {
                d.current()
            };
            if let Some(id) = selected {
                if let Some((mount, key)) = side_b::provider::split(&d.tracks[id].path) {
                    return crate::sources::favorite(u, mount, key);
                }
                let fav = d.s.lists.entry(FAV.into()).or_default();
                if fav.contains(&id) {
                    fav.retain(|v| *v != id)
                } else {
                    fav.push(id)
                }
                if d.kind == FAV {
                    d.refresh()
                }
                d.save()
            }
        }
        "focus" => {
            if i < d.view.len() {
                d.focus = i
            }
        }
        "all" | "random" => {
            if k == "random" {
                d.s.mode = 2;
            } else if d.s.mode == 2 {
                d.s.mode = 3;
            }
            if !d.view.is_empty() {
                if matches!(u.get_page(), 0 | 9 | 10 | 12) {
                    let items = groups(d, u.get_page()).into_iter().flatten().collect();
                    let old = std::mem::replace(&mut d.view, items);
                    let res = d.play_view(if k == "all" {
                        0
                    } else {
                        rand::random_range(0..d.view.len())
                    });
                    d.view = old;
                    d.focus = d
                        .current()
                        .and_then(|id| d.view.iter().position(|p| *p == id))
                        .unwrap_or(0);
                    res?
                } else {
                    d.play_view(if k == "all" {
                        0
                    } else {
                        rand::random_range(0..d.view.len())
                    })?
                }
            }
        }
        "mute" => {
            if d.s.volume > 0. {
                a.shelf.last_vol = d.s.volume;
                d.volume(0.)
            } else {
                d.volume(if a.shelf.last_vol > 0. {
                    a.shelf.last_vol
                } else {
                    0.2
                })
            }
        }
        "toggle" if d.current().is_none() => d.play_view(d.focus)?,
        _ => d.action(k, n)?,
    }
    Ok(())
}
#[test]
fn grouping() {
    let mut d = Deck::load(rusqlite::Connection::open_in_memory().unwrap());
    d.install(vec![
        media::Track {
            artist: "A".into(),
            album: "One".into(),
            ..Default::default()
        },
        media::Track {
            artist: "A".into(),
            album: "One".into(),
            ..Default::default()
        },
        media::Track {
            artist: "A".into(),
            album: "Two".into(),
            stamp: 20,
            ..Default::default()
        },
    ]);
    assert_eq!(groups(&d, 0), vec![vec![2], vec![0, 1]]);
    assert_eq!(groups(&d, 10).len(), 1);
    d.tracks[0].artist = "A / C".into();
    assert_eq!(groups(&d, 9).len(), 2);
}
