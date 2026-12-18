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

use crate::map::{Map, Resource};
use crate::personality::{Personality, Quirk, Trait};
use crate::region::RegionId;
use crate::species;
use crate::{
    house_cost, PlayerId, SpeciesId, Stockpile, World, EXPAND_AT_PERCENT, MIN_SETTLERS, SETTLE_FOOD_COST,
    SETTLE_WHIM, TRIBE_THINK_INTERVAL,
};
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
    /// How its people lean in each personality trait: rolled at founding,
    /// inherited (and drifted) by tribes that break away. Children are
    /// pulled toward it. Culture, not species, carries leanings.
    pub culture: crate::personality::Culture,
    /// The latest omen from its god, if it still remembers it.
    pub omen: Option<Omen>,
    /// Food per person the tribe wants banked (see `decisions`).
    pub stores: u32,
    /// When it last held a festival for its god.
    pub last_festival: Option<u64>,
    /// The latest raid it made.
    pub last_raid: Option<crate::decisions::Raid>,
    /// The latest dream one of its people believed, and how it turned out.
    pub dream: Option<crate::dreams::Dream>,
    /// How the tribe pictures its god: the symbol of the first of its god's
    /// dreams that came true for it (later true dreams replace it).
    pub image: Option<crate::dreams::Symbol>,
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

/// The tick (modulo [`TRIBE_THINK_INTERVAL`]) on which a tribe thinks:
/// spread by a stride coprime to 100, so neighbouring ids think far apart.
pub fn tribe_slot(id: TribeId) -> u64 {
    (id.0 as u64 * 37 + TRIBE_THINK_INTERVAL / 2) % TRIBE_THINK_INTERVAL
}

/// How keen a person is to leave home for new land.
pub fn wanderlust(p: &Personality) -> u32 {
    let mut w = p.get(Trait::Boldness) * 2 + p.get(Trait::Curiosity) + p.get(Trait::Ambition) / 2;
    if p.has(Quirk::PlagueSurvivor) {
        w += 50;
    }
    // Loyal homebodies hold on to their hearth.
    w.saturating_sub(p.get(Trait::Loyalty) / 2)
}

/// How crowded a region is for a species, in percent of what it tolerates:
/// 100 means exactly at the species' [`crowd_tolerance`] (people per 100
/// land tiles), 200 twice that.
///
/// [`crowd_tolerance`]: crate::SpeciesTraits::crowd_tolerance
pub fn crowding_percent(residents: u32, land_tiles: u32, species: SpeciesId) -> u32 {
    let tolerance = species.traits().body.crowd_tolerance.max(1) as u64;
    let percent = residents as u64 * 100 * 100 / (land_tiles.max(1) as u64 * tolerance);
    percent.min(u32::MAX as u64) as u32
}

impl World {
    /// Tribes take stock and decide what to do, on their own, each on its
    /// own slot of [`TRIBE_THINK_INTERVAL`] ticks (staggered by id), so 32
    /// tribes never all think on one tick.
    pub(crate) fn tribes_decide(&mut self) {
        let slot = self.tick % TRIBE_THINK_INTERVAL;
        let thinking: Vec<TribeId> =
            self.tribes.iter().map(|t| t.id).filter(|id| tribe_slot(*id) == slot).collect();
        if thinking.is_empty() {
            return;
        }
        // Tiles don't change while tribes think, so one count serves them all.
        let riches = self.region_riches();
        for id in thinking {
            self.tribe_decides(id, &riches);
        }
    }

    /// Resource tiles per region, by kind (indexed by `RegionId`, then by
    /// [`Resource`]).
    pub(crate) fn region_riches(&self) -> Vec<[u32; 3]> {
        let mut riches = vec![[0u32; 3]; self.map.regions.len()];
        for (tile, region) in self.map.tiles.iter().zip(&self.map.tile_region) {
            if let (true, Some(resource)) =
                (*region != RegionId::NONE && tile.amount > 0, tile.terrain.resource())
            {
                riches[region.0 as usize][resource as usize] += 1;
            }
        }
        riches
    }

    /// One tribe's turn: forget stale omens, let the land of a dead tribe go
    /// wild, and maybe settle a neighbouring free region.
    ///
    /// A tribe settles when its most crowded settlement reaches
    /// [`EXPAND_AT_PERCENT`] of what its species tolerates (less for a bold
    /// tribe), when it is out of room and lacks the wood or stone to build,
    /// or when it heeds an omen, and only if it can feed the journey. It picks the free neighbouring region richest in resources,
    /// with some chance in it; a heeding tribe picks the one nearest the
    /// omen. A third of the crowded settlement moves there.
    fn tribe_decides(&mut self, id: TribeId, riches: &[[u32; 3]]) {
        let ti = id.0 as usize;
        let tick = self.tick;
        let tribe = &mut self.tribes[ti];
        if let Some(omen) = tribe.omen {
            if tick > omen.until || tribe.owns(omen.region) {
                tribe.omen = None;
            }
        }

        if self.tribes[ti].settlements.is_empty() {
            return;
        }
        // Settlements that have turned to another god leave first.
        self.breakaways(id);
        let census = self.census();
        if census.tribe_people[ti] == 0 {
            // Nobody left: the tribe's land goes wild.
            for s in std::mem::take(&mut self.tribes[ti].settlements) {
                self.region_owner[s.region.0 as usize] = None;
            }
            return;
        }
        // Feast, raid or neither; then think about land.
        self.tribe_deeds(id, &census);
        let census = self.census();
        if census.tribe_people[ti] == 0 {
            return; // lost everyone in a raid; the land goes wild next round
        }

        let tribe = &self.tribes[ti];
        let land = |r: RegionId| self.map.regions[r.0 as usize].land_tiles;
        let Some((from, crowding)) = tribe
            .settlements
            .iter()
            .enumerate()
            .map(|(i, s)| {
                (
                    s.region,
                    crowding_percent(census.residents[s.region.0 as usize], land(s.region), tribe.species),
                    i,
                )
            })
            .max_by_key(|&(_, pct, i)| (pct, std::cmp::Reverse(i)))
            .map(|(r, pct, _)| (r, pct))
        else {
            return;
        };
        let omen = tribe.omen.filter(|o| o.heeded);
        let threshold = EXPAND_AT_PERCENT.saturating_sub(tribe.temperament.boldness as u32 / 2);
        let s = tribe.stockpile;
        // Out of room and unable to build: the tribe looks for land with
        // what it lacks.
        let people = census.tribe_people[ti];
        let stuck = people + 2 >= tribe.housing && house_cost(s).is_none();
        let movers = census.residents[from.0 as usize];
        let settlers = (movers / 3).max(MIN_SETTLERS).min(movers.saturating_sub(1));
        let wants_land = crowding >= threshold || stuck || omen.is_some();
        if !wants_land || settlers < MIN_SETTLERS || s.food < SETTLE_FOOD_COST {
            return;
        }

        // Free regions next to any of the tribe's own.
        let mut candidates: Vec<RegionId> = tribe
            .settlements
            .iter()
            .flat_map(|s| self.map.regions[s.region.0 as usize].neighbours.iter().copied())
            .filter(|r| self.region_owner[r.0 as usize].is_none())
            .collect();
        candidates.sort();
        candidates.dedup();
        if candidates.is_empty() {
            return;
        }
        // Only stuck, not crowded or called: go only where the missing
        // wood or stone is.
        let missing = if s.wood >= s.stone { Resource::Stone } else { Resource::Wood };
        let lacking = (stuck && crowding < threshold && omen.is_none()).then_some(missing);
        let omen_at = omen.map(|o| self.map.regions[o.region.0 as usize].center);
        let aff = self.tribes[id.0 as usize].species.traits().land.affinity;
        let mut best: Option<(i64, u32, std::cmp::Reverse<RegionId>)> = None;
        for r in candidates {
            let region = &self.map.regions[r.0 as usize];
            let rich = riches[r.0 as usize];
            if lacking.is_some_and(|need| rich[need as usize] == 0) {
                continue;
            }
            let nearness = omen_at.map_or(0, |(ox, oy)| {
                let (dx, dy) = ((region.center.0 - ox) as i64, (region.center.1 - oy) as i64);
                -(dx * dx + dy * dy)
            });
            // Each species weighs land by its own tastes (100 = 4 per
            // resource tile and 1 per land tile).
            let appeal = (rich[0] * aff[species::BERRIES]
                + rich[1] * aff[species::FOREST]
                + rich[2] * aff[species::HILLS])
                * 4
                / 100
                + region.land_tiles * aff[species::OPEN_LAND] / 100
                + self.rng.below(SETTLE_WHIM + 1);
            let key = (nearness, appeal, std::cmp::Reverse(r));
            if best.map_or(true, |k| key > k) {
                best = Some(key);
            }
        }
        let Some((_, _, std::cmp::Reverse(target))) = best else { return };
        self.settle(id, from, target, settlers);
    }

    /// Where a tribe's land borders another god's tribe, the believers meet,
    /// and each god learns of the other through them.
    pub(crate) fn note_contacts(&mut self, id: TribeId) {
        if !self.tribes[id.0 as usize].patron.is_god() {
            return; // a tribe with no god introduces no one
        }
        let tribe = &self.tribes[id.0 as usize];
        let mut met = 0u32;
        for s in &tribe.settlements {
            for n in &self.map.regions[s.region.0 as usize].neighbours {
                if let Some(other) = self.region_owner[n.0 as usize] {
                    let god = self.tribes[other.0 as usize].patron;
                    if god.is_god() {
                        met |= 1u32 << god.0 as u32;
                    }
                }
            }
        }
        let patron = tribe.patron;
        met &= !(1u32 << patron.0 as u32);
        if met == 0 {
            return;
        }
        self.players[patron.0 as usize].known_gods |= met;
        for (i, player) in self.players.iter_mut().enumerate() {
            if met & (1u32 << i as u32) != 0 {
                player.known_gods |= 1u32 << patron.0 as u32;
            }
        }
    }

    /// Founds a settlement in `target` and moves `settlers` people of the
    /// `from` settlement there (the youngest first: they have the most
    /// years ahead of them).
    fn settle(&mut self, id: TribeId, from: RegionId, target: RegionId, settlers: u32) {
        let hearth = self.map.regions[target.0 as usize].center;
        let tick = self.tick;
        let tribe = &mut self.tribes[id.0 as usize];
        tribe.stockpile.food -= SETTLE_FOOD_COST;
        tribe.housing += tribe.species.traits().body.per_house; // the settlers' first hut
        tribe.settlements.push(Settlement { region: target, hearth, founded: tick });
        self.region_owner[target.0 as usize] = Some(id);
        self.note_contacts(id);
        // The restless go first: the bold, the curious, the ambitious, and
        // those who want room after sickness. Ties go to the youngest.
        let mut movers: Vec<(u32, u32, usize)> = self
            .villagers
            .iter()
            .enumerate()
            .filter(|(_, v)| v.tribe == id && v.home == from)
            .map(|(i, v)| (wanderlust(&v.personality), v.id, i))
            .collect();
        movers.sort_unstable_by_key(|&(w, id, _)| std::cmp::Reverse((w, id)));
        for &(_, _, i) in movers.iter().take(settlers as usize) {
            let v = &mut self.villagers[i];
            v.home = target;
            v.personality.learn(Quirk::Wanderer);
        }
    }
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
