//! Regions (provinces): the map's land split into named-by-number areas.
//!
//! Every land tile belongs to exactly one region, and a region never spans
//! two islands. Regions are the unit later rules work in: tribes own them
//! (0.4), and crowding is measured per region for the planned
//! "overpopulated" modifier (people per land tile; see
//! [`World::region_populations`](crate::World::region_populations)).
//!
//! The map is built once, at generation, from the seed alone:
//! 1. One candidate seed point per [`REGION_CELL`] grid cell, jittered by a
//!    coordinate hash; candidates on water are dropped. An island with no
//!    seed gets one at its centre, so every island has a region.
//! 2. The seeds grow outward together over land, one ring at a time, in a
//!    fixed order (breadth-first, edge neighbours only), so ties always
//!    resolve the same way.
//! 3. Regions smaller than [`MIN_REGION_TILES`] join the neighbour they
//!    share the longest border with, unless they are a whole island.
//! 4. Ids are renumbered in row-scan order of each region's first tile.

use crate::map::{IslandId, Map};
use crate::rng::hash2;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Tiles between candidate region seeds, so a region holds about this
/// squared land tiles (around 100) when the land is open.
pub const REGION_CELL: i32 = 10;
/// Regions with fewer land tiles than this merge into a neighbour.
pub const MIN_REGION_TILES: u32 = 30;

/// Identifies a region. Ids count from 0 in row-scan order of each region's
/// first tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RegionId(pub u32);

impl RegionId {
    /// Stored for water tiles, which belong to no region.
    pub const NONE: RegionId = RegionId(u32::MAX);
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Region {
    pub id: RegionId,
    pub island: IslandId,
    pub land_tiles: u32,
    /// The region's tile closest to its centre of mass. Where a label or a
    /// future capital goes.
    pub center: (i32, i32),
    /// Regions sharing a land border with this one, in id order. Regions
    /// across the sea are not neighbours (yet).
    pub neighbours: Vec<RegionId>,
}

impl Map {
    /// Splits the land into regions. Called once by [`Map::generate`].
    pub(crate) fn build_regions(&mut self, seed: u64) {
        let n = self.tiles.len();
        let mut owner = vec![u32::MAX; n];
        let mut seeds: Vec<usize> = Vec::new();

        // 1. Seed points.
        let cells_x = (self.width as i32 + REGION_CELL - 1) / REGION_CELL;
        let cells_y = (self.height as i32 + REGION_CELL - 1) / REGION_CELL;
        for cy in 0..cells_y {
            for cx in 0..cells_x {
                let h = hash2(seed ^ 0x5245_4749_4F4E, cx, cy); // "REGION"
                let x = cx * REGION_CELL + (h % REGION_CELL as u64) as i32;
                let y = cy * REGION_CELL + ((h >> 16) % REGION_CELL as u64) as i32;
                if self.island_at(x, y).is_some() {
                    seeds.push(self.index(x, y));
                }
            }
        }
        for island in &self.islands {
            if !seeds.iter().any(|&i| self.tile_island[i] == island.id) {
                seeds.push(self.index(island.center.0, island.center.1));
            }
        }

        // 2. Grow every seed at once, breadth-first.
        let mut queue = VecDeque::with_capacity(n);
        for (r, &i) in seeds.iter().enumerate() {
            owner[i] = r as u32;
            queue.push_back(i);
        }
        while let Some(i) = queue.pop_front() {
            for ni in self.land_neighbours(i) {
                if owner[ni] == u32::MAX {
                    owner[ni] = owner[i];
                    queue.push_back(ni);
                }
            }
        }

        // 3. Fold small regions into their longest-bordering neighbour, in
        // seed order. Tile lists make each merge cost the region's size.
        let mut members: Vec<Vec<usize>> = vec![Vec::new(); seeds.len()];
        for (i, &r) in owner.iter().enumerate() {
            if r != u32::MAX {
                members[r as usize].push(i);
            }
        }
        for r in 0..members.len() {
            let size = members[r].len() as u32;
            if size == 0 || size >= MIN_REGION_TILES {
                continue;
            }
            // Border lengths with each neighbour, as a short sorted list.
            let mut borders: Vec<(u32, u32)> = Vec::new();
            for &i in &members[r] {
                for ni in self.land_neighbours(i) {
                    let other = owner[ni];
                    if other as usize != r {
                        match borders.binary_search_by_key(&other, |&(id, _)| id) {
                            Ok(at) => borders[at].1 += 1,
                            Err(at) => borders.insert(at, (other, 1)),
                        }
                    }
                }
            }
            // Longest border wins; the lowest id breaks a tie.
            let Some(&(into, _)) = borders.iter().max_by_key(|&&(id, len)| (len, std::cmp::Reverse(id)))
            else {
                continue; // a whole island on its own: keep it
            };
            let moved = std::mem::take(&mut members[r]);
            for &i in &moved {
                owner[i] = into;
            }
            members[into as usize].extend(moved);
        }

        // 4. Renumber in row-scan order of first tile.
        let mut renumber = vec![RegionId::NONE; seeds.len()];
        let mut next = 0u32;
        self.tile_region = owner
            .iter()
            .map(|&r| {
                if r == u32::MAX {
                    return RegionId::NONE;
                }
                let id = &mut renumber[r as usize];
                if *id == RegionId::NONE {
                    *id = RegionId(next);
                    next += 1;
                }
                *id
            })
            .collect();

        // Region table: size, centre and neighbours.
        let count = next as usize;
        let mut land = vec![0u32; count];
        let mut sum = vec![(0u64, 0u64); count];
        let mut island = vec![IslandId::NONE; count];
        let mut neighbours: Vec<Vec<RegionId>> = vec![Vec::new(); count];
        for i in 0..n {
            let r = self.tile_region[i];
            if r == RegionId::NONE {
                continue;
            }
            let ri = r.0 as usize;
            let (x, y) = self.coords(i);
            land[ri] += 1;
            sum[ri].0 += x as u64;
            sum[ri].1 += y as u64;
            island[ri] = self.tile_island[i];
            for ni in self.land_neighbours(i) {
                let other = self.tile_region[ni];
                if other != r {
                    if let Err(at) = neighbours[ri].binary_search(&other) {
                        neighbours[ri].insert(at, other);
                    }
                }
            }
        }
        let mut best: Vec<(i64, usize)> = vec![(i64::MAX, 0); count];
        for i in 0..n {
            let r = self.tile_region[i];
            if r == RegionId::NONE {
                continue;
            }
            let ri = r.0 as usize;
            let (x, y) = self.coords(i);
            let (cx, cy) = ((sum[ri].0 / land[ri] as u64) as i64, (sum[ri].1 / land[ri] as u64) as i64);
            let d = (x as i64 - cx).pow(2) + (y as i64 - cy).pow(2);
            if d < best[ri].0 {
                best[ri] = (d, i);
            }
        }
        self.regions = (0..count)
            .map(|ri| Region {
                id: RegionId(ri as u32),
                island: island[ri],
                land_tiles: land[ri],
                center: self.coords(best[ri].1),
                neighbours: std::mem::take(&mut neighbours[ri]),
            })
            .collect();
    }

    /// Land tiles sharing an edge with tile `i`, in a fixed order.
    fn land_neighbours(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = self.coords(i);
        [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().filter_map(move |(dx, dy)| {
            let (nx, ny) = (x + dx, y + dy);
            self.island_at(nx, ny).map(|_| self.index(nx, ny))
        })
    }

    /// The region a tile belongs to, or `None` for water and off-map tiles.
    pub fn region_at(&self, x: i32, y: i32) -> Option<RegionId> {
        self.in_bounds(x, y).then(|| self.tile_region[self.index(x, y)]).filter(|&id| id != RegionId::NONE)
    }

    pub fn region(&self, id: RegionId) -> Option<&Region> {
        self.regions.get(id.0 as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_land_tile_has_one_region_on_one_island() {
        for seed in [1, 7, 12345] {
            let m = Map::generate(seed, 128, 128);
            assert!(m.regions.len() >= m.islands.len());
            let mut counts = vec![0u32; m.regions.len()];
            for i in 0..m.tiles.len() {
                let r = m.tile_region[i];
                assert_eq!(r == RegionId::NONE, m.tile_island[i] == IslandId::NONE);
                if r != RegionId::NONE {
                    counts[r.0 as usize] += 1;
                    assert_eq!(m.regions[r.0 as usize].island, m.tile_island[i], "region spans islands");
                }
            }
            for region in &m.regions {
                assert_eq!(counts[region.id.0 as usize], region.land_tiles);
                assert_eq!(m.region_at(region.center.0, region.center.1), Some(region.id));
                let island = &m.islands[region.island.0 as usize];
                // Small only when it is all (or most) of a small island.
                assert!(region.land_tiles >= MIN_REGION_TILES || island.land_tiles < MIN_REGION_TILES * 2);
                for &other in &region.neighbours {
                    assert!(m.regions[other.0 as usize].neighbours.contains(&region.id));
                }
            }
        }
    }

    #[test]
    fn regions_are_connected() {
        let m = Map::generate(42, 128, 128);
        for region in &m.regions {
            // Flood from the centre without leaving the region.
            let start = m.index(region.center.0, region.center.1);
            let mut seen = vec![false; m.tiles.len()];
            let mut queue = VecDeque::from([start]);
            seen[start] = true;
            let mut reached = 0;
            while let Some(i) = queue.pop_front() {
                reached += 1;
                for ni in m.land_neighbours(i) {
                    if !seen[ni] && m.tile_region[ni] == region.id {
                        seen[ni] = true;
                        queue.push_back(ni);
                    }
                }
            }
            assert_eq!(reached, region.land_tiles, "region {:?} is in pieces", region.id);
        }
    }

    #[test]
    fn same_seed_same_regions() {
        let a = Map::generate(5, 96, 96);
        let b = Map::generate(5, 96, 96);
        assert_eq!(a.tile_region, b.tile_region);
        assert_eq!(a.regions, b.regions);
        assert_ne!(a.tile_region, Map::generate(6, 96, 96).tile_region);
    }
}
