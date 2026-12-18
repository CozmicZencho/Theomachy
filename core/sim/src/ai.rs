//! How people decide what to do: integer utility scores.
//!
//! An idle person thinks only on their own beat (every [`THINK_EVERY`]
//! ticks, offset by their id), so a crowd never thinks on the same tick.
//! When they think, they score every [`Choice`] with integer weights from
//! their needs (hunger of the tribe, fatigue, loneliness, the urge to pray)
//! and their personality, add a small random whim from the world `Rng`, and
//! take the highest score; ties go to the earlier choice in
//! [`Choice::ALL`]. The same person in the same situation tends to do the
//! same thing, and two people with different traits clearly don't.
//!
//! People who talk are paired up every [`TALK_ROUND`] ticks, by the region
//! they stand in. Visitors walk to a neighbouring tribe's hearth to talk,
//! which is how gods meet through their believers (and, from 0.5.4, how
//! beliefs cross borders).

use crate::map::Resource;
use crate::personality::{Quirk, Trait};
use crate::rng::mix;
use crate::{Activity, Census, RegionId, Villager, World, HOUSE_STONE_COST, HOUSE_WOOD_COST};
use serde::{Deserialize, Serialize};

/// An idle person thinks once every this many ticks (on their own beat).
pub const THINK_EVERY: u64 = 4;
/// Ticks an idle person waits before thinking again after finding nothing
/// to do (no path to anything).
pub const STUCK_WAIT: u16 = 20;
/// Needs (fatigue, loneliness, the urge to pray) run from 0 to this.
pub const NEED_MAX: u16 = 1_000;
/// Fatigue at which a person works at half speed.
pub const WEARY_AT: u16 = 800;
/// Ticks of rest at the hearth, and fatigue shed per tick of it.
pub const REST_TICKS: u16 = 60;
pub const REST_RECOVERY: u16 = 12;
/// Ticks of prayer at the hearth.
pub const PRAY_TICKS: u16 = 30;
/// Faith a finished prayer gives the person's god.
pub const PRAYER_FAITH: u32 = 1;
/// Ticks spent talking at a hearth, and how often talkers are paired up.
pub const TALK_TICKS: u16 = 30;
pub const TALK_ROUND: u64 = 10;
/// Loneliness a conversation takes away, for each side.
pub const TALK_RELIEF: u16 = 400;
/// Largest random whim added to each score.
pub const WHIM: u32 = 60;

/// What a person is doing it for: why they are walking, or what they do
/// when they get there. Values are part of the C ABI and saves: never
/// renumber; add at the end.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Task {
    /// Fetching `Villager::job` and carrying it home.
    #[default]
    Gather = 0,
    /// Going home to rest.
    Rest = 1,
    /// Going to the hearth to pray.
    Pray = 2,
    /// Going to the hearth to talk with whoever is there.
    Talk = 3,
    /// Going to a neighbouring tribe's hearth to talk with strangers.
    Visit = 4,
    /// Wandering off to see what is out there.
    Explore = 5,
    /// Going to see whether a dream was true.
    CheckDream = 6,
    /// Following a god's creature (see [`crate::domain`]).
    FollowCreature = 7,
}

/// One thing a person could do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Gather(Resource),
    Rest,
    Pray,
    Talk,
    Visit,
    Explore,
}

impl Choice {
    /// Every choice, in tie-break order.
    pub const ALL: [Choice; 8] = [
        Choice::Gather(Resource::Food),
        Choice::Gather(Resource::Wood),
        Choice::Gather(Resource::Stone),
        Choice::Rest,
        Choice::Pray,
        Choice::Talk,
        Choice::Visit,
        Choice::Explore,
    ];
}

/// What a person knows about their tribe when they think.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outlook {
    pub food: u32,
    pub wood: u32,
    pub stone: u32,
    pub people: u32,
    pub housing: u32,
    /// Whether another tribe's settlement borders their home region.
    pub foreigners_near: bool,
    /// Food per person the tribe wants banked (0 means the default).
    pub stores: u32,
}

/// How much the tribe needs each resource, 0..=1000: the emptier the store
/// against what the tribe wants banked, the higher.
pub fn resource_need(o: &Outlook, r: Resource) -> u32 {
    let short_of_room = o.people + 2 >= o.housing;
    let (have, want, floor, top) = match r {
        Resource::Food => {
            let per_person = if o.stores == 0 { crate::decisions::BASE_STORES } else { o.stores };
            (o.food, 10 + o.people * per_person, 200, 1000)
        }
        Resource::Wood => (o.wood, HOUSE_WOOD_COST * 3, 100, 900),
        Resource::Stone => (o.stone, HOUSE_STONE_COST * 3, 100, 900),
    };
    let need = top - have.min(want) * (top - floor) / want.max(1);
    if r != Resource::Food && !short_of_room {
        need / 2
    } else {
        need
    }
}

/// A person's own liking for each kind of work, 0..200, fixed for life
/// (from their id, so it costs no state and no `Rng`).
pub fn work_liking(id: u32, r: Resource) -> u32 {
    (mix((id as u64) << 2 | r as u64) % 200) as u32
}

/// The utility of one choice for one person, before the random whim.
/// Integers only; higher is better. Choices that make no sense now score 0.
pub fn utility(v: &Villager, o: &Outlook, choice: Choice) -> u32 {
    let p = &v.personality;
    let t = |x: Trait| p.get(x);
    let hardship = resource_need(o, Resource::Food);
    let score: i64 = match choice {
        Choice::Gather(r) => {
            let mut s = resource_need(o, r) * (60 + t(Trait::Diligence) / 2) / 100 + work_liking(v.id, r);
            // Those who have starved once keep gathering food after the
            // larder looks full.
            if r == Resource::Food && p.has(Quirk::FamineScarred) && o.food < o.people * 8 {
                s += 250;
            }
            s as i64
        }
        Choice::Rest => v.fatigue as i64 * (140 - t(Trait::Diligence) as i64) / 100 - 250,
        Choice::Pray => {
            // The devout pray more when times are hard; the doubting don't.
            // Strong believers pray more; those losing faith less.
            let mut s =
                v.pray_urge as i64 + (hardship * t(Trait::Piety) / 200) as i64 + v.faith as i64 * 2 - 400;
            if p.has(Quirk::Visionary) || p.has(Quirk::MiracleTouched) {
                s += 80;
            }
            s
        }
        Choice::Talk => v.loneliness as i64 - 250,
        Choice::Visit => {
            if !o.foreigners_near {
                0
            } else {
                // Strangers draw the curious and the sociable.
                v.loneliness as i64 * t(Trait::Curiosity) as i64 / 100 + t(Trait::Curiosity) as i64 * 2 - 350
            }
        }
        Choice::Explore => {
            t(Trait::Curiosity) as i64 * 4 + t(Trait::Boldness) as i64 * 2 - 450 - hardship as i64 / 4
        }
    };
    score.max(0) as u32
}

impl World {
    /// An idle person decides what to do next, if it is their beat.
    pub(crate) fn think(&mut self, v: &mut Villager, census: &Census) {
        if v.work_left > 0 {
            v.work_left -= 1;
            return;
        }
        if self.tick.wrapping_add(v.id as u64) % THINK_EVERY != 0 {
            return;
        }
        let outlook = self.outlook(v, census);
        let mut best: Option<(u32, usize)> = None;
        for (i, &choice) in Choice::ALL.iter().enumerate() {
            let base = utility(v, &outlook, choice);
            if base == 0 {
                continue;
            }
            let score = base + self.rng.below(WHIM + 1);
            if best.map_or(true, |(b, _)| score > b) {
                best = Some((score, i));
            }
        }
        let choice = best.map_or(Choice::Gather(Resource::Food), |(_, i)| Choice::ALL[i]);
        if !self.start(v, choice) && !self.start(v, Choice::Gather(Resource::Food)) {
            v.work_left = STUCK_WAIT;
        }
    }

    fn outlook(&self, v: &Villager, census: &Census) -> Outlook {
        let tribe = &self.tribes[v.tribe.0 as usize];
        let s = tribe.stockpile;
        Outlook {
            food: s.food,
            wood: s.wood,
            stone: s.stone,
            people: census.tribe_people[v.tribe.0 as usize],
            housing: tribe.housing,
            foreigners_near: self.foreign_hearth(v).is_some(),
            stores: tribe.stores,
        }
    }

    /// The hearth of another tribe's settlement next to this person's home
    /// region, if any (the lowest region id).
    fn foreign_hearth(&self, v: &Villager) -> Option<(i32, i32)> {
        let region = self.map.regions.get(v.home.0 as usize)?;
        region.neighbours.iter().find_map(|n| {
            let owner = self.region_owner[n.0 as usize]?;
            if owner == v.tribe {
                return None;
            }
            self.tribes[owner.0 as usize].settlement(*n).map(|s| s.hearth)
        })
    }

    /// Sets off on a choice. Returns false if there is no way to do it.
    fn start(&mut self, v: &mut Villager, choice: Choice) -> bool {
        let (task, path) = match choice {
            Choice::Gather(r) => {
                v.job = r;
                (Task::Gather, self.path_to_work(v, r))
            }
            Choice::Rest | Choice::Pray | Choice::Talk => {
                let task = match choice {
                    Choice::Rest => Task::Rest,
                    Choice::Pray => Task::Pray,
                    _ => Task::Talk,
                };
                let home = self.hearth_of(v);
                (task, home.and_then(|h| self.map.find_path((v.x, v.y), |x, y, _| (x, y) == h)))
            }
            Choice::Visit => {
                let there = self.foreign_hearth(v);
                (Task::Visit, there.and_then(|h| self.map.find_path((v.x, v.y), |x, y, _| (x, y) == h)))
            }
            Choice::Explore => {
                let r = v.species.traits().senses.sight as i32;
                let dx = self.rng.below(2 * r as u32 + 1) as i32 - r;
                let dy = self.rng.below(2 * r as u32 + 1) as i32 - r;
                let goal = (v.x + dx, v.y + dy);
                (Task::Explore, self.map.find_path_near((v.x, v.y), r, |x, y, _| (x, y) == goal))
            }
        };
        let Some(path) = path else { return false };
        v.task = task;
        v.path = path;
        v.activity = Activity::Walking;
        v.move_progress = 0;
        if v.path.is_empty() {
            self.arrive(v); // already there
        }
        true
    }

    /// A path to the nearest tile of `r` the person may work (their own
    /// tribe's land or free land), or to anything gatherable if none is left.
    fn path_to_work(&self, v: &Villager, r: Resource) -> Option<Vec<(i32, i32)>> {
        let tribe = v.tribe;
        let (map, owners) = (&self.map, &self.region_owner);
        let ours = |x: i32, y: i32| {
            map.region_at(x, y).map_or(true, |g| owners[g.0 as usize].map_or(true, |o| o == tribe))
        };
        map.find_path((v.x, v.y), |x, y, t| t.amount > 0 && t.terrain.resource() == Some(r) && ours(x, y))
            .or_else(|| {
                map.find_path((v.x, v.y), |x, y, t| {
                    t.amount > 0 && t.terrain.resource().is_some() && ours(x, y)
                })
            })
    }

    /// Reached the end of a walk taken for a non-gathering task.
    pub(crate) fn arrive_for(&mut self, v: &mut Villager) {
        let (activity, ticks) = match v.task {
            // Gatherers arrive in `World::arrive`; this is never reached.
            Task::Gather => (Activity::Idle, 0),
            Task::Rest => (Activity::Resting, REST_TICKS),
            Task::Pray => (Activity::Praying, PRAY_TICKS),
            Task::Talk | Task::Visit => (Activity::Talking, TALK_TICKS),
            Task::Explore => (Activity::Idle, 0),
            Task::CheckDream => return self.check_dream(v),
            Task::FollowCreature => return self.guide_arrived(v),
        };
        v.activity = activity;
        v.work_left = ticks;
    }

    /// One tick of resting, praying or talking.
    pub(crate) fn keep_busy(&mut self, v: &mut Villager) {
        if v.activity == Activity::Resting {
            v.fatigue = v.fatigue.saturating_sub(REST_RECOVERY);
        }
        v.work_left = v.work_left.saturating_sub(1);
        if v.work_left > 0 {
            return;
        }
        if v.activity == Activity::Praying {
            v.pray_urge = 0;
            self.prayed(v);
        }
        v.activity = Activity::Idle;
    }

    /// Needs grow a little every tick: fatigue from work and walking,
    /// loneliness by sociability, the urge to pray by piety.
    pub(crate) fn grow_needs(&self, v: &mut Villager) {
        let beat = (self.tick.wrapping_add(v.id as u64 * 7) % 100) as u32;
        // Each species tires at its own rate, spread exactly over the beats;
        // walking tires at half the rate of work.
        let fatigue = v.species.traits().body.fatigue;
        let gain = match v.activity {
            Activity::Gathering | Activity::Returning => crate::per_beat(fatigue, beat as u64),
            Activity::Walking => crate::per_beat(fatigue / 2, beat as u64),
            _ => 0,
        };
        v.fatigue = (v.fatigue + gain as u16).min(NEED_MAX);
        if v.activity != Activity::Talking && beat < v.personality.get(Trait::Sociability) {
            v.loneliness = (v.loneliness + 1).min(NEED_MAX);
        }
        if v.activity != Activity::Praying && beat < v.personality.get(Trait::Piety) {
            v.pray_urge = (v.pray_urge + 1).min(NEED_MAX);
        }
    }

    /// Every [`TALK_ROUND`] ticks, people who are free to talk and stand in
    /// the same region pair up (in a shuffled but deterministic order) and
    /// talk: those who came to talk, those resting at a hearth, and
    /// gatherers out on unclaimed land, where people of different tribes
    /// cross paths.
    pub(crate) fn conversations(&mut self) {
        let tick = self.tick;
        let owners = &self.region_owner;
        let mut talkers: Vec<(RegionId, u64, usize)> = self
            .villagers
            .iter()
            .enumerate()
            .filter_map(|(i, v)| {
                let region = self.map.region_at(v.x, v.y)?;
                let free = match v.activity {
                    Activity::Talking | Activity::Resting => true,
                    Activity::Gathering => owners[region.0 as usize].is_none(),
                    _ => false,
                };
                free.then(|| (region, mix(tick ^ (v.id as u64) << 20), i))
            })
            .collect();
        talkers.sort_unstable();
        for pair in talkers.chunks_exact(2) {
            let ((ra, _, a), (rb, _, b)) = (pair[0], pair[1]);
            if ra == rb {
                self.converse(a, b);
            }
        }
    }

    /// Two people talk. Both feel less alone, they talk about their gods
    /// (see [`faith`](crate::faith)), and if they belong to tribes of
    /// different gods, each god learns of the other through them.
    fn converse(&mut self, a: usize, b: usize) {
        self.share_beliefs(a, b);
        for i in [a, b] {
            let v = &mut self.villagers[i];
            v.loneliness = v.loneliness.saturating_sub(TALK_RELIEF);
        }
        let ga = self.tribes[self.villagers[a].tribe.0 as usize].patron;
        let gb = self.tribes[self.villagers[b].tribe.0 as usize].patron;
        self.meet(ga, gb);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::personality::Personality;
    use crate::{SpeciesId, TribeId};

    fn person(traits: [u8; 8]) -> Villager {
        Villager {
            id: 1,
            species: SpeciesId::VARKATHI,
            tribe: TribeId(0),
            home: RegionId(0),
            x: 0,
            y: 0,
            activity: Activity::Idle,
            task: Task::Gather,
            job: Resource::Food,
            carrying: None,
            path: Vec::new(),
            move_progress: 0,
            work_left: 0,
            hunger: 0,
            age: 0,
            lifespan: 1,
            personality: Personality { traits, nature: traits, quirks: 0 },
            parents: [0, 0],
            fatigue: 0,
            loneliness: 0,
            pray_urge: 0,
            guide: None,
            god: crate::PlayerId(0),
            faith: 50,
        }
    }

    fn best(v: &Villager, o: &Outlook) -> Choice {
        let mut top = (0, Choice::ALL[0]);
        for c in Choice::ALL {
            let s = utility(v, o, c);
            if s > top.0 {
                top = (s, c);
            }
        }
        top.1
    }

    #[test]
    fn hungry_tribes_gather_food() {
        let v = person([50; 8]);
        let starving = Outlook {
            food: 0,
            wood: 0,
            stone: 0,
            people: 20,
            housing: 40,
            foreigners_near: false,
            stores: 0,
        };
        assert_eq!(resource_need(&starving, Resource::Food), 1000);
        assert_eq!(best(&v, &starving), Choice::Gather(Resource::Food));
        let fed = Outlook { food: 10_000, ..starving };
        assert_eq!(resource_need(&fed, Resource::Food), 200);
    }

    #[test]
    fn personality_changes_the_choice() {
        let o = Outlook {
            food: 500,
            wood: 60,
            stone: 30,
            people: 20,
            housing: 40,
            foreigners_near: true,
            stores: 0,
        };
        // The same lonely, worn-out moment, two different people.
        let mut devout = person([50, 50, 100, 10, 50, 50, 10, 50]);
        devout.pray_urge = 700;
        devout.loneliness = 600;
        let mut gossip = person([50, 50, 10, 100, 50, 50, 50, 50]);
        gossip.pray_urge = 100;
        gossip.loneliness = 900;
        let mut seeker = person([50, 50, 10, 50, 100, 50, 100, 50]);
        seeker.loneliness = 500;
        assert_eq!(best(&devout, &o), Choice::Pray);
        assert_eq!(best(&gossip, &o), Choice::Talk);
        assert!(matches!(best(&seeker, &o), Choice::Visit | Choice::Explore));
        // A lazy person rests sooner than a diligent one.
        let mut lazy = person([50, 50, 50, 50, 50, 0, 50, 50]);
        let mut keen = person([50, 50, 50, 50, 50, 100, 50, 50]);
        lazy.fatigue = 700;
        keen.fatigue = 700;
        assert!(utility(&lazy, &o, Choice::Rest) > utility(&keen, &o, Choice::Rest));
    }
}
