//! What a tribe decides as a whole: its mood, festivals and raids.
//!
//! A tribe has no mind of its own; its temperament is read from its people
//! every time it thinks (on its own slot of the 100-tick round): boldness
//! from their boldness, devotion from their faith in the patron. Then it
//! scores what it could do with integer utilities, like a person does:
//!
//! - **Festival** (worship): the tribe spends food on a feast for its god.
//!   Believers' faith rises and the god gains faith. Devout, well-fed tribes
//!   hold them; hungry or doubting ones don't.
//! - **Raid**: the bold, angry and ambitious among them strike a bordering
//!   tribe of another god for its food. Hunger, a weak or rich neighbour and
//!   an aggressive people make it likelier. Fights are resolved in one step
//!   from the fighters' traits and numbers plus luck from the world `Rng`;
//!   people on both sides can die, and the winners carry off food. Real war
//!   (armies, battles, conquest) comes in 0.11.
//! - **Stores**: how much food per person the tribe wants banked. A tribe
//!   that has known famine, or was raided, keeps more, and its people's
//!   utility AI gathers food longer.
//!
//! Gods can't order any of this; they shift it through their people.

use crate::personality::{Quirk, Trait};
use crate::tribe::TribeId;
use crate::{Census, PlayerId, World};
use serde::{Deserialize, Serialize};

/// Ticks a tribe waits between festivals, and between raids.
pub const FESTIVAL_COOLDOWN: u64 = 1_500;
pub const RAID_COOLDOWN: u64 = 1_200;
/// Food a festival costs per person.
pub const FESTIVAL_FOOD_PER_PERSON: u32 = 2;
/// Faith a festival gives each believer of the patron, and the god.
pub const FESTIVAL_LIFT: u32 = 8;
pub const FESTIVAL_GOD_FAITH: u32 = 10;
/// A choice must score at least this to be taken.
pub const DEED_THRESHOLD: u32 = 60;
/// Largest random whim added to a tribe's scores.
pub const TRIBE_WHIM: u32 = 30;
/// Food each victorious raider carries home.
pub const LOOT_PER_RAIDER: u32 = 20;
/// Food per person a tribe banks by default, and at most.
pub const BASE_STORES: u32 = 8;
pub const MAX_STORES: u32 = 20;

/// The latest raid a tribe made, for the UI and the history of the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raid {
    pub target: TribeId,
    pub region: crate::RegionId,
    pub tick: u64,
    pub raiders: u32,
    pub defenders: u32,
    pub won: bool,
    pub loot: u32,
    pub raiders_lost: u32,
    pub defenders_lost: u32,
}

/// A tribe's people, summed up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mood {
    pub people: u32,
    /// Mean traits, 0..=100.
    pub boldness: u32,
    pub aggression: u32,
    pub piety: u32,
    /// Mean faith in the patron (others count 0).
    pub belief: u32,
    /// Percent of people scarred by famine or raids.
    pub scarred: u32,
}

impl World {
    pub(crate) fn mood(&self, id: TribeId) -> Mood {
        let patron = self.tribes[id.0 as usize].patron;
        let mut m = Mood::default();
        let (mut bold, mut aggr, mut piety, mut belief, mut scarred) = (0, 0, 0, 0, 0);
        for v in self.villagers.iter().filter(|v| v.tribe == id) {
            let p = &v.personality;
            m.people += 1;
            bold += p.get(Trait::Boldness);
            aggr += (p.get(Trait::Ambition) + p.get(Trait::Temper) + p.get(Trait::Boldness)) / 3;
            piety += p.get(Trait::Piety);
            if v.god == patron {
                belief += v.faith as u32;
            }
            scarred += (p.has(Quirk::FamineScarred) || p.has(Quirk::Raided)) as u32;
        }
        let n = m.people.max(1);
        m.boldness = bold / n;
        m.aggression = aggr / n;
        m.piety = piety / n;
        m.belief = belief / n;
        m.scarred = scarred * 100 / n;
        m
    }

    /// The tribe reads its mood from its people and maybe holds a festival
    /// or raids a neighbour.
    pub(crate) fn tribe_deeds(&mut self, id: TribeId, census: &Census) {
        let mood = self.mood(id);
        if mood.people == 0 {
            return;
        }
        let tick = self.tick;
        let tribe = &mut self.tribes[id.0 as usize];
        // Temperament is its people's, on the scale tribes have always used:
        // boldness 0..=40, devotion 0..=100.
        tribe.temperament.boldness = (mood.boldness * 40 / 100) as u8;
        tribe.temperament.devotion = mood.belief.min(100) as u8;
        tribe.stores = (BASE_STORES + mood.scarred / 8).min(MAX_STORES);
        let food = tribe.stockpile.food;
        let people = census.tribe_people[id.0 as usize].max(1);
        let ready = |last: Option<u64>, cooldown: u64| last.map_or(true, |t| tick >= t + cooldown);

        // A feast for the god.
        let feast_cost = people * FESTIVAL_FOOD_PER_PERSON;
        let festival = if ready(tribe.last_festival, FESTIVAL_COOLDOWN) && food >= feast_cost * 3 {
            let plenty = (food / people).min(30);
            (mood.piety / 2 + mood.belief / 2 + plenty).saturating_sub(40)
        } else {
            0
        };

        // A raid on the weakest-guarded rich neighbour of another god.
        let raid = if ready(tribe.last_raid.map(|r| r.tick), RAID_COOLDOWN) && people >= 4 {
            self.raid_target(id, census).map(|(target, region, appeal)| {
                let hungry = crate::ai::resource_need(
                    &crate::ai::Outlook { food, people, ..Default::default() },
                    crate::Resource::Food,
                ) / 10;
                let s = (mood.aggression + hungry / 2 + appeal).saturating_sub(80);
                (s, target, region)
            })
        } else {
            None
        };

        let festival_score = festival + self.rng.below(TRIBE_WHIM + 1);
        let raid_score = raid.map_or(0, |(s, _, _)| s + self.rng.below(TRIBE_WHIM + 1));
        match raid {
            Some((_, target, region)) if raid_score >= DEED_THRESHOLD && raid_score > festival_score => {
                self.raid(id, target, region);
            }
            _ if festival_score >= DEED_THRESHOLD => self.festival(id, feast_cost),
            _ => {}
        }
    }

    /// The bordering settlement of another god's tribe most worth raiding:
    /// rich in food, few defenders. Returns the tribe, region and appeal.
    fn raid_target(&self, id: TribeId, census: &Census) -> Option<(TribeId, crate::RegionId, u32)> {
        let tribe = &self.tribes[id.0 as usize];
        let mut best: Option<(u32, std::cmp::Reverse<crate::RegionId>, TribeId)> = None;
        for s in &tribe.settlements {
            for &n in &self.map.regions[s.region.0 as usize].neighbours {
                let Some(owner) = self.region_owner[n.0 as usize] else { continue };
                let other = &self.tribes[owner.0 as usize];
                if owner == id || other.patron == tribe.patron {
                    continue;
                }
                let defenders = census.residents[n.0 as usize];
                let their_people = census.tribe_people[owner.0 as usize].max(1);
                let riches = (other.stockpile.food / their_people).min(30);
                let ours = census.tribe_people[id.0 as usize];
                let odds = (ours * 20 / (defenders + 1)).min(60);
                let appeal = riches + odds;
                let key = (appeal, std::cmp::Reverse(n), owner);
                if best.map_or(true, |b| key > b) {
                    best = Some(key);
                }
            }
        }
        best.map(|(appeal, std::cmp::Reverse(region), owner)| (owner, region, appeal))
    }

    fn festival(&mut self, id: TribeId, cost: u32) {
        let tick = self.tick;
        let tribe = &mut self.tribes[id.0 as usize];
        tribe.stockpile.food -= cost;
        tribe.last_festival = Some(tick);
        let patron = tribe.patron;
        for v in self.villagers.iter_mut().filter(|v| v.tribe == id) {
            v.loneliness = v.loneliness.saturating_sub(crate::ai::TALK_RELIEF);
            if v.god == patron {
                v.faith = (v.faith as u32 + FESTIVAL_LIFT).min(crate::faith::FAITH_MAX as u32) as u8;
            }
        }
        if let Some(god) = self.players.get_mut(patron.0 as usize) {
            god.faith = (god.faith + FESTIVAL_GOD_FAITH).min(crate::MAX_FAITH);
        }
        self.stats.festivals += 1;
    }

    /// One raid, resolved at once. The fiercest fifth of the tribe (at
    /// least two, never the timid) strikes the defenders of one settlement.
    fn raid(&mut self, id: TribeId, target: TribeId, region: crate::RegionId) {
        let fierce = |p: &crate::Personality| {
            p.get(Trait::Boldness) * 2 + p.get(Trait::Temper) + p.get(Trait::Ambition)
        };
        let mut band: Vec<(u32, u32, usize)> = self
            .villagers
            .iter()
            .enumerate()
            .filter(|(_, v)| v.tribe == id && v.personality.get(Trait::Boldness) >= 25)
            .map(|(i, v)| (fierce(&v.personality), v.id, i))
            .collect();
        let people = self.villagers.iter().filter(|v| v.tribe == id).count() as u32;
        let size = (people / 5).max(2) as usize;
        if band.len() < 2 {
            return; // nobody brave enough
        }
        band.sort_unstable_by_key(|&(f, vid, _)| std::cmp::Reverse((f, vid)));
        band.truncate(size);
        let guard: Vec<usize> = (0..self.villagers.len())
            .filter(|&i| self.villagers[i].tribe == target && self.villagers[i].home == region)
            .collect();
        let attack: u32 = band.iter().map(|&(f, _, _)| 40 + f / 4).sum();
        // Defenders fight for their own hearth: the loyal and bold hardest.
        let defence: u32 = guard
            .iter()
            .map(|&i| {
                let p = &self.villagers[i].personality;
                40 + (p.get(Trait::Boldness) + p.get(Trait::Loyalty)) / 4
            })
            .sum();
        let won = attack + self.rng.below(attack + 1) > defence + self.rng.below(defence + 1);

        // Losses: the losing side bleeds more.
        let (raider_odds, defender_odds) = if won { (8, 15) } else { (25, 5) };
        let mut dead = Vec::new();
        let mut raiders_lost = 0;
        for &(_, vid, _) in &band {
            if self.rng.chance(raider_odds, 100) {
                dead.push(vid);
                raiders_lost += 1;
            }
        }
        let mut defenders_lost = 0;
        for &i in &guard {
            if self.rng.chance(defender_odds, 100) {
                dead.push(self.villagers[i].id);
                defenders_lost += 1;
            }
        }
        let loot = if won {
            let theirs = &mut self.tribes[target.0 as usize].stockpile;
            let take = theirs.food.min(band.len() as u32 * LOOT_PER_RAIDER);
            theirs.food -= take;
            take
        } else {
            0
        };
        self.tribes[id.0 as usize].stockpile.food += loot;

        // What it does to the people who were there.
        let raider_god = self.tribes[id.0 as usize].patron;
        let target_god = self.tribes[target.0 as usize].patron;
        for &(_, _, i) in &band {
            let v = &mut self.villagers[i];
            v.personality.learn(Quirk::Veteran);
            if won && v.god == raider_god {
                v.faith = (v.faith as u32 + 3).min(100) as u8;
            }
        }
        for &i in &guard {
            let v = &mut self.villagers[i];
            v.personality.learn(Quirk::Raided);
            if won && v.god == target_god {
                // Their god let it happen.
                v.faith = v.faith.saturating_sub(5);
            }
        }
        let n = dead.len() as u32;
        if n > 0 {
            dead.sort_unstable();
            self.villagers.retain(|v| dead.binary_search(&v.id).is_err());
            self.stats.deaths += n;
            self.stats.raid_deaths += n;
            self.mourn(&mut dead);
        }
        self.meet(raider_god, target_god);
        self.stats.raids += 1;
        self.tribes[id.0 as usize].last_raid = Some(Raid {
            target,
            region,
            tick: self.tick,
            raiders: band.len() as u32,
            defenders: guard.len() as u32,
            won,
            loot,
            raiders_lost,
            defenders_lost,
        });
    }

    /// Two gods learn of each other.
    pub(crate) fn meet(&mut self, a: PlayerId, b: PlayerId) {
        if a != b && a.is_god() && b.is_god() {
            self.players[a.0 as usize].known_gods |= 1u32 << b.0 as u32;
            self.players[b.0 as usize].known_gods |= 1u32 << a.0 as u32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GameSetup, Settlement, TRIBE_THINK_INTERVAL};

    /// Two tribes of different gods, made neighbours: tribe 1 gets a
    /// settlement bordering tribe 0's capital.
    fn neighbours(seed: u64) -> World {
        let mut w = World::from_setup(&GameSetup::with_ai_gods(seed, 96, 96, 1));
        let capital = w.tribes[0].capital().unwrap().region;
        let next = *w.map.regions[capital.0 as usize]
            .neighbours
            .iter()
            .find(|r| w.region_owner[r.0 as usize].is_none())
            .unwrap();
        let hearth = w.map.regions[next.0 as usize].center;
        w.tribes[1].settlements.push(Settlement { region: next, hearth, founded: 0 });
        w.region_owner[next.0 as usize] = Some(TribeId(1));
        for _ in 0..4 {
            w.spawn_villager(TribeId(1), next, hearth, crate::Origin::Founder);
        }
        w
    }

    fn run(w: &mut World, ticks: u64) {
        for _ in 0..ticks {
            w.step(&[]);
        }
    }

    #[test]
    fn fierce_hungry_tribes_raid_and_meek_fed_ones_dont() {
        let base = neighbours(4);
        let mut fierce = base.clone();
        let mut meek = base;
        for (w, trait_value) in [(&mut fierce, 100), (&mut meek, 0)] {
            for v in w.villagers.iter_mut().filter(|v| v.tribe == TribeId(0)) {
                for t in [Trait::Boldness, Trait::Temper, Trait::Ambition] {
                    v.personality.traits[t as usize] = trait_value;
                }
            }
            w.tribes[0].stockpile.food = if trait_value == 100 { 0 } else { 2_000 };
            w.tribes[1].stockpile.food = 500;
            run(w, TRIBE_THINK_INTERVAL);
        }
        let raid = fierce.tribes[0].last_raid.expect("the fierce tribe raided");
        assert_eq!(raid.target, TribeId(1));
        assert!(raid.raiders >= 2);
        assert!(fierce.stats.raids == 1);
        assert!(fierce.players[0].knows(PlayerId(1)), "the gods met through the raid");
        assert!(fierce.villagers.iter().any(|v| v.personality.has(Quirk::Veteran)));
        assert!(fierce.villagers.iter().any(|v| v.personality.has(Quirk::Raided)));
        assert!(meek.tribes[0].last_raid.is_none(), "the meek tribe raided");
    }

    /// The 0.5 "done when", in small: with no player input at all, tribes
    /// grow, and tribes of different gods clash.
    #[test]
    fn left_alone_tribes_grow_and_clash() {
        let mut clashed = 0;
        for seed in [1, 3, 5] {
            let mut w = World::from_setup(&GameSetup::with_ai_gods(seed, 96, 96, 3));
            let start = w.population();
            run(&mut w, 12_000);
            assert!(w.population() > start * 4, "seed {seed}: only {} people", w.population());
            clashed += (w.stats.raids > 0) as u32;
        }
        assert!(clashed >= 2, "only {clashed} of 3 seeds saw a raid");
    }

    #[test]
    fn devout_tribes_hold_festivals() {
        let mut w = World::new(3, 64, 64);
        for v in &mut w.villagers {
            v.personality.traits[Trait::Piety as usize] = 100;
            v.faith = 90;
        }
        w.tribes[0].stockpile.food = 1_000;
        run(&mut w, TRIBE_THINK_INTERVAL);
        assert_eq!(w.stats.festivals, 1);
        assert!(w.tribes[0].stockpile.food < 1_000);
        // The founders' faith rose (children born since start lower).
        assert!(w.villagers.iter().filter(|v| v.id <= crate::STARTING_VILLAGERS).all(|v| v.faith >= 95));
        // Not again until the cooldown has passed.
        run(&mut w, TRIBE_THINK_INTERVAL * 3);
        assert_eq!(w.stats.festivals, 1);
    }

    #[test]
    fn temperament_comes_from_the_people() {
        let mut w = World::new(3, 64, 64);
        for v in &mut w.villagers {
            v.personality.traits[Trait::Boldness as usize] = 100;
        }
        run(&mut w, TRIBE_THINK_INTERVAL);
        // Mostly the founders; any child born since is bolder than average too.
        assert!(w.tribes[0].temperament.boldness >= 30, "{}", w.tribes[0].temperament.boldness);
    }
}
