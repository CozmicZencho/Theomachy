//! Tribes: the peoples of the world.
//!
//! A tribe is a people of one species that follows one god (its patron),
//! keeps one shared stockpile, and owns regions. Every region it owns holds
//! one of its settlements, with a hearth where its people bring what they
//! gather. A villager belongs to one tribe and lives at one of its hearths.
//!
//! Tribes act on their own (the NPC-autonomy design pillar in
//! `docs/DESIGN.md`): no command tells a tribe what to do. A god's commands
//! change the world around it or send it signs, and the tribe decides.
//!
//! Ownership is per region: [`World::region_owner`](crate::World) holds at
//! most one tribe per region, and a tribe's settlements are exactly the
//! regions it owns.

use crate::map::Map;
use crate::region::RegionId;
use crate::{PlayerId, SpeciesId, Stockpile};
use serde::{Deserialize, Serialize};

/// Identifies a tribe: its index in `World::tribes`. Tribes are never
/// removed, so ids stay valid for the whole match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TribeId(pub u32);

impl TribeId {
    /// Written where there is no tribe (in the C ABI and in maps).
    pub const NONE: TribeId = TribeId(u32::MAX);
}

/// One settlement: the tribe's foothold in a region it owns.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settlement {
    pub region: RegionId,
    /// Where its people bring what they gather, and where children are born.
    pub hearth: (i32, i32),
    /// The tick it was founded (0 for a tribe's first settlement).
    pub founded: u64,
}

/// What a tribe is like. Rolled once when the tribe is founded, from the
/// world `Rng`, so two tribes of one species still behave differently.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Temperament {
    /// 0..=100. Bold tribes settle new land before they feel crowded.
    pub boldness: u8,
    /// 0..=100. The chance, in percent, that the tribe heeds its god's omen.
    pub devotion: u8,
}

/// A sign from a god pointing at a region, and what the tribe made of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Omen {
    pub region: RegionId,
    pub from: PlayerId,
    /// The tick after which the tribe forgets it.
    pub until: u64,
    /// Whether the tribe chose to follow it. Decided once, by its devotion.
    pub heeded: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tribe {
    pub id: TribeId,
    /// The god this tribe follows.
    pub patron: PlayerId,
    /// The species born into this tribe.
    pub species: SpeciesId,
    /// One per owned region, in founding order; the first is the capital.
    /// Empty once a tribe has died out and its land has gone wild.
    pub settlements: Vec<Settlement>,
    pub stockpile: Stockpile,
    /// How many people the tribe's houses hold. Births wait for room.
    pub housing: u32,
    pub temperament: Temperament,
    /// The latest omen from its god, if it still remembers it.
    pub omen: Option<Omen>,
}

impl Tribe {
    /// The first settlement still standing, if the tribe has any land.
    pub fn capital(&self) -> Option<&Settlement> {
        self.settlements.first()
    }

    pub fn settlement(&self, region: RegionId) -> Option<&Settlement> {
        self.settlements.iter().find(|s| s.region == region)
    }

    pub fn owns(&self, region: RegionId) -> bool {
        self.settlement(region).is_some()
    }
}

/// Starting regions for `count` tribes, spread as far apart as the map
/// allows: the first at the middle of the largest island, then each next one
/// in the region whose centre is farthest from every region already chosen
/// (ties to the lowest id). Small regions are used only when no full-sized
/// region is left. Returns fewer than `count` if the map runs out of regions.
pub(crate) fn start_regions(map: &Map, count: usize) -> Vec<RegionId> {
    let mut chosen: Vec<RegionId> = Vec::new();
    if count == 0 || map.regions.is_empty() {
        return chosen;
    }
    let first = map
        .largest_island()
        .and_then(|island| map.region_at(island.center.0, island.center.1))
        .unwrap_or(RegionId(0));
    chosen.push(first);
    let roomy = |id: RegionId| map.regions[id.0 as usize].land_tiles >= crate::region::MIN_REGION_TILES;
    while chosen.len() < count {
        let best = map
            .regions
            .iter()
            .filter(|r| !chosen.contains(&r.id))
            .map(|r| {
                let nearest = chosen
                    .iter()
                    .map(|c| {
                        let cc = map.regions[c.0 as usize].center;
                        let (dx, dy) = ((r.center.0 - cc.0) as i64, (r.center.1 - cc.1) as i64);
                        dx * dx + dy * dy
                    })
                    .min()
                    .unwrap_or(0);
                (roomy(r.id), nearest, std::cmp::Reverse(r.id))
            })
            .max();
        match best {
            Some((_, _, std::cmp::Reverse(id))) => chosen.push(id),
            None => break,
        }
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_regions_are_distinct_and_spread() {
        let map = Map::generate(11, 128, 128);
        let starts = start_regions(&map, 8);
        assert_eq!(starts.len(), 8);
        for (i, a) in starts.iter().enumerate() {
            assert!(!starts[i + 1..].contains(a), "region {a:?} chosen twice");
        }
        // The first two are not neighbours: the second is the farthest away.
        let first = &map.regions[starts[0].0 as usize];
        assert!(!first.neighbours.contains(&starts[1]));
        assert_eq!(start_regions(&map, 8), starts);
    }

    #[test]
    fn more_tribes_than_regions_stops_short() {
        let map = Map::generate(3, 16, 16);
        let starts = start_regions(&map, 100);
        assert_eq!(starts.len(), map.regions.len());
    }
}
