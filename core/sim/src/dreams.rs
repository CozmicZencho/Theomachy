//! Dream omens: a god sends one person a dream.
//!
//! A dream is three choices, picked by the god (the UI is a simple
//! picker): a **symbol** (a creature, the shape the god takes in the
//! dream), a **place** on the map, and a **meaning** (food is there, settle
//! there, danger is there). It arrives as a structured
//! [`Command::Dream`](crate::Command), so replays and multiplayer stay exact.
//! The sim never reads free text.
//!
//! What happens next is up to the people. The dreamer takes it to heart or
//! shrugs it off (by their faith in that god, piety, curiosity, and the
//! visionary quirk). A dreamer who believes it tells the others, and the
//! dreamer and the boldest, most curious of their neighbours walk out to
//! the place to see. The first to arrive finds out:
//!
//! - **true**: the god gains faith, everyone who went believes more, and if
//!   the dream came from the tribe's own god, its symbol becomes how that
//!   tribe pictures its god (each tribe grows its own image: one a wolf,
//!   another a heron). A true settle-dream also draws the tribe to settle
//!   there; a true danger-dream makes it bank more food. A true dream from
//!   another god can win converts.
//! - **false** (nothing there): those who went trust the god less.
//! - **unchecked** (nobody could reach it in time): the dreamer's faith in
//!   it fades a little.
//!
//! Sending a dream costs [`DREAM_FAITH_COST`]. A god with a creature domain
//! (0.6.3) appears only as that domain's creatures; a god without one may
//! use any symbol.

use crate::ai::Task;
use crate::personality::{Quirk, Trait};
use crate::tribe::{Omen, TribeId};
use crate::{Activity, PlayerId, RegionId, Terrain, World};
use serde::{Deserialize, Serialize};

pub const DREAM_FAITH_COST: u32 = 20;
/// Faith a god gains when its dream proves true.
pub const DREAM_TRUE_FAITH: u32 = 40;
/// How long a tribe waits for a dream to be checked before giving up.
pub const DREAM_TICKS: u64 = 2_000;
/// Most people (the dreamer included) who go to see.
pub const DREAM_CHECKERS: usize = 3;
/// Tiles around the place that count as "there".
pub const DREAM_RADIUS: i32 = 3;
/// Faith gained by those who saw a dream come true, and lost if it didn't.
pub const DREAM_TRUE_LIFT: u32 = 15;
pub const DREAM_FALSE_DOUBT: u32 = 10;

/// The creature a god appears as in a dream. Values are part of the C ABI,
/// saves and replays: never renumber; add at the end.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Symbol {
    Wolf = 0,
    Heron = 1,
    Serpent = 2,
    Stag = 3,
    Owl = 4,
    Bear = 5,
    Salmon = 6,
    Beetle = 7,
}

impl Symbol {
    pub const ALL: [Symbol; 8] = [
        Symbol::Wolf,
        Symbol::Heron,
        Symbol::Serpent,
        Symbol::Stag,
        Symbol::Owl,
        Symbol::Bear,
        Symbol::Salmon,
        Symbol::Beetle,
    ];

    pub fn from_u8(v: u8) -> Option<Symbol> {
        Symbol::ALL.get(v as usize).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            Symbol::Wolf => "Wolf",
            Symbol::Heron => "Heron",
            Symbol::Serpent => "Serpent",
            Symbol::Stag => "Stag",
            Symbol::Owl => "Owl",
            Symbol::Bear => "Bear",
            Symbol::Salmon => "Salmon",
            Symbol::Beetle => "Beetle",
        }
    }
}

/// What the dream says about the place. Values are part of the C ABI,
/// saves and replays.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Meaning {
    /// Food is there for the taking.
    Food = 0,
    /// Make a home there.
    Settle = 1,
    /// Danger lies there.
    Danger = 2,
}

impl Meaning {
    pub fn from_u8(v: u8) -> Option<Meaning> {
        match v {
            0 => Some(Meaning::Food),
            1 => Some(Meaning::Settle),
            2 => Some(Meaning::Danger),
            _ => None,
        }
    }
}

/// How a dream turned out.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Pending = 0,
    True = 1,
    False = 2,
    Unchecked = 3,
}

/// A dream a tribe is talking about: the latest one one of its people
/// believed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dream {
    pub from: PlayerId,
    pub dreamer: u32,
    pub symbol: Symbol,
    pub place: (i32, i32),
    pub meaning: Meaning,
    pub tick: u64,
    pub outcome: Outcome,
}

impl World {
    /// A god sends `dreamer` a dream. Validated by the caller (see
    /// `World::apply`); this only decides what the dreamer makes of it.
    pub(crate) fn send_dream(&mut self, god: PlayerId, dreamer: usize, dream: Dream) {
        let v = &self.villagers[dreamer];
        let p = &v.personality;
        // Their own god's voice is easy to hear; a stranger's needs an open
        // mind or a shaken faith.
        let mut odds = if v.god == god {
            v.faith as u32 / 2 + p.get(Trait::Piety) / 2
        } else {
            (p.get(Trait::Curiosity) + 100 - v.faith as u32) / 3
        };
        if p.has(Quirk::Visionary) {
            odds += 40;
        }
        if !self.rng.chance(odds.min(100), 100) {
            return; // just a dream
        }
        let tribe = v.tribe;
        let home = v.home;
        self.tribes[tribe.0 as usize].dream = Some(dream);
        // The dreamer and the boldest, most curious neighbours who are free
        // go to see.
        let mut keen: Vec<(u32, u32, usize)> = self
            .villagers
            .iter()
            .enumerate()
            .filter(|&(i, w)| {
                i != dreamer
                    && w.tribe == tribe
                    && w.home == home
                    && w.carrying.is_none()
                    && w.activity != Activity::Returning
            })
            .map(|(i, w)| {
                let p = &w.personality;
                (p.get(Trait::Boldness) + p.get(Trait::Curiosity), w.id, i)
            })
            .collect();
        keen.sort_unstable_by_key(|&(k, id, _)| std::cmp::Reverse((k, id)));
        let mut checkers = vec![dreamer];
        checkers.extend(keen.iter().take(DREAM_CHECKERS - 1).map(|&(_, _, i)| i));
        for i in checkers {
            let v = &self.villagers[i];
            if v.carrying.is_some() {
                continue; // the dreamer finishes their trip first; others go
            }
            let goal = dream.place;
            let Some(path) = self.map.find_path((v.x, v.y), |x, y, _| {
                (x - goal.0).abs() <= DREAM_RADIUS && (y - goal.1).abs() <= DREAM_RADIUS
            }) else {
                continue; // can't get there (another island)
            };
            let v = &mut self.villagers[i];
            v.task = Task::CheckDream;
            v.path = path;
            v.activity = Activity::Walking;
            v.move_progress = 0;
            if v.path.is_empty() {
                // Already there.
                let mut v = std::mem::replace(&mut self.villagers[i], placeholder());
                self.check_dream(&mut v);
                self.villagers[i] = v;
            }
        }
    }

    /// Someone who went to see reached the place.
    pub(crate) fn check_dream(&mut self, v: &mut crate::Villager) {
        v.activity = Activity::Idle;
        v.work_left = 0;
        let tribe = v.tribe;
        let Some(mut dream) = self.tribes[tribe.0 as usize].dream else { return };
        if dream.outcome == Outcome::Pending {
            dream.outcome = if self.dream_holds(tribe, &dream) { Outcome::True } else { Outcome::False };
            self.tribes[tribe.0 as usize].dream = Some(dream);
            self.dream_resolved(tribe, &dream);
        }
        // What this person saw with their own eyes.
        match dream.outcome {
            Outcome::True => {
                v.personality.learn(Quirk::DreamWitness);
                if v.god == dream.from {
                    v.faith = (v.faith as u32 + DREAM_TRUE_LIFT).min(100) as u8;
                } else {
                    // Another god's dream came true in front of them.
                    v.faith = v.faith.saturating_sub(20);
                    let open = v.personality.get(Trait::Curiosity) + 100 - v.personality.get(Trait::Loyalty);
                    if v.faith < crate::faith::CONVERT_BELOW && self.rng.chance(open, 200) {
                        v.god = dream.from;
                        v.faith = crate::faith::CONVERT_FAITH;
                        v.personality.learn(Quirk::Convert);
                        self.stats.conversions += 1;
                    }
                }
            }
            Outcome::False if v.god == dream.from => {
                v.faith = v.faith.saturating_sub(DREAM_FALSE_DOUBT as u8);
            }
            _ => {}
        }
    }

    /// Whether the place is as the dream said.
    fn dream_holds(&self, tribe: TribeId, d: &Dream) -> bool {
        let (px, py) = d.place;
        match d.meaning {
            Meaning::Food => (-DREAM_RADIUS..=DREAM_RADIUS).any(|dy| {
                (-DREAM_RADIUS..=DREAM_RADIUS).any(|dx| {
                    self.map
                        .get(px + dx, py + dy)
                        .is_some_and(|t| t.terrain == Terrain::Berries && t.amount > 0)
                })
            }),
            Meaning::Settle => self.map.region_at(px, py).is_some_and(|r| {
                self.region_owner[r.0 as usize].is_none()
                    && self.map.regions[r.0 as usize]
                        .neighbours
                        .iter()
                        .any(|n| self.tribes[tribe.0 as usize].owns(*n))
            }),
            Meaning::Danger => self.map.region_at(px, py).is_some_and(|r| {
                let mine = self.tribes[tribe.0 as usize].patron;
                let hostile = |g: RegionId| {
                    self.region_owner[g.0 as usize].is_some_and(|o| self.tribes[o.0 as usize].patron != mine)
                };
                hostile(r) || self.map.regions[r.0 as usize].neighbours.iter().any(|n| hostile(*n))
            }),
        }
    }

    fn dream_resolved(&mut self, tribe: TribeId, d: &Dream) {
        let t = &mut self.tribes[tribe.0 as usize];
        match d.outcome {
            Outcome::True => {
                self.stats.dreams_true += 1;
                if t.patron == d.from {
                    t.image = Some(d.symbol);
                }
                match d.meaning {
                    Meaning::Settle => {
                        if let Some(region) = self.map.region_at(d.place.0, d.place.1) {
                            t.omen =
                                Some(Omen { region, from: d.from, until: self.tick + 3_000, heeded: true });
                        }
                    }
                    Meaning::Danger => t.stores = (t.stores + 4).min(crate::decisions::MAX_STORES),
                    Meaning::Food => {}
                }
                let god = &mut self.players[d.from.0 as usize];
                god.faith = (god.faith + DREAM_TRUE_FAITH).min(crate::MAX_FAITH);
            }
            Outcome::False => self.stats.dreams_false += 1,
            _ => {}
        }
    }

    /// Dreams nobody checked in time fade.
    pub(crate) fn forget_dreams(&mut self) {
        let tick = self.tick;
        for t in 0..self.tribes.len() {
            let Some(mut d) = self.tribes[t].dream else { continue };
            if d.outcome != Outcome::Pending || tick < d.tick + DREAM_TICKS {
                continue;
            }
            d.outcome = Outcome::Unchecked;
            self.tribes[t].dream = Some(d);
            if let Some(v) = self.villagers.iter_mut().find(|v| v.id == d.dreamer && v.god == d.from) {
                v.faith = v.faith.saturating_sub(5);
            }
        }
    }
}

/// A stand-in while a villager is taken out of the list to be updated.
pub(crate) fn placeholder() -> crate::Villager {
    crate::Villager {
        id: 0,
        species: crate::SpeciesId::VARKATHI,
        tribe: TribeId(0),
        home: RegionId(0),
        x: 0,
        y: 0,
        activity: Activity::Idle,
        task: Task::Gather,
        job: crate::Resource::Food,
        carrying: None,
        path: Vec::new(),
        move_progress: 0,
        work_left: 0,
        hunger: 0,
        age: 0,
        lifespan: 0,
        personality: Default::default(),
        parents: [0, 0],
        fatigue: 0,
        loneliness: 0,
        pray_urge: 0,
        guide: None,
        god: PlayerId(0),
        faith: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, GameSetup, Input, RejectReason};

    fn dream(w: &World, person: u32, (x, y): (i32, i32), meaning: Meaning) -> Input {
        Input {
            tick: w.tick,
            player: PlayerId(0),
            seq: 0,
            command: Command::Dream { person, x, y, symbol: Symbol::Heron as u8, meaning: meaning as u8 },
        }
    }

    fn run_until_resolved(w: &mut World) -> Outcome {
        for _ in 0..600 {
            w.step(&[]);
            if let Some(d) = w.tribes[0].dream {
                if d.outcome != Outcome::Pending {
                    return d.outcome;
                }
            }
        }
        Outcome::Pending
    }

    /// A world whose first founder is a devout visionary, and a spot a few
    /// tiles from the hearth.
    fn setup() -> (World, u32, (i32, i32)) {
        let mut w = World::from_setup(&GameSetup::with_ai_gods(3, 64, 64, 1));
        let v = &mut w.villagers[0];
        v.faith = 100;
        v.personality.traits[Trait::Piety as usize] = 100;
        v.personality.quirks |= Quirk::Visionary.bit();
        let id = v.id;
        let (hx, hy) = w.tribes[0].capital().unwrap().hearth;
        let spot = w.map.nearest_walkable(hx + 6, hy).unwrap();
        (w, id, spot)
    }

    #[test]
    fn a_true_dream_lifts_faith_and_gives_the_tribe_its_image_of_the_god() {
        let (mut w, id, spot) = setup();
        // Make it true: berries there.
        w.map.set_terrain(spot.0, spot.1, Terrain::Berries);
        assert!(w.step(&[dream(&w, id, spot, Meaning::Food)]).is_empty());
        assert!(w.villagers.iter().any(|v| v.task == Task::CheckDream), "nobody went to see");
        assert_eq!(run_until_resolved(&mut w), Outcome::True);
        assert_eq!(w.tribes[0].image, Some(Symbol::Heron));
        assert_eq!(w.stats.dreams_true, 1);
        assert!(w.villagers.iter().any(|v| v.personality.has(Quirk::DreamWitness)));
    }

    #[test]
    fn a_false_dream_costs_trust() {
        let (mut w, id, spot) = setup();
        // Make it false: no berries anywhere near.
        for dy in -DREAM_RADIUS..=DREAM_RADIUS {
            for dx in -DREAM_RADIUS..=DREAM_RADIUS {
                if w.map.get(spot.0 + dx, spot.1 + dy).is_some_and(|t| t.terrain == Terrain::Berries) {
                    w.map.set_terrain(spot.0 + dx, spot.1 + dy, Terrain::Grass);
                }
            }
        }
        assert!(w.step(&[dream(&w, id, spot, Meaning::Food)]).is_empty());
        assert_eq!(run_until_resolved(&mut w), Outcome::False);
        assert_eq!(w.tribes[0].image, None);
        assert_eq!(w.stats.dreams_false, 1);
    }

    #[test]
    fn bad_dreams_are_refused_and_change_nothing() {
        let (mut w, id, spot) = setup();
        let mut control = w.clone();
        let mut bad_symbol = dream(&w, id, spot, Meaning::Food);
        bad_symbol.command = Command::Dream { person: id, x: spot.0, y: spot.1, symbol: 99, meaning: 0 };
        let mut nobody = dream(&w, 999_999, spot, Meaning::Food);
        nobody.seq = 1;
        let mut off_map = dream(&w, id, (-5, 0), Meaning::Food);
        off_map.seq = 2;
        let reasons: Vec<RejectReason> =
            w.step(&[bad_symbol, nobody, off_map]).iter().map(|r| r.reason).collect();
        assert_eq!(
            reasons,
            [RejectReason::UnknownDream, RejectReason::NoSuchPerson, RejectReason::OutOfBounds]
        );
        control.step(&[]);
        assert_eq!(w.state_hash(), control.state_hash());
    }
}
