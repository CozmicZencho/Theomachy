//! Creature domains (0.6.3): the small creatures a god works through.
//!
//! Each god chooses one domain, once (`Command::ChooseDomain`). Through its
//! creatures it works a cheap minor miracle, **guidance**
//! (`Command::Guide`): a creature of the domain appears to one person and
//! tries to lead them to food. Whether the person follows is theirs to
//! decide (hunger, curiosity and faith); the god never orders anyone. If
//! they follow and find food, they eat at once and believe more in the god
//! whose creature it was, and a stranger saved by another god's creature
//! may turn to it. If there is nothing there, they trust the god less.
//!
//! Domains differ in how far their creatures can lead, what they cost, how
//! compelling they are, and where they find food: most lead to berry
//! bushes, a shoal is itself food at the water's edge, and burrowers turn
//! up grubs on any open land. A domain also sets which creatures a god may
//! appear as in a dream. Our own design (see `docs/ROADMAP.md`).

use crate::ai::Task;
use crate::dreams::Symbol;
use crate::personality::{Quirk, Trait};
use crate::{Activity, Terrain, Villager, World};
use serde::{Deserialize, Serialize};

/// Which domain a god chose. Values are part of the C ABI, saves and
/// replays: never renumber; add at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DomainId(pub u8);

impl DomainId {
    pub const SWARM: DomainId = DomainId(0);
    pub const SHOAL: DomainId = DomainId(1);
    pub const FLOCK: DomainId = DomainId(2);
    pub const PACK: DomainId = DomainId(3);
    pub const BURROW: DomainId = DomainId(4);

    pub fn get(self) -> Option<&'static Domain> {
        DOMAINS.get(self.0 as usize)
    }
}

/// Where a domain's creatures find food.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finds {
    /// Berry bushes with fruit on them.
    Berries,
    /// The shoal itself: any land tile next to water.
    Shore,
    /// Grubs and roots: any grass or forest tile.
    Grubs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Domain {
    pub name: &'static str,
    /// Faith a guidance costs.
    pub guide_cost: u32,
    /// Farthest the place may be from the person, in tiles each way.
    pub reach: i32,
    /// Base percent chance that a person follows the creature.
    pub lure: u32,
    pub finds: Finds,
    /// The creatures the god may appear as in a dream.
    pub symbols: &'static [Symbol],
}

impl Domain {
    pub fn has_symbol(&self, s: Symbol) -> bool {
        self.symbols.contains(&s)
    }
}

/// The domain table, indexed by [`DomainId`]. A change here changes the
/// rules: bump `SIM_VERSION` and re-record the golden replay.
pub const DOMAINS: &[Domain] = &[
    Domain {
        name: "Swarm",
        guide_cost: 3,
        reach: 12,
        lure: 20,
        finds: Finds::Berries,
        symbols: &[Symbol::Beetle],
    },
    Domain {
        name: "Shoal",
        guide_cost: 4,
        reach: 16,
        lure: 25,
        finds: Finds::Shore,
        symbols: &[Symbol::Salmon],
    },
    Domain {
        name: "Flock",
        guide_cost: 5,
        reach: 24,
        lure: 25,
        finds: Finds::Berries,
        symbols: &[Symbol::Heron, Symbol::Owl],
    },
    Domain {
        name: "Pack",
        guide_cost: 6,
        reach: 16,
        lure: 35,
        finds: Finds::Berries,
        symbols: &[Symbol::Wolf, Symbol::Stag, Symbol::Bear],
    },
    Domain {
        name: "Burrow",
        guide_cost: 2,
        reach: 8,
        lure: 15,
        finds: Finds::Grubs,
        symbols: &[Symbol::Serpent],
    },
];

/// Faith a god gains when its creature leads someone to food.
pub const GUIDE_FOUND_FAITH: u32 = 8;
/// Faith a person gains when a creature of their own god feeds them, and
/// again as much if they were hungry.
pub const GUIDE_LIFT: u32 = 10;
/// Faith lost by a follower of the god when the creature led nowhere.
pub const GUIDE_DOUBT: u8 = 5;
/// Tiles around the place that count as "there".
pub const GUIDE_RADIUS: i32 = 1;
/// Someone who believes in no god and is fed by a creature comes to believe
/// in its god with this percent chance, plus a quarter of their piety and
/// curiosity, plus more if they were hungry; and starts with this faith.
pub const FIRST_BELIEF_ODDS: u32 = 15;
pub const FIRST_BELIEF_HUNGRY: u32 = 30;
pub const FIRST_BELIEF_FAITH: u8 = 50;

/// A creature leading someone: whose it is and where it is going.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guidance {
    pub god: crate::PlayerId,
    pub domain: DomainId,
    pub place: (i32, i32),
}

impl World {
    /// A creature appears to the person at index `i`. Validated by the
    /// caller (`World::apply`); this decides whether they follow it.
    pub(crate) fn guide(&mut self, i: usize, g: Guidance) {
        let Some(domain) = g.domain.get() else { return };
        let v = &self.villagers[i];
        if v.carrying.is_some() || v.task == Task::CheckDream || v.task == Task::FollowCreature {
            return; // busy: they don't notice it
        }
        // The hungry follow anything that might lead to food; the curious
        // follow out of wonder; believers follow their own god's creature.
        let eat_at = crate::EAT_AT_HUNGER as u32 * crate::HUNGER_SCALE;
        let mut odds =
            domain.lure + (v.hunger * 40 / eat_at.max(1)).min(40) + v.personality.get(Trait::Curiosity) / 4;
        if v.god == g.god {
            odds += v.faith as u32 / 4;
        }
        if !self.rng.chance(odds.min(95), 100) {
            return; // they don't follow
        }
        let goal = g.place;
        let Some(path) = self.map.find_path((v.x, v.y), |x, y, _| {
            (x - goal.0).abs() <= GUIDE_RADIUS && (y - goal.1).abs() <= GUIDE_RADIUS
        }) else {
            return; // the creature can't lead them there (water between)
        };
        let v = &mut self.villagers[i];
        v.guide = Some(g);
        v.task = Task::FollowCreature;
        v.path = path;
        v.activity = Activity::Walking;
        v.move_progress = 0;
        if v.path.is_empty() {
            let mut v = std::mem::replace(&mut self.villagers[i], crate::dreams::placeholder());
            self.guide_arrived(&mut v);
            self.villagers[i] = v;
        }
    }

    /// Someone following a creature reached the place: is there food?
    pub(crate) fn guide_arrived(&mut self, v: &mut Villager) {
        v.activity = Activity::Idle;
        v.work_left = 0;
        let Some(g) = v.guide.take() else { return };
        let Some(domain) = g.domain.get() else { return };
        let fed = self.creature_food(domain.finds, g.place);
        if !fed {
            self.stats.guides_failed += 1;
            if v.god == g.god {
                v.faith = v.faith.saturating_sub(GUIDE_DOUBT);
            }
            return;
        }
        let hungry = v.hunger >= crate::EAT_AT_HUNGER as u32 * crate::HUNGER_SCALE;
        v.hunger = 0;
        v.personality.learn(Quirk::MiracleTouched);
        self.stats.guides_found += 1;
        let god = &mut self.players[g.god.0 as usize];
        god.faith = (god.faith + GUIDE_FOUND_FAITH).min(crate::MAX_FAITH);
        if v.god == g.god {
            let lift = if hungry { GUIDE_LIFT * 2 } else { GUIDE_LIFT };
            v.faith = (v.faith as u32 + lift).min(100) as u8;
            // A tribe that has no picture of its god yet sees it as the
            // creature that fed one of them.
            let tribe = &mut self.tribes[v.tribe.0 as usize];
            if tribe.patron == g.god && tribe.image.is_none() {
                tribe.image = domain.symbols.first().copied();
            }
        } else if !v.god.is_god() {
            // Someone who believed in nothing was fed by a god's creature:
            // the way a god wins a first believer. The hungry, the pious
            // and the curious are moved most.
            let p = &v.personality;
            let odds = FIRST_BELIEF_ODDS
                + p.get(Trait::Piety) / 4
                + p.get(Trait::Curiosity) / 4
                + if hungry { FIRST_BELIEF_HUNGRY } else { 0 };
            if self.rng.chance(odds.min(95), 100) {
                v.god = g.god;
                v.faith = FIRST_BELIEF_FAITH;
                v.personality.learn(Quirk::Convert);
                self.stats.conversions += 1;
            }
        } else {
            // Another god's creature fed them: their faith wavers, and the
            // hungry and open-minded may turn.
            v.faith = v.faith.saturating_sub(if hungry { 20 } else { 10 });
            let p = &v.personality;
            let open = p.get(Trait::Curiosity) + 100 - p.get(Trait::Loyalty);
            if v.faith < crate::faith::CONVERT_BELOW && self.rng.chance(open, 200) {
                v.god = g.god;
                v.faith = crate::faith::CONVERT_FAITH;
                v.personality.learn(Quirk::Convert);
                self.stats.conversions += 1;
            }
        }
    }

    /// Whether a domain's creatures find food at a place, taking one berry
    /// if that is what they found.
    fn creature_food(&mut self, finds: Finds, (px, py): (i32, i32)) -> bool {
        let r = GUIDE_RADIUS;
        for dy in -r..=r {
            for dx in -r..=r {
                let (x, y) = (px + dx, py + dy);
                let Some(t) = self.map.get(x, y) else { continue };
                let found = match finds {
                    Finds::Berries => t.terrain == Terrain::Berries && t.amount > 0,
                    Finds::Grubs => matches!(t.terrain, Terrain::Grass | Terrain::Forest),
                    Finds::Shore => {
                        t.terrain != Terrain::Water
                            && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(ax, ay)| {
                                self.map.get(x + ax, y + ay).is_some_and(|n| n.terrain == Terrain::Water)
                            })
                    }
                };
                if found {
                    if finds == Finds::Berries {
                        if let Some(t) = self.map.get_mut(x, y) {
                            t.amount -= 1;
                        }
                    }
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, GameSetup, Input, PlayerId, RejectReason, TribeId};

    fn cmd(w: &World, seq: u32, command: Command) -> Input {
        Input { tick: w.tick, player: PlayerId(0), seq, command }
    }

    /// A world where god 0 chose `domain`, and its first founder is hungry,
    /// curious and devout (likely to follow), with a spot a few tiles away.
    fn setup(domain: DomainId) -> (World, u32, (i32, i32)) {
        let mut w = World::from_setup(&GameSetup::single_player(3, 64, 64));
        assert!(w.step(&[cmd(&w, 0, Command::ChooseDomain { domain: domain.0 })]).is_empty());
        w.tribes[0].stockpile.food = 0;
        let v = &mut w.villagers[0];
        v.faith = 100;
        v.hunger = crate::EAT_AT_HUNGER as u32 * crate::HUNGER_SCALE;
        v.personality.traits[Trait::Curiosity as usize] = 100;
        let id = v.id;
        let (hx, hy) = (v.x, v.y);
        let spot = w.map.nearest_walkable(hx + 4, hy).unwrap();
        (w, id, spot)
    }

    fn follow(w: &mut World, id: u32, spot: (i32, i32)) {
        let (x, y) = spot;
        assert!(w.step(&[cmd(w, 0, Command::Guide { person: id, x, y })]).is_empty());
        for _ in 0..300 {
            if w.stats.guides_found + w.stats.guides_failed > 0 {
                return;
            }
            w.step(&[]);
        }
    }

    #[test]
    fn a_god_with_only_a_domain_wins_a_first_believer_and_it_spreads() {
        let mut setup = GameSetup::with_ai_gods(9, 64, 64, 1);
        setup.opening = crate::Opening::Domains;
        let mut w = World::from_setup(&setup);
        assert!(w.tribes.iter().all(|t| t.patron == PlayerId::NONE));
        assert!(w.villagers.iter().all(|v| v.god == PlayerId::NONE && v.faith == 0));
        // No people of its own: creating a person on their land is refused.
        let (hx, hy) = w.tribes[0].capital().unwrap().hearth;
        let r = w.step(&[cmd(&w, 0, Command::SpawnVillager { x: hx, y: hy })]);
        assert_eq!(r[0].reason, RejectReason::NotYourLand);
        assert!(w.step(&[cmd(&w, 0, Command::ChooseDomain { domain: DomainId::BURROW.0 })]).is_empty());
        // Lead hungry people of tribe 0 to grubs until one believes.
        w.tribes[0].stockpile.food = 0;
        for seq in 0..40 {
            if w.villagers.iter().any(|v| v.god == PlayerId(0)) {
                break;
            }
            let Some(v) =
                w.villagers.iter().find(|v| v.tribe == TribeId(0) && v.task != Task::FollowCreature)
            else {
                break;
            };
            let (id, x, y) = (v.id, v.x + 1, v.y);
            w.step(&[cmd(&w, seq, Command::Guide { person: id, x, y })]);
            for _ in 0..30 {
                w.step(&[]);
            }
        }
        let first = w.believers()[0];
        assert!(first >= 1, "no first believer");
        assert!(w.players[0].known_gods == 0 || w.players[0].knows(PlayerId(1)));
        // Word of mouth: left alone, belief spreads through talk.
        for _ in 0..6_000 {
            w.step(&[]);
        }
        assert!(w.believers()[0] > first, "belief never spread: {} -> {}", first, w.believers()[0]);
    }

    #[test]
    fn a_god_chooses_its_domain_once() {
        let (mut w, _, _) = setup(DomainId::PACK);
        assert_eq!(w.players[0].domain, Some(DomainId::PACK));
        let again = w.step(&[cmd(&w, 0, Command::ChooseDomain { domain: 1 })]);
        assert_eq!(again[0].reason, RejectReason::DomainNotAllowed);
        let mut fresh = World::new(3, 64, 64);
        let bad = fresh.step(&[cmd(&fresh, 0, Command::ChooseDomain { domain: 99 })]);
        assert_eq!(bad[0].reason, RejectReason::DomainNotAllowed);
    }

    #[test]
    fn guidance_needs_a_domain_and_stays_in_reach() {
        let mut w = World::new(3, 64, 64);
        let (id, x, y) = (w.villagers[0].id, w.villagers[0].x, w.villagers[0].y);
        let r = w.step(&[cmd(&w, 0, Command::Guide { person: id, x, y })]);
        assert_eq!(r[0].reason, RejectReason::NoDomain);
        let (mut w, id, _) = setup(DomainId::BURROW);
        let (x, y) = (w.villagers[0].x + 20, w.villagers[0].y);
        let r = w.step(&[cmd(&w, 0, Command::Guide { person: id, x, y })]);
        assert!(matches!(r[0].reason, RejectReason::TooFar | RejectReason::OutOfBounds));
        // A pack god can't appear as a heron in a dream.
        let (mut w, id, spot) = setup(DomainId::PACK);
        let heron =
            Command::Dream { person: id, x: spot.0, y: spot.1, symbol: Symbol::Heron as u8, meaning: 0 };
        assert_eq!(w.step(&[cmd(&w, 0, heron)])[0].reason, RejectReason::NotYourCreature);
    }

    #[test]
    fn a_creature_leads_a_hungry_believer_to_food() {
        // Burrowers find grubs on open land, so the spot only needs grass.
        let (mut w, id, spot) = setup(DomainId::BURROW);
        w.map.set_terrain(spot.0, spot.1, Terrain::Grass);
        let faith_before = w.players[0].faith;
        follow(&mut w, id, spot);
        assert_eq!(w.stats.guides_found, 1, "they never followed or found nothing");
        let v = w.villagers.iter().find(|v| v.id == id).unwrap();
        assert!(v.personality.has(Quirk::MiracleTouched));
        assert!(v.hunger < crate::EAT_AT_HUNGER as u32 * crate::HUNGER_SCALE);
        assert!(w.players[0].faith > faith_before - DOMAINS[4].guide_cost);
        assert_eq!(w.tribes[0].image, Some(Symbol::Serpent));
    }

    #[test]
    fn a_creature_that_leads_nowhere_costs_trust() {
        // A swarm needs berries; make sure there are none near the spot.
        let (mut w, id, spot) = setup(DomainId::SWARM);
        for dy in -2..=2 {
            for dx in -2..=2 {
                if w.map.get(spot.0 + dx, spot.1 + dy).is_some_and(|t| t.terrain == Terrain::Berries) {
                    w.map.set_terrain(spot.0 + dx, spot.1 + dy, Terrain::Grass);
                }
            }
        }
        follow(&mut w, id, spot);
        assert_eq!(w.stats.guides_failed, 1);
        assert!(w.villagers.iter().find(|v| v.id == id).unwrap().faith < 100);
    }

    #[test]
    fn every_dream_symbol_has_one_domain() {
        for s in Symbol::ALL {
            assert_eq!(DOMAINS.iter().filter(|d| d.has_symbol(s)).count(), 1, "{s:?}");
        }
    }
}
