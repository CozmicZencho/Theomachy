//! Per-person faith: who each person believes in, and how strongly.
//!
//! Every person follows one god (usually their tribe's patron, but not
//! always) with a faith of 0 to 100. Faith rises when they pray, when they
//! see their god's miracle and when fellow believers talk it up. It falls
//! when their god stays silent through hunger and crowding, and when a
//! believer of another god talks to them. A doubting, disloyal or curious
//! person can **convert** to the other god.
//!
//! Gods are paid by belief: every [`FAITH_INTERVAL`](crate::FAITH_INTERVAL)
//! ticks a god gains one faith point per [`FAITH_PER_POINT`] points of its
//! believers' faith, wherever they live.
//!
//! When most people living at a settlement have turned to one rival god,
//! the settlement **breaks away**: it joins a tribe of that god next door if
//! one of the same species borders it, or else founds a new tribe of its
//! own under that god, taking its region along. A tribe whose last
//! settlement turns simply changes its patron. So one species can split
//! between gods, and a god can win a people without ever creating one.
//!
//! As everywhere in the sim: integers only, the world `Rng`, and gods only
//! shift the odds. Nobody is ordered to believe.

use crate::personality::{Quirk, Trait};
use crate::player::PlayerId;
use crate::region::RegionId;
use crate::tribe::{Settlement, Tribe, TribeId};
use crate::{Census, Stockpile, World};

/// Highest faith.
pub const FAITH_MAX: u8 = 100;
/// Points of believers' faith per point of a god's faith income.
pub const FAITH_PER_POINT: u32 = 250;
/// Faith a finished prayer adds (more for the devout).
pub const PRAYER_LIFT: u8 = 3;
/// Faith gained by seeing one's own god work a miracle.
pub const MIRACLE_LIFT: u8 = 20;
/// Faith lost by seeing a rival god's miracle.
pub const RIVAL_MIRACLE_DOUBT: u8 = 15;
/// Faith lost every faith interval by someone hungry with an empty larder,
/// or living packed in (crowding level 2 or more).
pub const HARDSHIP_DOUBT: u8 = 3;
/// Below this faith a person can be won over by another god.
pub const CONVERT_BELOW: u8 = 35;
/// A convert's faith in their new god.
pub const CONVERT_FAITH: u8 = 35;
/// Fewest residents for a settlement to break away.
pub const BREAKAWAY_MIN_PEOPLE: u32 = 4;
/// Percent of a settlement's residents who must follow one rival god for it
/// to break away.
pub const BREAKAWAY_PERCENT: u32 = 60;

/// Starting faith for someone born into, or founding, a tribe.
pub(crate) fn starting_faith(piety: u32, roll: u32) -> u8 {
    (25 + piety / 2 + roll).min(FAITH_MAX as u32) as u8
}

fn lift(f: &mut u8, by: u32) {
    *f = (*f as u32 + by).min(FAITH_MAX as u32) as u8;
}

fn sink(f: &mut u8, by: u32) {
    *f = (*f as u32).saturating_sub(by) as u8;
}

impl World {
    /// A finished prayer strengthens the one who prayed.
    pub(crate) fn prayed(&mut self, v: &mut crate::Villager) {
        let Some(player) = self.players.get_mut(v.god.0 as usize) else { return }; // no god to pray to
        lift(&mut v.faith, PRAYER_LIFT as u32 + v.personality.get(Trait::Piety) / 40);
        player.faith = (player.faith + crate::ai::PRAYER_FAITH).min(crate::MAX_FAITH);
    }

    /// Someone saw god `by` work a miracle near them.
    pub(crate) fn witnessed(&mut self, i: usize, by: PlayerId) {
        let v = &mut self.villagers[i];
        if v.god == by {
            lift(&mut v.faith, MIRACLE_LIFT as u32);
            return;
        }
        if !v.god.is_god() {
            // Someone who believes in nothing sees a god's power.
            let p = &v.personality;
            let open = p.get(Trait::Curiosity) + p.get(Trait::Piety);
            if self.rng.chance(open, 300) {
                self.convert(i, by);
            }
            return;
        }
        // Another god's power, right in front of them.
        let steady = if v.personality.has(Quirk::IronWilled) { 3 } else { 1 };
        sink(&mut v.faith, RIVAL_MIRACLE_DOUBT as u32 / steady);
        let open = v.personality.get(Trait::Curiosity) + 100 - v.personality.get(Trait::Loyalty);
        if v.faith < CONVERT_BELOW && self.rng.chance(open, 400) {
            self.convert(i, by);
        }
    }

    pub(crate) fn convert(&mut self, i: usize, to: PlayerId) {
        let v = &mut self.villagers[i];
        v.god = to;
        v.faith = CONVERT_FAITH;
        v.personality.learn(Quirk::Convert);
        self.stats.conversions += 1;
    }

    /// Two people talk about their gods. Believers of the same god hearten
    /// each other; believers of different gods each try to sway the other.
    pub(crate) fn share_beliefs(&mut self, a: usize, b: usize) {
        self.sway(a, b);
        self.sway(b, a);
    }

    /// `speaker` talks to `listener` about their god.
    fn sway(&mut self, speaker: usize, listener: usize) {
        let s = &self.villagers[speaker];
        if !s.god.is_god() {
            return; // nobody to speak for
        }
        let (god, conviction) = (s.god, s.faith as u32);
        let mut voice = conviction * (50 + s.personality.get(Trait::Sociability)) / 100;
        if s.personality.has(Quirk::SilverTongued) {
            voice *= 2;
        }
        // Tales of miracles carry.
        if s.personality.has(Quirk::MiracleTouched) || s.personality.has(Quirk::Godmade) {
            voice += 15;
        }
        let l = &self.villagers[listener];
        if l.god == god {
            // Fellow believers bring the wavering up toward their own
            // conviction, never past it.
            if voice > l.faith as u32 && conviction > l.faith as u32 {
                let lift_by = (1 + (voice - l.faith as u32) / 25).min(conviction - l.faith as u32);
                lift(&mut self.villagers[listener].faith, lift_by);
            }
            return;
        }
        self.stats.foreign_talks += 1;
        // A stranger's god. The open-minded listen, the loyal and the
        // iron-willed don't.
        let p = &l.personality;
        let mut guard = l.faith as u32 + p.get(Trait::Loyalty) / 2 + 20;
        if p.has(Quirk::IronWilled) {
            guard += 50;
        }
        let openness = p.get(Trait::Curiosity) + p.get(Trait::Ambition) / 2;
        if self.rng.below(voice + guard) >= voice {
            return;
        }
        let doubt = 4 + openness / 10;
        sink(&mut self.villagers[listener].faith, doubt);
        let l = &self.villagers[listener];
        let disloyal = 100 - l.personality.get(Trait::Loyalty);
        if l.faith < CONVERT_BELOW && self.rng.chance(disloyal + openness / 2, 150) {
            self.convert(listener, god);
        }
    }

    /// Every faith interval: hard times wear faith down, a fed and quiet
    /// life lets the devout drift back toward their own nature, and gods
    /// are paid by their believers.
    pub(crate) fn tend_faith(&mut self, census: &Census) {
        let mut income = vec![0u32; self.players.len()];
        for v in &mut self.villagers {
            if !v.god.is_god() {
                continue; // no faith to keep or lose
            }
            let tribe = &self.tribes[v.tribe.0 as usize];
            let crowding = census.crowding.get(v.home.0 as usize).copied().unwrap_or(0);
            let starving =
                v.hunger >= crate::EAT_AT_HUNGER as u32 * crate::HUNGER_SCALE && tribe.stockpile.food == 0;
            let steady = if v.personality.has(Quirk::IronWilled) { 3 } else { 1 };
            // Left alone, faith settles where a person's piety puts it:
            // prayer, miracles and fellow believers lift it above, silence
            // lets it sink back.
            let settle = 10 + v.personality.get(Trait::Piety) * 3 / 4;
            if starving || crowding >= 2 {
                // The god is silent while they suffer.
                sink(&mut v.faith, HARDSHIP_DOUBT as u32 / steady);
            } else if (v.faith as u32) < settle {
                lift(&mut v.faith, 1);
            } else if (v.faith as u32) > settle {
                sink(&mut v.faith, 1);
            }
            income[v.god.0 as usize] += v.faith as u32;
        }
        for (god, points) in self.players.iter_mut().zip(income) {
            god.faith = (god.faith + crate::FAITH_BASE + points / FAITH_PER_POINT).min(crate::MAX_FAITH);
        }
    }

    /// Settlements of tribe `id` where most people follow one rival god
    /// break away (at most one per call, the first in founding order).
    pub(crate) fn breakaways(&mut self, id: TribeId) {
        let tribe = &self.tribes[id.0 as usize];
        let patron = tribe.patron;
        let mut turned: Option<(usize, PlayerId)> = None;
        for (si, s) in tribe.settlements.iter().enumerate() {
            let mut by_god = vec![0u32; self.players.len()];
            let mut residents = 0;
            for v in self.villagers.iter().filter(|v| v.tribe == id && v.home == s.region) {
                if let Some(n) = by_god.get_mut(v.god.0 as usize) {
                    *n += 1;
                }
                residents += 1;
            }
            if residents < BREAKAWAY_MIN_PEOPLE {
                continue;
            }
            let (top, count) = by_god
                .iter()
                .enumerate()
                .filter(|&(g, _)| g != patron.0 as usize)
                .max_by_key(|&(g, &c)| (c, std::cmp::Reverse(g)))
                .map(|(g, &c)| (PlayerId(g as u8), c))
                .unwrap_or((patron, 0));
            if count * 100 >= residents * BREAKAWAY_PERCENT {
                turned = Some((si, top));
                break;
            }
        }
        let Some((si, god)) = turned else { return };
        self.stats.breakaways += 1;
        let tribe = &mut self.tribes[id.0 as usize];
        if tribe.settlements.len() == 1 {
            // The whole tribe has turned.
            tribe.patron = god;
            tribe.omen = None;
            self.note_contacts(id);
            return;
        }
        let settlement = tribe.settlements.remove(si);
        let region = settlement.region;
        let species = tribe.species;
        // Join a tribe of that god, of the same people, next door.
        let host = self.map.regions[region.0 as usize]
            .neighbours
            .iter()
            .filter_map(|n| self.region_owner[n.0 as usize])
            .filter(|&t| {
                let other = &self.tribes[t.0 as usize];
                t != id && other.patron == god && other.species == species
            })
            .min();
        let movers = self.villagers.iter().filter(|v| v.tribe == id && v.home == region).count() as u32;
        let people = self.villagers.iter().filter(|v| v.tribe == id).count().max(1) as u32;
        let share = |n: u32| n * movers / people;
        let old = &mut self.tribes[id.0 as usize];
        let taken = Stockpile {
            food: share(old.stockpile.food),
            wood: share(old.stockpile.wood),
            stone: share(old.stockpile.stone),
        };
        old.stockpile.food -= taken.food;
        old.stockpile.wood -= taken.wood;
        old.stockpile.stone -= taken.stone;
        let housing = share(old.housing).min(old.housing.saturating_sub(1));
        old.housing -= housing;
        let to = match host {
            Some(host) => {
                let t = &mut self.tribes[host.0 as usize];
                t.stockpile.food += taken.food;
                t.stockpile.wood += taken.wood;
                t.stockpile.stone += taken.stone;
                t.housing += housing;
                t.settlements.push(settlement);
                host
            }
            None => self.found_tribe(id, god, species, settlement, taken, housing),
        };
        self.region_owner[region.0 as usize] = Some(to);
        for v in self.villagers.iter_mut().filter(|v| v.tribe == id && v.home == region) {
            v.tribe = to;
        }
        self.note_contacts(to);
    }

    /// A new tribe for a settlement that broke away from `parent`: it keeps
    /// the parent's temperament and a drifted copy of its culture.
    fn found_tribe(
        &mut self,
        parent: TribeId,
        patron: PlayerId,
        species: crate::SpeciesId,
        settlement: Settlement,
        stockpile: Stockpile,
        housing: u32,
    ) -> TribeId {
        let temperament = self.tribes[parent.0 as usize].temperament;
        let culture =
            crate::personality::drift_culture(&self.tribes[parent.0 as usize].culture, &mut self.rng);
        let id = TribeId(self.tribes.len() as u32);
        self.tribes.push(Tribe {
            id,
            patron,
            species,
            settlements: vec![settlement],
            stockpile,
            housing: housing.max(crate::HOUSE_CAPACITY),
            temperament,
            culture,
            omen: None,
            stores: crate::decisions::BASE_STORES,
            last_festival: None,
            last_raid: None,
            dream: None,
            image: None,
        });
        id
    }

    /// How many people follow each god, wherever they live, indexed by
    /// `PlayerId`.
    pub fn believers(&self) -> Vec<u32> {
        let mut n = vec![0u32; self.players.len()];
        for v in &self.villagers {
            if let Some(c) = n.get_mut(v.god.0 as usize) {
                *c += 1;
            }
        }
        n
    }

    /// Residents of `region` (by hearth) who follow `god`.
    pub fn believers_in(&self, region: RegionId, god: PlayerId) -> u32 {
        self.villagers.iter().filter(|v| v.home == region && v.god == god).count() as u32
    }
}

#[cfg(test)]
mod tests {
    use crate::{Command, GameSetup, Input, PlayerId, Quirk, Settlement, Terrain, Trait, TribeId, World};

    fn run(w: &mut World, ticks: u64) {
        for _ in 0..ticks {
            w.step(&[]);
        }
    }

    #[test]
    fn everyone_starts_believing_in_their_tribes_god() {
        let w = World::from_setup(&GameSetup::with_ai_gods(4, 96, 96, 3));
        for v in &w.villagers {
            assert_eq!(v.god, w.tribes[v.tribe.0 as usize].patron);
            assert!(v.faith >= 25);
        }
        assert_eq!(w.believers(), vec![crate::STARTING_VILLAGERS; 4]);
    }

    #[test]
    fn a_rivals_miracles_can_win_a_doubter() {
        let mut w = World::from_setup(&GameSetup::with_ai_gods(4, 96, 96, 1));
        // A disloyal, curious doubter among god 0's people.
        let doubter = w.villagers.iter().position(|v| v.tribe == TribeId(0)).unwrap();
        let v = &mut w.villagers[doubter];
        v.faith = 10;
        v.personality.traits[Trait::Loyalty as usize] = 0;
        v.personality.traits[Trait::Curiosity as usize] = 100;
        let id = v.id;
        let rival = PlayerId(1);
        for seq in 0..40 {
            w.players[1].faith = 1_000;
            let Some((x, y)) = w.villagers.iter().find(|v| v.id == id).map(|v| (v.x, v.y)) else { break };
            w.map.set_terrain(x, y, Terrain::Grass);
            let input = Input { tick: w.tick, player: rival, seq, command: Command::Bless { x, y } };
            assert!(w.step(&[input]).is_empty());
            if w.villagers.iter().find(|v| v.id == id).is_some_and(|v| v.god == rival) {
                break;
            }
        }
        let v = w.villagers.iter().find(|v| v.id == id).expect("the doubter lived");
        assert_eq!(v.god, rival, "never converted");
        assert!(v.personality.has(Quirk::Convert));
        assert!(w.stats.conversions >= 1);
    }

    #[test]
    fn a_settlement_that_turns_breaks_away() {
        let mut w = World::from_setup(&GameSetup::with_ai_gods(4, 96, 96, 1));
        // Give tribe 0 a second settlement next door and move people there.
        let capital = w.tribes[0].capital().unwrap().region;
        let next = *w.map.regions[capital.0 as usize]
            .neighbours
            .iter()
            .find(|r| w.region_owner[r.0 as usize].is_none())
            .unwrap();
        let hearth = w.map.regions[next.0 as usize].center;
        w.tribes[0].settlements.push(Settlement { region: next, hearth, founded: 0 });
        w.region_owner[next.0 as usize] = Some(TribeId(0));
        for _ in 0..6 {
            w.spawn_villager(TribeId(0), next, hearth, crate::Origin::Founder);
        }
        // Everyone there has turned to god 1.
        for v in w.villagers.iter_mut().filter(|v| v.home == next) {
            v.god = PlayerId(1);
        }
        w.tribes[0].stockpile.food = 600;
        run(&mut w, crate::TRIBE_THINK_INTERVAL);
        let owner = w.region_owner[next.0 as usize].expect("still held");
        assert_ne!(owner, TribeId(0), "did not break away");
        let new = &w.tribes[owner.0 as usize];
        assert_eq!(new.patron, PlayerId(1));
        assert_eq!(new.species, w.tribes[0].species, "a new tribe of the same people");
        assert!(w.villagers.iter().filter(|v| v.home == next).all(|v| v.tribe == owner));
        assert!(w.tribes[0].stockpile.food < 600, "they took their share of the stores");
        assert_eq!(w.stats.breakaways, 1);
        // The capital stays with god 0.
        assert_eq!(w.region_owner[capital.0 as usize], Some(TribeId(0)));
    }

    #[test]
    fn a_tribe_that_turns_entirely_changes_its_god() {
        let mut w = World::from_setup(&GameSetup::with_ai_gods(4, 96, 96, 1));
        for v in w.villagers.iter_mut().filter(|v| v.tribe == TribeId(0)) {
            v.god = PlayerId(1);
        }
        run(&mut w, crate::TRIBE_THINK_INTERVAL);
        assert_eq!(w.tribes[0].patron, PlayerId(1));
        assert_eq!(w.tribes.len(), 2, "no new tribe");
    }
}
