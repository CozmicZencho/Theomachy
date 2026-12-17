//! The tile map and its procedural generation.
//!
//! Generation uses integer value noise only, so the same seed builds the same
//! map on every machine.

use crate::rng::{hash2, Rng};
use serde::{Deserialize, Serialize};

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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Map {
    pub width: u32,
    pub height: u32,
    pub tiles: Vec<Tile>,
    /// Bumped whenever any tile's terrain changes, so renderers can skip
    /// rebuilding when nothing visible changed.
    pub revision: u32,
}

impl Map {
    pub fn generate(seed: u64, width: u32, height: u32) -> Self {
        let width = width.clamp(16, 512);
        let height = height.clamp(16, 512);
        let mut tiles = Vec::with_capacity((width * height) as usize);
        let mut rng = Rng::new(seed ^ 0x6D61_7067_656E); // "mapgen"
        let cx = width as i32 / 2;
        let cy = height as i32 / 2;
        let edge_r2 = (cx.min(cy) * cx.min(cy)).max(1);

        for y in 0..height as i32 {
            for x in 0..width as i32 {
                // Two octaves of value noise, 0..=255.
                let elevation = (noise(seed, x, y, 16) * 3 + noise(seed ^ 1, x, y, 6)) / 4;
                let moisture = noise(seed ^ 2, x, y, 12);

                // Push edges down so the land forms an island.
                let dx = x - cx;
                let dy = y - cy;
                let falloff = (dx * dx + dy * dy) * 150 / edge_r2;
                let h = elevation - falloff + 60;

                let terrain = if h < 90 {
                    Terrain::Water
                } else if h > 185 {
                    Terrain::Hills
                } else if moisture > 150 {
                    Terrain::Forest
                } else if rng.chance(1, 14) {
                    Terrain::Berries
                } else {
                    Terrain::Grass
                };
                tiles.push(Tile { terrain, amount: full_amount(terrain) });
            }
        }

        Map { width, height, tiles, revision: 0 }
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
        mut is_goal: impl FnMut(i32, i32, &Tile) -> bool,
    ) -> Option<Vec<(i32, i32)>> {
        if !self.in_bounds(start.0, start.1) {
            return None;
        }
        let start_tile = &self.tiles[self.index(start.0, start.1)];
        if is_goal(start.0, start.1, start_tile) {
            return Some(Vec::new());
        }
        const UNSEEN: u32 = u32::MAX;
        let mut came_from = vec![UNSEEN; self.tiles.len()];
        let start_i = self.index(start.0, start.1);
        came_from[start_i] = start_i as u32;
        let mut queue = std::collections::VecDeque::from([start]);
        while let Some((x, y)) = queue.pop_front() {
            for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                let (nx, ny) = (x + dx, y + dy);
                let Some(tile) = self.get(nx, ny) else { continue };
                let ni = self.index(nx, ny);
                if came_from[ni] != UNSEEN || !tile.terrain.walkable() {
                    continue;
                }
                came_from[ni] = self.index(x, y) as u32;
                if is_goal(nx, ny, tile) {
                    let mut path = Vec::new();
                    let mut i = ni;
                    while i != start_i {
                        path.push(((i as u32 % self.width) as i32, (i as u32 / self.width) as i32));
                        i = came_from[i] as usize;
                    }
                    return Some(path);
                }
                queue.push_back((nx, ny));
            }
        }
        None
    }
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
    }

    #[test]
    fn path_reaches_goal_around_water() {
        let mut m = Map::generate(5, 16, 16);
        for t in &mut m.tiles {
            *t = Tile { terrain: Terrain::Grass, amount: 0 };
        }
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
