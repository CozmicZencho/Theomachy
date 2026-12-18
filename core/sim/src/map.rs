//! The tile map and its procedural generation.
//!
//! Generation uses integer value noise only, so the same seed builds the same
//! map on every machine.

use crate::region::{Region, RegionId};
use crate::rng::hash2;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::VecDeque;

/// What a tile is. The numeric values are part of the C ABI: Unity reads
/// them as bytes, so do not reorder.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Terrain {
    Water = 0,
    Grass = 1,
    Forest = 2,
    Hills = 3,
    Berries = 4,
}

/// The goods villagers gather and the village stores.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Resource {
    Food = 0,
    Wood = 1,
    Stone = 2,
}

impl Terrain {
    pub fn resource(self) -> Option<Resource> {
        match self {
            Terrain::Berries => Some(Resource::Food),
            Terrain::Forest => Some(Resource::Wood),
            Terrain::Hills => Some(Resource::Stone),
            Terrain::Water | Terrain::Grass => None,
        }
    }

    pub fn walkable(self) -> bool {
        self != Terrain::Water
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tile {
    pub terrain: Terrain,
    /// Units of the tile's resource left to gather.
    pub amount: u16,
}

pub const FOREST_WOOD: u16 = 40;
pub const HILLS_STONE: u16 = 60;
pub const BERRY_FOOD: u16 = 30;

/// Identifies an island: a group of land tiles joined edge to edge. Ids
/// count from 0 in the order islands are first met scanning rows from
/// (0, 0), so they are the same on every machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct IslandId(pub u32);

impl IslandId {
    /// Stored for water tiles, which belong to no island.
    pub const NONE: IslandId = IslandId(u32::MAX);
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Island {
    pub id: IslandId,
    pub land_tiles: u32,
    /// The island's land tile closest to its centre of mass.
    pub center: (i32, i32),
}

/// Tiles between candidate island centres. Each cell of this grid holds at
/// most one island, so it sets how many islands a map of a given size has
/// (about one per cell, minus the empty ones).
pub const ISLAND_CELL: i32 = 32;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Map {
    pub width: u32,
    pub height: u32,
    pub tiles: Vec<Tile>,
    /// Bumped whenever any tile's terrain changes, so renderers can skip
    /// rebuilding when nothing visible changed.
    pub revision: u32,
    /// Every island, indexed by `IslandId`. Fixed at generation: no rule
    /// turns land into water or back.
    pub islands: Vec<Island>,
    /// The island of each tile, row by row; `IslandId::NONE` for water.
    pub tile_island: Vec<IslandId>,
    /// Every region (province), indexed by `RegionId`. Fixed at generation.
    pub regions: Vec<Region>,
    /// The region of each tile, row by row; `RegionId::NONE` for water.
    pub tile_region: Vec<RegionId>,
    /// Reused working memory for [`Map::find_path`], so a search costs what
    /// it explores instead of clearing a map-sized buffer every time. Not
    /// game state: never saved or hashed, and a fresh one gives the same
    /// paths.
    #[serde(skip)]
    search: RefCell<Search>,
}

/// Working memory for path searches. A tile's `came_from` entry is valid
/// only when its `seen` stamp equals the current search's `stamp`, so
/// starting a new search is one increment, not a clear.
#[derive(Clone, Debug, Default)]
struct Search {
    came_from: Vec<u32>,
    seen: Vec<u32>,
    stamp: u32,
    queue: VecDeque<(i32, i32)>,
}

impl Map {
    /// Builds the map for `(seed, width, height)`. Every tile's terrain is a
    /// pure function of the seed, its coordinates and the map size (no
    /// generator state is carried from tile to tile), so later the world can
    /// be generated in chunks with identical results.
    pub fn generate(seed: u64, width: u32, height: u32) -> Self {
        let width = width.clamp(16, 512);
        let height = height.clamp(16, 512);
        let mut tiles = Vec::with_capacity((width * height) as usize);
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                let terrain = generate_terrain(seed, x, y, width as i32, height as i32);
                tiles.push(Tile { terrain, amount: full_amount(terrain) });
            }
        }
        let mut map = Map {
            width,
            height,
            tiles,
            revision: 0,
            islands: Vec::new(),
            tile_island: Vec::new(),
            regions: Vec::new(),
            tile_region: Vec::new(),
            search: RefCell::default(),
        };
        // Islands and regions are labelled over the whole map once its
        // terrain exists. Chunked generation (0.7) will need them derived
        // per chunk, or from coarser structure that is itself per tile.
        map.label_islands();
        map.build_regions(seed);
        map
    }

    /// Labels every connected group of land tiles (edge neighbours only) as
    /// an island, in row-scan order.
    fn label_islands(&mut self) {
        self.tile_island = vec![IslandId::NONE; self.tiles.len()];
        self.islands.clear();
        let mut queue = std::collections::VecDeque::new();
        for start in 0..self.tiles.len() {
            if self.tile_island[start] != IslandId::NONE || !self.tiles[start].terrain.walkable() {
                continue;
            }
            let id = IslandId(self.islands.len() as u32);
            let (mut count, mut sum_x, mut sum_y) = (0u64, 0u64, 0u64);
            self.tile_island[start] = id;
            queue.push_back(start);
            while let Some(i) = queue.pop_front() {
                let (x, y) = self.coords(i);
                count += 1;
                sum_x += x as u64;
                sum_y += y as u64;
                for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if !self.in_bounds(nx, ny) {
                        continue;
                    }
                    let ni = self.index(nx, ny);
                    if self.tile_island[ni] == IslandId::NONE && self.tiles[ni].terrain.walkable() {
                        self.tile_island[ni] = id;
                        queue.push_back(ni);
                    }
                }
            }
            // Centre of mass, then the island's own tile nearest to it (it may
            // fall in a bay). Ties go to the first tile in scan order.
            let (cx, cy) = ((sum_x / count) as i32, (sum_y / count) as i32);
            let center = (start..self.tiles.len())
                .filter(|&i| self.tile_island[i] == id)
                .map(|i| self.coords(i))
                .min_by_key(|&(x, y)| ((x - cx) * (x - cx) + (y - cy) * (y - cy), y, x))
                .expect("an island has at least one tile");
            self.islands.push(Island { id, land_tiles: count as u32, center });
        }
    }

    /// The island a tile belongs to, or `None` for water and off-map tiles.
    pub fn island_at(&self, x: i32, y: i32) -> Option<IslandId> {
        self.in_bounds(x, y).then(|| self.tile_island[self.index(x, y)]).filter(|&id| id != IslandId::NONE)
    }

    /// The largest island (the first one on a tie), or `None` if the map has
    /// no land at all.
    pub fn largest_island(&self) -> Option<&Island> {
        self.islands.iter().max_by_key(|i| (i.land_tiles, std::cmp::Reverse(i.id)))
    }

    /// `(x, y)` of a tile index.
    pub fn coords(&self, i: usize) -> (i32, i32) {
        ((i as u32 % self.width) as i32, (i as u32 / self.width) as i32)
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height
    }

    pub fn index(&self, x: i32, y: i32) -> usize {
        (y as u32 * self.width + x as u32) as usize
    }

    pub fn get(&self, x: i32, y: i32) -> Option<&Tile> {
        self.in_bounds(x, y).then(|| &self.tiles[self.index(x, y)])
    }

    pub fn get_mut(&mut self, x: i32, y: i32) -> Option<&mut Tile> {
        if self.in_bounds(x, y) {
            let i = self.index(x, y);
            Some(&mut self.tiles[i])
        } else {
            None
        }
    }

    pub fn set_terrain(&mut self, x: i32, y: i32, terrain: Terrain) {
        if let Some(tile) = self.get_mut(x, y) {
            if tile.terrain != terrain {
                tile.terrain = terrain;
                tile.amount = full_amount(terrain);
                self.revision = self.revision.wrapping_add(1);
            }
        }
    }

    /// The walkable tile closest to `(x, y)`, searching outward in rings.
    pub fn nearest_walkable(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let max_r = self.width.max(self.height) as i32;
        for r in 0..max_r {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue; // only the ring's edge
                    }
                    let (tx, ty) = (x + dx, y + dy);
                    if self.get(tx, ty).is_some_and(|t| t.terrain.walkable()) {
                        return Some((tx, ty));
                    }
                }
            }
        }
        None
    }

    /// Breadth-first search over walkable tiles from `start` to the nearest
    /// tile where `is_goal` holds. Returns the steps to take, first step last
    /// (so callers can `pop()`), excluding `start`. Neighbours are always
    /// visited in the same order, so the result is deterministic.
    pub fn find_path(
        &self,
        start: (i32, i32),
        is_goal: impl FnMut(i32, i32, &Tile) -> bool,
    ) -> Option<Vec<(i32, i32)>> {
        self.search_path(start, i32::MAX, is_goal)
    }

    /// Like [`Map::find_path`], but never strays more than `radius` tiles
    /// from `start` along either axis, so a goal that can't be reached
    /// costs a small search, not the whole island.
    pub fn find_path_near(
        &self,
        start: (i32, i32),
        radius: i32,
        is_goal: impl FnMut(i32, i32, &Tile) -> bool,
    ) -> Option<Vec<(i32, i32)>> {
        self.search_path(start, radius, is_goal)
    }

    fn search_path(
        &self,
        start: (i32, i32),
        radius: i32,
        mut is_goal: impl FnMut(i32, i32, &Tile) -> bool,
    ) -> Option<Vec<(i32, i32)>> {
        if !self.in_bounds(start.0, start.1) {
            return None;
        }
        let start_tile = &self.tiles[self.index(start.0, start.1)];
        if is_goal(start.0, start.1, start_tile) {
            return Some(Vec::new());
        }
        let mut guard = self.search.borrow_mut();
        let search = &mut *guard;
        if search.seen.len() != self.tiles.len() {
            search.came_from = vec![0; self.tiles.len()];
            search.seen = vec![0; self.tiles.len()];
            search.stamp = 0;
        }
        search.stamp = search.stamp.wrapping_add(1);
        if search.stamp == 0 {
            // Wrapped after 4 billion searches: old stamps could look fresh.
            search.seen.fill(0);
            search.stamp = 1;
        }
        let stamp = search.stamp;
        let start_i = self.index(start.0, start.1);
        search.seen[start_i] = stamp;
        search.came_from[start_i] = start_i as u32;
        search.queue.clear();
        search.queue.push_back(start);
        while let Some((x, y)) = search.queue.pop_front() {
            for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                let (nx, ny) = (x + dx, y + dy);
                if (nx - start.0).abs() > radius || (ny - start.1).abs() > radius {
                    continue;
                }
                let Some(tile) = self.get(nx, ny) else { continue };
                let ni = self.index(nx, ny);
                if search.seen[ni] == stamp || !tile.terrain.walkable() {
                    continue;
                }
                search.seen[ni] = stamp;
                search.came_from[ni] = self.index(x, y) as u32;
                if is_goal(nx, ny, tile) {
                    let mut path = Vec::new();
                    let mut i = ni;
                    while i != start_i {
                        path.push(((i as u32 % self.width) as i32, (i as u32 / self.width) as i32));
                        i = search.came_from[i] as usize;
                    }
                    return Some(path);
                }
                search.queue.push_back((nx, ny));
            }
        }
        None
    }
}

/// The terrain of one tile, from the seed, its coordinates and the map size
/// alone.
fn generate_terrain(seed: u64, x: i32, y: i32, width: i32, height: i32) -> Terrain {
    // Two octaves of value noise, 0..=255.
    let elevation = (noise(seed, x, y, 16) * 3 + noise(seed ^ 1, x, y, 6)) / 4;
    let moisture = noise(seed ^ 2, x, y, 12);
    // 0 at an island's centre, 256 at its rim, growing beyond.
    let falloff = island_falloff(seed, x, y);
    let mut h = elevation + 150 - falloff * 160 / 256;
    // The map's border is always sea, so no island is cut off by the edge.
    let edge = x.min(y).min(width - 1 - x).min(height - 1 - y);
    if edge < 3 {
        h -= (3 - edge) * 80;
    }
    if h < 90 {
        Terrain::Water
    } else if elevation > 165 && h > 150 {
        Terrain::Hills
    } else if moisture > 150 {
        Terrain::Forest
    } else if hash2(seed ^ 3, x, y) % 14 == 0 {
        Terrain::Berries
    } else {
        Terrain::Grass
    }
}

/// How far `(x, y)` lies from the nearest island centre, scaled so 256 is
/// that island's radius. Island centres sit one per [`ISLAND_CELL`] grid
/// cell, jittered, and some cells are left empty, so the sea between them
/// splits the land into several islands of different sizes.
fn island_falloff(seed: u64, x: i32, y: i32) -> i32 {
    let (gx, gy) = (x.div_euclid(ISLAND_CELL), y.div_euclid(ISLAND_CELL));
    let mut best = i32::MAX;
    for cy in gy - 1..=gy + 1 {
        for cx in gx - 1..=gx + 1 {
            let h = hash2(seed ^ 0x4953_4C45, cx, cy); // "ISLE"
            if h % 100 < 15 {
                continue; // open sea
            }
            let jitter = |bits: u64| (bits % (ISLAND_CELL as u64 / 2)) as i32 + ISLAND_CELL / 4;
            let ox = cx * ISLAND_CELL + jitter(h >> 8);
            let oy = cy * ISLAND_CELL + jitter(h >> 24);
            // Radius 35% to 55% of a cell.
            let r = ISLAND_CELL * (35 + ((h >> 40) % 21) as i32) / 100;
            let (dx, dy) = (x - ox, y - oy);
            best = best.min((dx * dx + dy * dy) * 256 / (r * r));
        }
    }
    best.min(4096)
}

fn full_amount(terrain: Terrain) -> u16 {
    match terrain {
        Terrain::Forest => FOREST_WOOD,
        Terrain::Hills => HILLS_STONE,
        Terrain::Berries => BERRY_FOOD,
        Terrain::Water | Terrain::Grass => 0,
    }
}

/// Integer value noise in 0..=255 with lattice spacing `cell`.
fn noise(seed: u64, x: i32, y: i32, cell: i32) -> i32 {
    let gx = x.div_euclid(cell);
    let gy = y.div_euclid(cell);
    let fx = x.rem_euclid(cell);
    let fy = y.rem_euclid(cell);
    let v = |ix: i32, iy: i32| (hash2(seed, ix, iy) & 0xFF) as i32;
    let top = v(gx, gy) * (cell - fx) + v(gx + 1, gy) * fx;
    let bottom = v(gx, gy + 1) * (cell - fx) + v(gx + 1, gy + 1) * fx;
    (top * (cell - fy) + bottom * fy) / (cell * cell)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_map() {
        let a = Map::generate(99, 64, 64);
        let b = Map::generate(99, 64, 64);
        assert_eq!(a.tiles, b.tiles);
        assert_eq!(a.islands, b.islands);
        assert_eq!(a.tile_island, b.tile_island);
    }

    #[test]
    fn several_islands_labelled_consistently() {
        for seed in [1, 7, 12345] {
            let m = Map::generate(seed, 128, 128);
            assert!(m.islands.len() >= 3, "seed {seed}: only {} islands", m.islands.len());
            let mut counts = vec![0u32; m.islands.len()];
            for (i, tile) in m.tiles.iter().enumerate() {
                let island = m.tile_island[i];
                assert_eq!(island == IslandId::NONE, !tile.terrain.walkable());
                if island != IslandId::NONE {
                    counts[island.0 as usize] += 1;
                    // Land next to land is on the same island.
                    let (x, y) = m.coords(i);
                    for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                        if let Some(other) = m.island_at(nx, ny) {
                            assert_eq!(other, island);
                        }
                    }
                }
            }
            for island in &m.islands {
                assert_eq!(counts[island.id.0 as usize], island.land_tiles);
                assert_eq!(m.island_at(island.center.0, island.center.1), Some(island.id));
            }
        }
    }

    #[test]
    fn map_border_is_sea() {
        let m = Map::generate(3, 96, 64);
        for x in 0..96 {
            assert_eq!(m.get(x, 0).unwrap().terrain, Terrain::Water);
            assert_eq!(m.get(x, 63).unwrap().terrain, Terrain::Water);
        }
        for y in 0..64 {
            assert_eq!(m.get(0, y).unwrap().terrain, Terrain::Water);
            assert_eq!(m.get(95, y).unwrap().terrain, Terrain::Water);
        }
    }

    #[test]
    fn path_reaches_goal_around_water() {
        let mut m = Map::generate(5, 16, 16);
        m.tiles.fill(Tile { terrain: Terrain::Grass, amount: 0 });
        // A wall of water with one gap at the bottom.
        for y in 0..15 {
            m.set_terrain(8, y, Terrain::Water);
        }
        let path = m.find_path((2, 2), |x, y, _| (x, y) == (12, 2)).unwrap();
        assert_eq!(path.first(), Some(&(12, 2)));
        assert!(path.contains(&(8, 15)), "must use the gap");
        assert!(path.iter().all(|&(x, y)| m.get(x, y).unwrap().terrain.walkable()));
    }

    #[test]
    fn reused_search_memory_gives_the_same_paths() {
        let used = Map::generate(12345, 64, 64);
        let goal = |_: i32, _: i32, t: &Tile| t.terrain == Terrain::Hills;
        // Many searches through one map's scratch, each checked against a
        // freshly loaded copy (whose scratch starts empty).
        for (x, y) in [(10, 10), (30, 30), (50, 20), (20, 50), (10, 10)] {
            let fresh: Map = postcard::from_bytes(&postcard::to_allocvec(&used).unwrap()).unwrap();
            assert_eq!(used.find_path((x, y), goal), fresh.find_path((x, y), goal));
        }
    }

    #[test]
    fn different_seed_different_map() {
        let a = Map::generate(1, 64, 64);
        let b = Map::generate(2, 64, 64);
        assert_ne!(a.tiles, b.tiles);
    }

    #[test]
    fn map_has_land_water_and_every_resource() {
        let m = Map::generate(12345, 64, 64);
        for t in [Terrain::Water, Terrain::Grass, Terrain::Forest, Terrain::Hills, Terrain::Berries] {
            assert!(m.tiles.iter().any(|tile| tile.terrain == t), "missing {t:?}");
        }
    }
}
