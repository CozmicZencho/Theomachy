//! Theomachy simulation core.
//!
//! Everything the game *is* lives here: the map, the villagers, the economy.
//! It has no knowledge of Unity, rendering, networking or wall-clock time.
//!
//! Rules that keep it deterministic (the same seed and the same commands give
//! bit-identical results on every machine, which multiplayer lockstep, replays
//! and desync checks all rely on):
//! - no floating point in simulation state or logic;
//! - all randomness comes from the seeded [`Rng`] stored in the world;
//! - no `HashMap`/`HashSet` iteration (their order is randomised);
//! - player input only enters as stamped [`Input`]s, applied at tick boundaries.
//!
//! [`World`] is pure game state. Pacing (pause and speed), the input queue and
//! the replay log live in a [`Session`], which drives a world.

pub mod ai;
pub mod clock;
pub mod decisions;
pub mod domain;
pub mod dreams;
pub mod faith;
pub mod input;
pub mod map;
pub mod personality;
pub mod player;
pub mod region;
pub mod replay;
pub mod rng;
pub mod save;
pub mod session;
pub mod species;
pub mod tribe;

pub use ai::{resource_need, utility, work_liking, Choice, Outlook, Task};
pub use clock::Clock;
pub use domain::{DomainId, Guidance, DOMAINS};
pub use input::{Input, RejectReason, Rejection};
pub use map::{Island, IslandId, Map, Resource, Terrain, Tile};
pub use personality::{Archetype, Personality, Quirk, QuirkKind, Trait};
pub use player::{GameSetup, Opening, PantheonId, Player, PlayerId, PlayerKind, PlayerSetup, MAX_PLAYERS};
pub use region::{Region, RegionId};
pub use replay::{Replay, ReplayError, ReplayReport};
pub use rng::Rng;
pub use save::{LoadError, SAVE_FORMAT_VERSION};
pub use session::Session;
pub use species::{pct, per_beat, Body, Life, Senses, SpeciesId, SpeciesTraits, Work, SPECIES};
pub use tribe::{crowding_percent, Omen, Settlement, Temperament, Tribe, TribeId};

/// The rules version. Two builds with the same `SIM_VERSION` turn the same
/// setup and inputs into the same game, bit for bit. Saves, replays and (in
/// 2.0) the multiplayer handshake refuse a different one.
///
/// Bump it whenever simulation behaviour changes, even if no struct changes
/// shape: a new rule, a retuned constant, a bug fix that alters outcomes.
/// The golden replay test fails when behaviour changes, as a reminder; then
/// bump this and re-record the golden replay (see `core/replays/README.md`).
pub const SIM_VERSION: u32 = 18;

use serde::{Deserialize, Serialize};

/// Ticks between steps from one tile to the next at speed 100.
pub const MOVE_TICKS: u8 = 3;
/// Walking progress one step takes: a person gains their species' speed
/// (100 for the reference body) each tick, so speed 100 steps every
/// [`MOVE_TICKS`].
pub const STEP_COST: u16 = MOVE_TICKS as u16 * 100;
/// Ticks spent working a tile before carrying a load home.
pub const GATHER_TICKS: u16 = 12;
/// Most a villager carries per trip, at carry 100.
pub const CARRY_CAPACITY: u16 = 5;
/// `Villager::hunger` is fixed-point: this many parts make one unit, so a
/// species' metabolism percent is added exactly every tick.
pub const HUNGER_SCALE: u32 = 100;
/// Hunger (in whole units) at which a villager eats one food from the
/// stockpile.
pub const EAT_AT_HUNGER: u16 = 150;
/// Hunger (in whole units) at which a villager starves, at starve-at 100.
pub const STARVE_AT_HUNGER: u16 = 600;
/// How often the village checks whether it can grow.
pub const GROWTH_INTERVAL: u64 = 40;
/// Starting housing, and housing added per house.
pub const START_HOUSING: u32 = 8;
/// Housing per house for display and defaults; each species' own number is
/// `Body::per_house`.
pub const HOUSE_CAPACITY: u32 = 4;
pub const HOUSE_WOOD_COST: u32 = 20;
pub const HOUSE_STONE_COST: u32 = 10;
/// A house of timber alone, or of stone alone, for land short of the other.
pub const TIMBER_HOUSE_WOOD: u32 = 40;
pub const STONE_HOUSE_STONE: u32 = 30;
/// Ticks between berry bushes regrowing one unit of food.
pub const BERRY_REGROW_INTERVAL: u64 = 25;
/// Founders of each tribe.
pub const STARTING_VILLAGERS: u32 = 5;
/// A new tribe's boldness is rolled from 0 to this.
pub const MAX_START_BOLDNESS: u32 = 40;
/// A new tribe's devotion is rolled from this to this plus the spread.
pub const MIN_START_DEVOTION: u32 = 40;
pub const DEVOTION_SPREAD: u32 = 50;
/// How often each tribe takes stock and decides what to do.
pub const TRIBE_THINK_INTERVAL: u64 = 100;
/// A tribe settles new land once its most crowded settlement reaches this
/// percent of what its species tolerates, less half its boldness.
pub const EXPAND_AT_PERCENT: u32 = 80;
/// Food a tribe spends to send settlers to new land.
pub const SETTLE_FOOD_COST: u32 = 40;
/// Fewest people sent to found a settlement.
pub const MIN_SETTLERS: u32 = 2;
/// Random weight in a tribe's choice of where to settle, against about 4 per
/// resource tile plus 1 per land tile.
pub const SETTLE_WHIM: u32 = 60;
/// Overpopulation: a person at crowding level L works only on beats where
/// `beat % CROWDED_WORK_BEAT >= L`, so level 1 works 4 beats in 5.
pub const CROWDED_WORK_BEAT: u64 = 5;
/// Overpopulation: every growth check, each person at crowding level L dies
/// of sickness with chance L in this (scaled by their species' sickness
/// resistance).
pub const SICKNESS_ODDS: u32 = 400;
/// Faith: what divine powers cost. A god starts with some, and its
/// believers' prayers add more every interval.
pub const START_FAITH: u32 = 100;
pub const MAX_FAITH: u32 = 1_000;
pub const FAITH_INTERVAL: u64 = 100;
pub const FAITH_BASE: u32 = 1;
pub const BLESS_FAITH_COST: u32 = 10;
pub const SPAWN_FAITH_COST: u32 = 25;
pub const OMEN_FAITH_COST: u32 = 15;
/// How long a tribe remembers an omen.
pub const OMEN_TICKS: u64 = 3_000;
/// Tiles a blessing reaches in each direction (a 5x5 square).
pub const BLESS_RADIUS: i32 = 2;
/// People within this many tiles of a blessing see it happen.
pub const MIRACLE_SIGHT: i32 = 6;
/// A person who lived through sickness in their settlement takes it to
/// heart with chance 1 in this.
pub const PLAGUE_MARK_ODDS: u32 = 3;

/// What a god wants to do. It reaches the world wrapped in an [`Input`] that
/// says who sent it and for which tick; the world validates it first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Divine creation: a new villager appears at (or near) the tile.
    SpawnVillager { x: i32, y: i32 },
    /// Divine blessing: grass around the tile bursts into berry bushes.
    Bless { x: i32, y: i32 },
    /// A sign over the region at the tile, sent to every tribe that follows
    /// this god. Each tribe heeds it or not, by its devotion; a heeding tribe
    /// tries to settle toward that region. It is a hint, never an order.
    Omen { x: i32, y: i32 },
    /// A dream sent to one person (by villager id): a symbol (see
    /// [`dreams::Symbol`]), a place, and a meaning ([`dreams::Meaning`]).
    /// The person decides whether to believe it, and others whether to go
    /// and see.
    Dream { person: u32, x: i32, y: i32, symbol: u8, meaning: u8 },
    /// The god chooses its creature domain (see [`domain`]); once per god,
    /// and free.
    ChooseDomain { domain: u8 },
    /// A creature of the god's domain appears to one person (by villager
    /// id) and tries to lead them to food at a place. They decide whether
    /// to follow.
    Guide { person: u32, x: i32, y: i32 },
}

/// What a villager is doing. Values are part of the C ABI.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    Idle = 0,
    Walking = 1,
    Gathering = 2,
    Returning = 3,
    /// Resting at the hearth.
    Resting = 4,
    /// Praying at the hearth.
    Praying = 5,
    /// Talking with whoever is at the hearth (their own, or a neighbouring
    /// tribe's when visiting).
    Talking = 6,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Villager {
    pub id: u32,
    pub species: SpeciesId,
    pub tribe: TribeId,
    /// The region whose hearth this villager lives at and brings loads to.
    pub home: RegionId,
    pub x: i32,
    pub y: i32,
    pub activity: Activity,
    /// Why they are walking, or what they will do when they arrive.
    pub task: Task,
    /// What this villager is out to fetch.
    pub job: Resource,
    pub carrying: Option<(Resource, u16)>,
    /// Remaining steps, next step last.
    pub path: Vec<(i32, i32)>,
    /// Progress toward the next step; a step costs [`STEP_COST`].
    pub move_progress: u16,
    pub work_left: u16,
    /// Fixed-point hunger: [`HUNGER_SCALE`] parts per unit.
    pub hunger: u32,
    pub age: u32,
    pub lifespan: u32,
    /// What this person is like: traits and quirks, inherited, rare and
    /// learned. See [`personality`].
    pub personality: Personality,
    /// The ids of their two parents; 0 for founders and people a god made.
    pub parents: [u32; 2],
    /// Needs, 0..=[`ai::NEED_MAX`]: tiredness from work, the wish for
    /// company, and the urge to pray. The utility AI reads them.
    pub fatigue: u16,
    pub loneliness: u16,
    pub pray_urge: u16,
    /// The god this person believes in: usually their tribe's patron, but
    /// people can convert. See [`faith`].
    pub god: PlayerId,
    /// How strongly they believe, 0..=100.
    pub faith: u8,
    /// The creature they are following, if any (see [`domain`]).
    pub guide: Option<Guidance>,
}

/// How a person came into the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    /// One of a tribe's first people.
    Founder,
    /// Made by a god's own hand.
    Godmade(PlayerId),
    /// Born to these two people (indexes into `World::villagers`).
    Child(usize, usize),
}

impl Villager {
    /// The tile this villager is stepping onto next, or its own tile.
    pub fn next_tile(&self) -> (i32, i32) {
        if self.activity == Activity::Walking || self.activity == Activity::Returning {
            self.path.last().copied().unwrap_or((self.x, self.y))
        } else {
            (self.x, self.y)
        }
    }

    /// How far through the current step this villager is, 0..=1000.
    pub fn step_progress_permille(&self) -> u32 {
        if self.next_tile() == (self.x, self.y) {
            0
        } else {
            (self.move_progress as u32 * 1000 / STEP_COST as u32).min(999)
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stockpile {
    pub food: u32,
    pub wood: u32,
    pub stone: u32,
}

impl Stockpile {
    pub(crate) fn add(&mut self, resource: Resource, amount: u32) {
        match resource {
            Resource::Food => self.food += amount,
            Resource::Wood => self.wood += amount,
            Resource::Stone => self.stone += amount,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub births: u32,
    /// Every death, including those from crowding.
    pub deaths: u32,
    pub houses: u32,
    /// Deaths from sickness in overcrowded regions.
    pub crowding_deaths: u32,
    /// People who turned to another god.
    pub conversions: u32,
    /// Settlements that broke away to follow another god.
    pub breakaways: u32,
    /// Times a believer talked to someone of another god about their own.
    pub foreign_talks: u32,
    pub festivals: u32,
    pub raids: u32,
    /// Deaths in raids, on both sides.
    pub raid_deaths: u32,
    /// Dreams checked and found true, or false.
    pub dreams_true: u32,
    pub dreams_false: u32,
    /// Creature guidances that led someone to food, or to nothing.
    pub guides_found: u32,
    pub guides_failed: u32,
}

/// Head counts taken from the villager list: people per tribe and residents
/// per region (by the hearth they live at, not where they stand).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Census {
    /// Indexed by `TribeId`.
    pub tribe_people: Vec<u32>,
    /// Indexed by `RegionId`.
    pub residents: Vec<u32>,
    /// How overpopulated each region is, 0 (fine) to 3 (packed), indexed by
    /// `RegionId`. See [`crowding_level`].
    pub crowding: Vec<u8>,
}

/// The overpopulated modifier's level for a crowding percent (100 = at the
/// species' tolerance): 0 below it, 1 from 100, 2 from 150, 3 from 200 on.
/// There is no cap above that: level 3 only gets worse to live in.
pub fn crowding_level(percent: u32) -> u8 {
    match percent {
        0..=99 => 0,
        100..=149 => 1,
        150..=199 => 2,
        _ => 3,
    }
}

/// The whole simulation state and nothing else: no clock, no input queue.
/// Everything here is deterministic game state that every peer must agree on.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub seed: u64,
    pub tick: u64,
    pub map: Map,
    /// Seat `i` is `PlayerId(i)`. Between 1 and [`MAX_PLAYERS`] gods.
    pub players: Vec<Player>,
    /// Every tribe, indexed by `TribeId`. Tribes are never removed.
    pub tribes: Vec<Tribe>,
    /// The tribe owning each region, indexed by `RegionId`.
    pub region_owner: Vec<Option<TribeId>>,
    pub villagers: Vec<Villager>,
    pub stats: Stats,
    rng: Rng,
    next_villager_id: u32,
}

impl World {
    /// A single-player world: one human god.
    pub fn new(seed: u64, width: u32, height: u32) -> Self {
        Self::from_setup(&GameSetup::single_player(seed, width, height))
    }

    pub fn from_setup(setup: &GameSetup) -> Self {
        let seed = setup.seed;
        let seats = setup.seats();
        let map = Map::generate(seed, setup.width, setup.height);
        let players: Vec<Player> = (0u8..)
            .zip(setup.seats())
            .map(|(i, seat)| Player {
                id: PlayerId(i),
                kind: seat.kind,
                pantheon: None,
                known_gods: 0,
                domain: None,
                faith: START_FAITH,
            })
            .collect();
        let region_count = map.regions.len();
        let starts = tribe::start_regions(&map, players.len());
        let mut world = World {
            seed,
            tick: 0,
            map,
            players,
            tribes: Vec::new(),
            region_owner: vec![None; region_count],
            villagers: Vec::new(),
            stats: Stats::default(),
            rng: Rng::new(seed),
            next_villager_id: 1,
        };
        // One tribe per god, as long as the map has room, of the seat's
        // species, or the species in turn so neighbouring seats differ.
        for (i, region) in starts.into_iter().enumerate() {
            let id = TribeId(i as u32);
            let temperament = Temperament {
                boldness: world.rng.below(MAX_START_BOLDNESS + 1) as u8,
                devotion: (MIN_START_DEVOTION + world.rng.below(DEVOTION_SPREAD + 1)) as u8,
            };
            let hearth = world.map.regions[region.0 as usize].center;
            let culture = personality::roll_culture(&mut world.rng);
            // In the domain opening the tribe believes in no god yet.
            let patron = match setup.opening {
                Opening::Tribes => PlayerId(i as u8),
                Opening::Domains => PlayerId::NONE,
            };
            world.tribes.push(Tribe {
                id,
                patron,
                species: seats[i]
                    .species
                    .filter(|s| (s.0 as usize) < SPECIES.len())
                    .unwrap_or(SpeciesId((i % SPECIES.len()) as u8)),
                settlements: vec![Settlement { region, hearth, founded: 0 }],
                stockpile: Stockpile { food: 30, wood: 0, stone: 0 },
                housing: START_HOUSING,
                temperament,
                culture,
                omen: None,
                stores: decisions::BASE_STORES,
                last_festival: None,
                last_raid: None,
                dream: None,
                image: None,
            });
            world.region_owner[region.0 as usize] = Some(id);
        }
        for t in 0..world.tribes.len() {
            let Some(capital) = world.tribes[t].capital().cloned() else { continue };
            for _ in 0..STARTING_VILLAGERS {
                world.spawn_villager(TribeId(t as u32), capital.region, capital.hearth, Origin::Founder);
            }
        }
        for t in 0..world.tribes.len() {
            world.note_contacts(TribeId(t as u32));
        }
        world.stats.births = 0; // the founders don't count as births
        world
    }

    pub fn population(&self) -> u32 {
        self.villagers.len() as u32
    }

    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.get(id.0 as usize)
    }

    pub fn tribe(&self, id: TribeId) -> Option<&Tribe> {
        self.tribes.get(id.0 as usize)
    }

    /// The tribe that owns a tile's region, if any.
    pub fn owner_at(&self, x: i32, y: i32) -> Option<TribeId> {
        self.map.region_at(x, y).and_then(|r| self.region_owner[r.0 as usize])
    }

    /// The tribes that follow god `player`, in id order.
    pub fn followers(&self, player: PlayerId) -> impl Iterator<Item = &Tribe> + '_ {
        self.tribes.iter().filter(move |t| t.patron == player)
    }

    /// People per tribe and residents per region, counted now.
    pub fn census(&self) -> Census {
        let regions = self.map.regions.len();
        let mut census = Census {
            tribe_people: vec![0; self.tribes.len()],
            residents: vec![0; regions],
            crowding: vec![0; regions],
        };
        for v in &self.villagers {
            census.tribe_people[v.tribe.0 as usize] += 1;
            if let Some(r) = census.residents.get_mut(v.home.0 as usize) {
                *r += 1;
            }
        }
        // Everyone living in a region belongs to the tribe that owns it, so
        // that tribe's species decides how crowded it feels.
        for (i, owner) in self.region_owner.iter().enumerate() {
            if let Some(owner) = owner {
                let species = self.tribes[owner.0 as usize].species;
                let percent = crowding_percent(census.residents[i], self.map.regions[i].land_tiles, species);
                census.crowding[i] = crowding_level(percent);
            }
        }
        census
    }

    /// People living in each region, indexed by `RegionId`: the villagers
    /// whose hearth is there, wherever they happen to be standing. Crowding
    /// (people per land tile of a region) is what the overpopulated
    /// modifier reads.
    pub fn region_populations(&self) -> Vec<u32> {
        self.census().residents
    }

    /// Runs exactly one simulation tick. `inputs` are the inputs scheduled for
    /// this tick, in any order: they are sorted by `(player, seq)` and applied
    /// first. Inputs for another tick, and inputs that break the rules, are
    /// refused and returned, and change nothing.
    pub fn step(&mut self, inputs: &[Input]) -> Vec<Rejection> {
        let mut rejections = Vec::new();
        if !inputs.is_empty() {
            let mut ordered = inputs.to_vec();
            ordered.sort_by_key(Input::order_key);
            for input in ordered {
                let result =
                    if input.tick == self.tick { self.apply(input) } else { Err(RejectReason::TooLate) };
                if let Err(reason) = result {
                    rejections.push(Rejection { input, reason });
                }
            }
        }

        let census = self.census();
        let mut alive = Vec::with_capacity(self.villagers.len());
        let mut dead = Vec::new();
        for mut v in std::mem::take(&mut self.villagers) {
            if self.update_villager(&mut v, &census) {
                alive.push(v);
            } else {
                self.stats.deaths += 1;
                dead.push(v.id);
            }
        }
        self.villagers = alive;
        self.mourn(&mut dead);

        if self.tick % ai::TALK_ROUND == 0 {
            self.conversations();
        }
        if self.tick % BERRY_REGROW_INTERVAL == 0 {
            self.regrow_berries();
        }
        if self.tick % GROWTH_INTERVAL == 0 {
            self.grow_tribes();
        }
        self.tribes_decide();
        if self.tick % FAITH_INTERVAL == 0 {
            self.forget_dreams();
            let census = self.census();
            self.tend_faith(&census);
        }
        self.tick += 1;
        rejections
    }

    /// Checks an input against the rules and applies it, or says why not.
    /// Must not change any state when it returns an error.
    fn apply(&mut self, input: Input) -> Result<(), RejectReason> {
        if self.player(input.player).is_none() {
            return Err(RejectReason::UnknownPlayer);
        }
        match input.command {
            Command::SpawnVillager { x, y } => {
                if !self.map.in_bounds(x, y) {
                    return Err(RejectReason::OutOfBounds);
                }
                let (x, y) = self.map.nearest_walkable(x, y).ok_or(RejectReason::NoLandNearby)?;
                // A god creates people only for its own followers, on land
                // they hold. They join the tribe of that land.
                let region = self.map.region_at(x, y).ok_or(RejectReason::NoLandNearby)?;
                let tribe = self.region_owner[region.0 as usize]
                    .filter(|&t| self.tribes[t.0 as usize].patron == input.player)
                    .ok_or(RejectReason::NotYourLand)?;
                self.spend_faith(input.player, SPAWN_FAITH_COST)?;
                self.spawn_villager(tribe, region, (x, y), Origin::Godmade(input.player));
            }
            Command::Bless { x, y } => {
                if !self.map.in_bounds(x, y) {
                    return Err(RejectReason::OutOfBounds);
                }
                let around = || {
                    (-BLESS_RADIUS..=BLESS_RADIUS)
                        .flat_map(|dy| (-BLESS_RADIUS..=BLESS_RADIUS).map(move |dx| (x + dx, y + dy)))
                };
                let grass: Vec<(i32, i32)> = around()
                    .filter(|&(tx, ty)| self.map.get(tx, ty).is_some_and(|t| t.terrain == Terrain::Grass))
                    .collect();
                if grass.is_empty() {
                    return Err(RejectReason::NothingToBless);
                }
                self.spend_faith(input.player, BLESS_FAITH_COST)?;
                for (tx, ty) in grass {
                    self.map.set_terrain(tx, ty, Terrain::Berries);
                }
                // Whoever sees it may never forget it (the devout surely,
                // the doubting by half), and it moves their faith: up if it
                // was their god, shaken if it was another's.
                for i in 0..self.villagers.len() {
                    let v = &mut self.villagers[i];
                    if (v.x - x).abs() <= MIRACLE_SIGHT && (v.y - y).abs() <= MIRACLE_SIGHT {
                        let odds = 50 + v.personality.get(Trait::Piety) / 2;
                        if self.rng.chance(odds, 100) {
                            v.personality.learn(Quirk::MiracleTouched);
                        }
                        self.witnessed(i, input.player);
                    }
                }
            }
            Command::Omen { x, y } => {
                if !self.map.in_bounds(x, y) {
                    return Err(RejectReason::OutOfBounds);
                }
                let region = self.map.region_at(x, y).ok_or(RejectReason::NoLandNearby)?;
                let god = input.player;
                if !self.followers(god).any(|t| !t.settlements.is_empty()) {
                    return Err(RejectReason::NoFollowers);
                }
                self.spend_faith(god, OMEN_FAITH_COST)?;
                let until = self.tick + OMEN_TICKS;
                // Each tribe heeds by its devotion and by how strongly its
                // people believe in this god (unbelievers count as 0).
                let mut faith_sum = vec![0u32; self.tribes.len()];
                let mut people = vec![0u32; self.tribes.len()];
                for v in &self.villagers {
                    people[v.tribe.0 as usize] += 1;
                    if v.god == god {
                        faith_sum[v.tribe.0 as usize] += v.faith as u32;
                    }
                }
                for tribe in self.tribes.iter_mut().filter(|t| t.patron == god && !t.settlements.is_empty()) {
                    let t = tribe.id.0 as usize;
                    let belief = faith_sum[t] / people[t].max(1);
                    let odds = (tribe.temperament.devotion as u32 + belief) / 2;
                    let heeded = self.rng.chance(odds, 100);
                    tribe.omen = Some(Omen { region, from: god, until, heeded });
                }
            }
            Command::Dream { person, x, y, symbol, meaning } => {
                if !self.map.in_bounds(x, y) {
                    return Err(RejectReason::OutOfBounds);
                }
                let (Some(symbol), Some(meaning)) =
                    (dreams::Symbol::from_u8(symbol), dreams::Meaning::from_u8(meaning))
                else {
                    return Err(RejectReason::UnknownDream);
                };
                let domain = self.players[input.player.0 as usize].domain.and_then(|d| d.get());
                if domain.is_some_and(|d| !d.has_symbol(symbol)) {
                    return Err(RejectReason::NotYourCreature);
                }
                if self.map.region_at(x, y).is_none() {
                    return Err(RejectReason::NoLandNearby);
                }
                let dreamer =
                    self.villagers.iter().position(|v| v.id == person).ok_or(RejectReason::NoSuchPerson)?;
                self.spend_faith(input.player, dreams::DREAM_FAITH_COST)?;
                let dream = dreams::Dream {
                    from: input.player,
                    dreamer: person,
                    symbol,
                    place: (x, y),
                    meaning,
                    tick: self.tick,
                    outcome: dreams::Outcome::Pending,
                };
                self.send_dream(input.player, dreamer, dream);
            }
            Command::ChooseDomain { domain } => {
                let god = &mut self.players[input.player.0 as usize];
                if god.domain.is_some() || DomainId(domain).get().is_none() {
                    return Err(RejectReason::DomainNotAllowed);
                }
                god.domain = Some(DomainId(domain));
            }
            Command::Guide { person, x, y } => {
                if !self.map.in_bounds(x, y) {
                    return Err(RejectReason::OutOfBounds);
                }
                let id = self.players[input.player.0 as usize].domain.ok_or(RejectReason::NoDomain)?;
                let domain = id.get().ok_or(RejectReason::NoDomain)?;
                let i =
                    self.villagers.iter().position(|v| v.id == person).ok_or(RejectReason::NoSuchPerson)?;
                let v = &self.villagers[i];
                if (v.x - x).abs() > domain.reach || (v.y - y).abs() > domain.reach {
                    return Err(RejectReason::TooFar);
                }
                if self.map.region_at(x, y).is_none() {
                    return Err(RejectReason::NoLandNearby);
                }
                self.spend_faith(input.player, domain.guide_cost)?;
                self.guide(i, Guidance { god: input.player, domain: id, place: (x, y) });
            }
        }
        Ok(())
    }

    /// Pays for a divine power, or refuses it with nothing spent.
    fn spend_faith(&mut self, player: PlayerId, cost: u32) -> Result<(), RejectReason> {
        let god = &mut self.players[player.0 as usize];
        god.faith = god.faith.checked_sub(cost).ok_or(RejectReason::NotEnoughFaith)?;
        Ok(())
    }

    pub(crate) fn spawn_villager(
        &mut self,
        tribe: TribeId,
        home: RegionId,
        (x, y): (i32, i32),
        origin: Origin,
    ) {
        let id = self.next_villager_id;
        self.next_villager_id += 1;
        // A child is its parents' species; anyone else, the tribe's.
        let species = match origin {
            Origin::Child(a, _) => self.villagers[a].species,
            _ => self.tribes[tribe.0 as usize].species,
        };
        let life = species.traits().life;
        let mut lifespan = life.min_lifespan + self.rng.below(life.lifespan_spread);
        let patron = self.tribes[tribe.0 as usize].patron;
        let culture = self.tribes[tribe.0 as usize].culture;
        // People of a tribe with no god, and children raised by
        // unbelievers, believe in nothing (faith 0) until a god wins them.
        let (personality, parents, god, faith) = match origin {
            Origin::Founder => {
                let p = Personality::roll(&culture, &mut self.rng);
                let roll = self.rng.below(21);
                let faith =
                    if patron.is_god() { faith::starting_faith(p.get(Trait::Piety), roll) } else { 0 };
                (p, [0, 0], patron, faith)
            }
            Origin::Godmade(maker) => {
                let mut p = Personality::roll(&culture, &mut self.rng);
                p.learn(Quirk::Godmade);
                (p, [0, 0], maker, 80)
            }
            Origin::Child(a, b) => {
                let (pa, pb) = (&self.villagers[a], &self.villagers[b]);
                let ids = [pa.id, pb.id];
                // Children are raised in the faith of the more devout parent.
                let god = if pa.faith >= pb.faith { pa.god } else { pb.god };
                let raised = (pa.faith as u32 + pb.faith as u32) / 4;
                let p = Personality::inherit(&pa.personality, &pb.personality, &culture, &mut self.rng);
                let faith =
                    if god.is_god() { faith::starting_faith(p.get(Trait::Piety), raised / 2) } else { 0 };
                (p, ids, god, faith)
            }
        };
        if personality.has(Quirk::LongLived) {
            lifespan += lifespan / 4;
        }
        self.villagers.push(Villager {
            id,
            species,
            tribe,
            home,
            x,
            y,
            activity: Activity::Idle,
            task: Task::Gather,
            job: Resource::Food,
            carrying: None,
            path: Vec::new(),
            move_progress: 0,
            work_left: 0,
            hunger: self.rng.below(EAT_AT_HUNGER as u32) * HUNGER_SCALE,
            age: 0,
            lifespan,
            personality,
            parents,
            fatigue: 0,
            loneliness: 0,
            pray_urge: 0,
            god,
            faith,
            guide: None,
        });
        self.stats.births += 1;
    }

    /// The hearth a villager brings its loads to: its home settlement's, or
    /// the tribe's capital if that settlement is gone.
    fn hearth_of(&self, v: &Villager) -> Option<(i32, i32)> {
        let tribe = &self.tribes[v.tribe.0 as usize];
        tribe.settlement(v.home).or(tribe.capital()).map(|s| s.hearth)
    }

    /// Advances one villager by one tick. Returns false if it died.
    fn update_villager(&mut self, v: &mut Villager, census: &Census) -> bool {
        // Overpopulation: crowded people go hungry sooner and work slower.
        let crowding = census.crowding.get(v.home.0 as usize).copied().unwrap_or(0) as u64;
        let beat = self.tick.wrapping_add(v.id as u64);
        let body = v.species.traits().body;
        v.age += 1;
        v.hunger = v.hunger.saturating_add(body.metabolism);
        if crowding > 0 && beat % (4 - crowding) == 0 {
            v.hunger = v.hunger.saturating_add(body.metabolism);
        }
        let stockpile = &mut self.tribes[v.tribe.0 as usize].stockpile;
        if v.hunger >= EAT_AT_HUNGER as u32 * HUNGER_SCALE && stockpile.food > 0 {
            stockpile.food -= 1;
            v.hunger = 0;
        }
        // Scarred by famine three quarters of the way to starving.
        let starve_at = pct(STARVE_AT_HUNGER as u32, body.starve_at) * HUNGER_SCALE;
        if v.hunger >= starve_at / 4 * 3 {
            v.personality.learn(Quirk::FamineScarred);
        }
        if v.hunger >= starve_at || v.age >= v.lifespan {
            return false;
        }

        self.grow_needs(v);
        match v.activity {
            Activity::Idle => self.think(v, census),
            Activity::Resting | Activity::Praying | Activity::Talking => self.keep_busy(v),
            Activity::Walking | Activity::Returning => {
                v.move_progress = v.move_progress.saturating_add(body.speed.min(STEP_COST as u32) as u16);
                if v.move_progress >= STEP_COST {
                    if let Some((nx, ny)) = v.path.pop() {
                        v.x = nx;
                        v.y = ny;
                        v.move_progress -= STEP_COST;
                    } else {
                        v.move_progress = 0;
                    }
                    if v.path.is_empty() {
                        self.arrive(v);
                    }
                }
            }
            Activity::Gathering => {
                // The weary work every other beat.
                let weary = v.fatigue >= ai::WEARY_AT && beat % 2 == 1;
                if beat % CROWDED_WORK_BEAT >= crowding && !weary {
                    v.work_left = v.work_left.saturating_sub(1);
                }
                if v.work_left == 0 {
                    self.finish_gathering(v);
                }
            }
        }
        true
    }

    fn arrive(&mut self, v: &mut Villager) {
        match v.activity {
            Activity::Walking if v.task == Task::Gather => {
                v.activity = Activity::Gathering;
                let r = self.map.get(v.x, v.y).and_then(|t| t.terrain.resource()).unwrap_or(v.job);
                v.work_left = gather_ticks(&v.personality, v.species, r);
            }
            Activity::Walking => self.arrive_for(v),
            Activity::Returning => {
                if let Some((resource, amount)) = v.carrying.take() {
                    self.tribes[v.tribe.0 as usize].stockpile.add(resource, amount as u32);
                }
                v.activity = Activity::Idle;
            }
            _ => {}
        }
    }

    fn finish_gathering(&mut self, v: &mut Villager) {
        // Land another tribe settled while this one worked is theirs now.
        if self.owner_at(v.x, v.y).is_some_and(|owner| owner != v.tribe) {
            v.activity = Activity::Idle;
            return;
        }
        let taken = match self.map.get_mut(v.x, v.y) {
            Some(tile) if tile.amount > 0 => {
                let resource = tile.terrain.resource();
                let load = pct(CARRY_CAPACITY as u32, v.species.traits().body.carry).max(1) as u16;
                let n = tile.amount.min(load);
                tile.amount -= n;
                let depleted = tile.amount == 0;
                resource.map(|r| (r, n, depleted, tile.terrain))
            }
            _ => None,
        };
        let Some((resource, n, depleted, terrain)) = taken else {
            v.activity = Activity::Idle; // someone else emptied it first
            return;
        };
        // Felled forests and quarried hills become grass. Berry bushes stay
        // and regrow.
        if depleted && terrain != Terrain::Berries {
            self.map.set_terrain(v.x, v.y, Terrain::Grass);
        }
        v.carrying = Some((resource, n));
        let path =
            self.hearth_of(v).and_then(|home| self.map.find_path((v.x, v.y), |x, y, _| (x, y) == home));
        match path {
            Some(path) => {
                v.path = path;
                v.activity = Activity::Returning;
                v.move_progress = 0;
            }
            None => v.activity = Activity::Idle, // stranded; drop the load
        }
        if v.path.is_empty() && v.activity == Activity::Returning {
            self.arrive(v); // gathered right at home
        }
    }

    fn regrow_berries(&mut self) {
        for tile in &mut self.map.tiles {
            if tile.terrain == Terrain::Berries && tile.amount < map::BERRY_FOOD {
                tile.amount += 1;
            }
        }
    }

    /// Each tribe, in id order, builds a house when it is short of room and
    /// raises a child when it has room and food to spare. The child is born
    /// at the tribe's least crowded settlement.
    fn grow_tribes(&mut self) {
        self.crowding_sickness();
        let census = self.census();
        for t in 0..self.tribes.len() {
            let population = census.tribe_people[t];
            let tribe = &mut self.tribes[t];
            if population + 2 >= tribe.housing {
                if let Some((wood, stone)) = house_cost(tribe.stockpile) {
                    tribe.stockpile.wood -= wood;
                    tribe.stockpile.stone -= stone;
                    tribe.housing += tribe.species.traits().body.per_house;
                    self.stats.houses += 1;
                }
            }
            let Some(home) = self.roomiest_settlement(TribeId(t as u32), &census) else { continue };
            let tribe = &mut self.tribes[t];
            // A child in a crowded place costs more to raise.
            let crowding = census.crowding[home.region.0 as usize] as u32;
            let life = tribe.species.traits().life;
            let cost = life.birth_food_cost * (1 + crowding);
            let reserve = population * 2;
            // It takes two: a tribe of one has no children.
            if population >= 2 && population < tribe.housing && tribe.stockpile.food >= cost + reserve {
                // Less fertile peoples don't conceive every time they could.
                if life.fertility < 100 && !self.rng.chance(life.fertility, 100) {
                    continue;
                }
                let Some((a, b)) = self.choose_parents(TribeId(t as u32), home.region) else { continue };
                self.tribes[t].stockpile.food -= cost;
                self.spawn_villager(TribeId(t as u32), home.region, home.hearth, Origin::Child(a, b));
                // Fertility above 100: the rest is the chance of twins, if
                // there is still food and room for a second child.
                let tribe = &self.tribes[t];
                if life.fertility > 100
                    && population + 1 < tribe.housing
                    && tribe.stockpile.food >= cost + reserve
                    && self.rng.chance(life.fertility - 100, 100)
                {
                    self.tribes[t].stockpile.food -= cost;
                    self.spawn_villager(TribeId(t as u32), home.region, home.hearth, Origin::Child(a, b));
                }
            }
        }
    }

    /// Two parents for a child born at `region`: adults living there if
    /// there are two, else any two of the tribe, picked at random.
    fn choose_parents(&mut self, tribe: TribeId, region: RegionId) -> Option<(usize, usize)> {
        let adult = |v: &Villager| v.age >= v.species.traits().life.adult_age;
        let mut pool: Vec<usize> = (0..self.villagers.len())
            .filter(|&i| {
                let v = &self.villagers[i];
                v.tribe == tribe && v.home == region && adult(v)
            })
            .collect();
        if pool.len() < 2 {
            pool = (0..self.villagers.len()).filter(|&i| self.villagers[i].tribe == tribe).collect();
        }
        if pool.len() < 2 {
            return None;
        }
        // Only two people of the same species have a child together.
        let a = pool[self.rng.below(pool.len() as u32) as usize];
        let species = self.villagers[a].species;
        let mates: Vec<usize> =
            pool.into_iter().filter(|&i| i != a && self.villagers[i].species == species).collect();
        if mates.is_empty() {
            return None;
        }
        let b = mates[self.rng.below(mates.len() as u32) as usize];
        Some((a, b))
    }

    /// Children of the people who died (ids in `dead`) mourn them.
    fn mourn(&mut self, dead: &mut Vec<u32>) {
        if dead.is_empty() {
            return;
        }
        dead.sort_unstable();
        for v in &mut self.villagers {
            if v.parents.iter().any(|p| *p != 0 && dead.binary_search(p).is_ok()) {
                v.personality.learn(Quirk::Bereaved);
            }
        }
        dead.clear();
    }

    /// Sickness spreads where people are packed: each person living in a
    /// region at crowding level L falls sick and dies with chance
    /// L in [`SICKNESS_ODDS`], scaled by their species' resistance.
    fn crowding_sickness(&mut self) {
        let census = self.census();
        if census.crowding.iter().all(|&c| c == 0) {
            return;
        }
        let mut dead = Vec::new();
        let mut struck = vec![false; census.crowding.len()];
        let rng = &mut self.rng;
        self.villagers.retain(|v| {
            let level = census.crowding.get(v.home.0 as usize).copied().unwrap_or(0) as u32;
            let odds = pct(SICKNESS_ODDS, v.species.traits().body.sickness_resist).max(1);
            let sick = level > 0 && rng.chance(level, odds);
            if sick {
                dead.push(v.id);
                struck[v.home.0 as usize] = true;
            }
            !sick
        });
        if dead.is_empty() {
            return;
        }
        // Those who saw their neighbours die of it may take it to heart.
        for v in &mut self.villagers {
            if struck[v.home.0 as usize] && self.rng.chance(1, PLAGUE_MARK_ODDS) {
                v.personality.learn(Quirk::PlagueSurvivor);
            }
        }
        let n = dead.len() as u32;
        self.stats.deaths += n;
        self.stats.crowding_deaths += n;
        self.mourn(&mut dead);
    }

    /// The tribe's settlement with the fewest residents per land tile; the
    /// earliest founded wins a tie.
    fn roomiest_settlement(&self, tribe: TribeId, census: &Census) -> Option<Settlement> {
        let tribe = &self.tribes[tribe.0 as usize];
        tribe
            .settlements
            .iter()
            .enumerate()
            .min_by_key(|&(i, s)| {
                let land = self.map.regions[s.region.0 as usize].land_tiles.max(1) as u64;
                (census.residents[s.region.0 as usize] as u64 * 10_000 / land, i)
            })
            .map(|(_, s)| s.clone())
    }

    /// A 64-bit fingerprint of the whole simulation state. Two peers with the
    /// same hash at the same tick are in sync; a mismatch is a desync.
    pub fn state_hash(&self) -> u64 {
        let mut h = Fnv::new();
        h.u64(self.seed);
        h.u64(self.tick);
        h.u64(self.rng.fingerprint());
        h.u32(self.next_villager_id);
        h.u32(self.players.len() as u32);
        for p in &self.players {
            h.u32(p.id.0 as u32);
            h.u32(p.kind as u32);
            h.u32(p.pantheon.map_or(0, |id| id.0 as u32 + 1));
            h.u32(p.known_gods);
            h.u32(p.faith);
            h.u32(p.domain.map_or(0, |d| d.0 as u32 + 1));
        }
        for t in &self.map.tiles {
            h.u32(t.terrain as u32);
            h.u32(t.amount as u32);
        }
        h.u32(self.map.islands.len() as u32);
        for island in &self.map.islands {
            h.u32(island.land_tiles);
            h.u32(island.center.0 as u32);
            h.u32(island.center.1 as u32);
        }
        h.u32(self.map.regions.len() as u32);
        for r in &self.map.tile_region {
            h.u32(r.0);
        }
        for owner in &self.region_owner {
            h.u32(owner.unwrap_or(TribeId::NONE).0);
        }
        for v in &self.villagers {
            h.u32(v.id);
            h.u32(v.species.0 as u32);
            h.u32(v.tribe.0);
            h.u32(v.home.0);
            h.u32(v.x as u32);
            h.u32(v.y as u32);
            h.u32(v.activity as u32);
            h.u32(v.job as u32);
            h.u32(v.carrying.map_or(0, |(r, n)| (r as u32 + 1) << 16 | n as u32));
            h.u32(v.path.len() as u32);
            h.u32(v.move_progress as u32);
            h.u32(v.work_left as u32);
            h.u32(v.hunger);
            match v.guide {
                Some(g) => {
                    h.u32(g.god.0 as u32 + 1);
                    h.u32(g.domain.0 as u32);
                    h.u32(g.place.0 as u32);
                    h.u32(g.place.1 as u32);
                }
                None => h.u32(0),
            }
            h.u32(v.age);
            h.u32(v.lifespan);
            for (t, n) in v.personality.traits.into_iter().zip(v.personality.nature) {
                h.u32(t as u32);
                h.u32(n as u32);
            }
            h.u32(v.personality.quirks);
            h.u32(v.parents[0]);
            h.u32(v.parents[1]);
            h.u32(v.task as u32);
            h.u32(v.fatigue as u32);
            h.u32(v.loneliness as u32);
            h.u32(v.pray_urge as u32);
            h.u32(v.god.0 as u32);
            h.u32(v.faith as u32);
        }
        h.u32(self.tribes.len() as u32);
        for tribe in &self.tribes {
            h.u32(tribe.id.0);
            h.u32(tribe.patron.0 as u32);
            h.u32(tribe.species.0 as u32);
            h.u32(tribe.settlements.len() as u32);
            for s in &tribe.settlements {
                h.u32(s.region.0);
                h.u32(s.hearth.0 as u32);
                h.u32(s.hearth.1 as u32);
                h.u64(s.founded);
            }
            h.u32(tribe.stockpile.food);
            h.u32(tribe.stockpile.wood);
            h.u32(tribe.stockpile.stone);
            h.u32(tribe.housing);
            h.u32(tribe.temperament.boldness as u32);
            h.u32(tribe.temperament.devotion as u32);
            for l in tribe.culture {
                h.u32(l.mean as u32);
                h.u32(l.spread as u32);
            }
            match tribe.omen {
                None => h.u32(0),
                Some(o) => {
                    h.u32(1 + o.heeded as u32);
                    h.u32(o.region.0);
                    h.u32(o.from.0 as u32);
                    h.u64(o.until);
                }
            }
            h.u32(tribe.stores);
            h.u32(tribe.image.map_or(0, |s| s as u32 + 1));
            match tribe.dream {
                None => h.u32(0),
                Some(d) => {
                    h.u32(1 + d.outcome as u32);
                    h.u32(d.from.0 as u32);
                    h.u32(d.dreamer);
                    h.u32(d.symbol as u32);
                    h.u32(d.place.0 as u32);
                    h.u32(d.place.1 as u32);
                    h.u32(d.meaning as u32);
                    h.u64(d.tick);
                }
            }
            h.u64(tribe.last_festival.unwrap_or(u64::MAX));
            match tribe.last_raid {
                None => h.u32(0),
                Some(r) => {
                    h.u32(1 + r.won as u32);
                    h.u32(r.target.0);
                    h.u32(r.region.0);
                    h.u64(r.tick);
                    h.u32(r.raiders);
                    h.u32(r.defenders);
                    h.u32(r.loot);
                    h.u32(r.raiders_lost);
                    h.u32(r.defenders_lost);
                }
            }
        }
        h.u32(self.stats.births);
        h.u32(self.stats.deaths);
        h.u32(self.stats.houses);
        h.u32(self.stats.crowding_deaths);
        h.u32(self.stats.conversions);
        h.u32(self.stats.breakaways);
        h.u32(self.stats.foreign_talks);
        h.u32(self.stats.festivals);
        h.u32(self.stats.raids);
        h.u32(self.stats.raid_deaths);
        h.u32(self.stats.dreams_true);
        h.u32(self.stats.dreams_false);
        h.u32(self.stats.guides_found);
        h.u32(self.stats.guides_failed);
        h.0
    }
}

/// How long a person works a tile for `r`: [`GATHER_TICKS`] at gathering
/// speed 100 and
/// middling diligence (50), from half that for the most diligent to half
/// again for the laziest, a third less for the tireless, and divided by
/// their species' gathering speed for that resource.
pub fn gather_ticks(p: &Personality, species: SpeciesId, r: Resource) -> u16 {
    let speed = species.traits().work.gather[r as usize].max(1);
    let mut ticks = GATHER_TICKS as u32 * (150 - p.get(Trait::Diligence)) / speed;
    if p.has(Quirk::Tireless) {
        ticks = ticks * 2 / 3;
    }
    ticks.max(1) as u16
}

/// What the tribe's next house costs in (wood, stone), if it can afford
/// one: wood and stone, or all timber, or all stone, whichever it has.
pub fn house_cost(s: Stockpile) -> Option<(u32, u32)> {
    [(HOUSE_WOOD_COST, HOUSE_STONE_COST), (TIMBER_HOUSE_WOOD, 0), (0, STONE_HOUSE_STONE)]
        .into_iter()
        .find(|&(wood, stone)| s.wood >= wood && s.stone >= stone)
}

/// FNV-1a, 64-bit.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Fnv(0xCBF2_9CE4_8422_2325)
    }
    fn u32(&mut self, v: u32) {
        for b in v.to_le_bytes() {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x0100_0000_01B3);
        }
    }
    fn u64(&mut self, v: u64) {
        self.u32(v as u32);
        self.u32((v >> 32) as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P0: PlayerId = PlayerId(0);

    fn run(world: &mut World, ticks: u32) {
        for _ in 0..ticks {
            world.step(&[]);
        }
    }

    fn input(world: &World, player: PlayerId, seq: u32, command: Command) -> Input {
        Input { tick: world.tick, player, seq, command }
    }

    #[test]
    fn same_seed_same_history() {
        let mut a = World::new(2024, 64, 64);
        let mut b = World::new(2024, 64, 64);
        for _ in 0..50 {
            run(&mut a, 100);
            run(&mut b, 100);
            assert_eq!(a.state_hash(), b.state_hash(), "desync at tick {}", a.tick);
        }
    }

    #[test]
    fn same_inputs_same_history() {
        let mut a = World::new(7, 64, 64);
        let mut b = World::new(7, 64, 64);
        for w in [&mut a, &mut b] {
            run(w, 200);
            let inputs = [
                input(w, P0, 0, Command::SpawnVillager { x: 10, y: 10 }),
                input(w, P0, 1, Command::Bless { x: 32, y: 32 }),
            ];
            w.step(&inputs);
            run(w, 2000);
        }
        assert_eq!(a.state_hash(), b.state_hash());
    }

    #[test]
    fn input_arrival_order_does_not_matter() {
        let setup = GameSetup::with_ai_gods(9, 64, 64, 3);
        let mut a = World::from_setup(&setup);
        let mut b = World::from_setup(&setup);
        let (hx, hy) = a.tribes[0].capital().unwrap().hearth;
        let inputs = [
            input(&a, PlayerId(2), 0, Command::Bless { x: hx + 4, y: hy }),
            input(&a, P0, 1, Command::SpawnVillager { x: hx, y: hy }),
            input(&a, P0, 0, Command::Bless { x: hx - 4, y: hy }),
            input(&a, PlayerId(1), 0, Command::Bless { x: hx, y: hy + 4 }),
        ];
        let mut reversed = inputs;
        reversed.reverse();
        a.step(&inputs);
        b.step(&reversed);
        run(&mut a, 500);
        run(&mut b, 500);
        assert_eq!(a.state_hash(), b.state_hash());
    }

    #[test]
    fn up_to_32_gods_with_empty_pantheons() {
        let w = World::from_setup(&GameSetup::with_ai_gods(1, 32, 32, 100));
        assert_eq!(w.players.len(), MAX_PLAYERS);
        assert_eq!(w.players[0].kind, PlayerKind::Human);
        assert!(w.players[1..].iter().all(|p| p.kind == PlayerKind::Ai));
        assert!(w.players.iter().enumerate().all(|(i, p)| p.id == PlayerId(i as u8)));
        assert!(w.players.iter().all(|p| p.pantheon.is_none()));

        let empty = GameSetup { players: Vec::new(), ..GameSetup::single_player(1, 32, 32) };
        assert_eq!(World::from_setup(&empty).players.len(), 1);
    }

    #[test]
    fn villagers_gather_and_multiply() {
        let mut w = World::new(12345, 64, 64);
        let start = w.population();
        run(&mut w, 3000);
        assert!(w.population() > start, "population {} did not grow from {}", w.population(), start);
        assert!(w.stats.births > 0);
        let s = w.tribes[0].stockpile;
        assert!(s.wood + s.stone + w.stats.houses > 0, "nobody gathered wood or stone");
    }

    #[test]
    fn many_seeds_stay_alive() {
        for seed in 0..20 {
            let mut w = World::new(seed, 64, 64);
            run(&mut w, 3000);
            assert!(w.population() > 0, "seed {seed} died out");
        }
    }

    #[test]
    fn spawn_command_adds_a_villager() {
        let mut w = World::new(3, 64, 64);
        let before = w.population();
        let (hx, hy) = w.tribes[0].capital().unwrap().hearth;
        let rejected = w.step(&[input(&w, P0, 0, Command::SpawnVillager { x: hx, y: hy })]);
        assert!(rejected.is_empty());
        assert!(w.population() > before);
    }

    #[test]
    fn bless_turns_grass_into_berries() {
        let mut w = World::new(3, 64, 64);
        let (hx, hy) = w.tribes[0].capital().unwrap().hearth;
        w.map.set_terrain(hx + 1, hy, Terrain::Grass);
        let rev = w.map.revision;
        let rejected = w.step(&[input(&w, P0, 0, Command::Bless { x: hx, y: hy })]);
        assert!(rejected.is_empty());
        assert_eq!(w.map.get(hx + 1, hy).unwrap().terrain, Terrain::Berries);
        assert_ne!(w.map.revision, rev);
    }

    #[test]
    fn invalid_inputs_are_rejected_and_change_nothing() {
        let setup = GameSetup::with_ai_gods(5, 32, 32, 1);
        let mut w = World::from_setup(&setup);
        let mut control = World::from_setup(&setup);
        let (hx, hy) = w.tribes[0].capital().unwrap().hearth;
        let tick = w.tick;
        let cases = [
            (PlayerId(7), Command::Bless { x: hx, y: hy }, RejectReason::UnknownPlayer),
            (P0, Command::Bless { x: i32::MAX, y: i32::MIN }, RejectReason::OutOfBounds),
            (P0, Command::SpawnVillager { x: -1, y: 0 }, RejectReason::OutOfBounds),
            (PlayerId(1), Command::SpawnVillager { x: hx, y: hy }, RejectReason::NotYourLand),
        ];
        let inputs: Vec<Input> = (0u32..)
            .zip(cases)
            .map(|(seq, (player, command, _))| Input { tick, player, seq, command })
            .collect();
        let rejected = w.step(&inputs);
        let reasons: Vec<RejectReason> = rejected.iter().map(|r| r.reason).collect();
        let mut expected: Vec<(PlayerId, u32, RejectReason)> =
            (0u32..).zip(cases).map(|(seq, (p, _, reason))| (p, seq, reason)).collect();
        expected.sort_by_key(|&(p, seq, _)| (p, seq));
        assert_eq!(reasons, expected.iter().map(|e| e.2).collect::<Vec<_>>());

        // A late input is refused too.
        let late = Input { tick, player: P0, seq: 9, command: Command::Bless { x: hx, y: hy } };
        assert_eq!(w.step(&[late])[0].reason, RejectReason::TooLate);

        run(&mut control, 2);
        assert_eq!(w.state_hash(), control.state_hash());
    }

    #[test]
    fn a_seat_can_choose_its_species() {
        let mut setup = GameSetup::with_ai_gods(21, 96, 96, 2);
        setup.players[0].species = Some(SpeciesId::MIRETHI);
        setup.players[2].species = Some(SpeciesId(200)); // unknown: in turn
        let w = World::from_setup(&setup);
        assert_eq!(w.tribes[0].species, SpeciesId::MIRETHI);
        assert_eq!(w.tribes[1].species, SpeciesId(1));
        assert_eq!(w.tribes[2].species, SpeciesId(2));
        assert!(w
            .villagers
            .iter()
            .filter(|v| v.tribe == TribeId(0))
            .all(|v| v.species == SpeciesId::MIRETHI));
    }

    #[test]
    fn each_god_starts_with_its_own_tribe() {
        let w = World::from_setup(&GameSetup::with_ai_gods(21, 96, 96, 3));
        assert_eq!(w.tribes.len(), 4);
        for (i, t) in w.tribes.iter().enumerate() {
            assert_eq!(t.id, TribeId(i as u32));
            assert_eq!(t.patron, PlayerId(i as u8));
            assert_eq!(t.species, SpeciesId(i as u8));
            let capital = t.capital().unwrap();
            assert_eq!(w.region_owner[capital.region.0 as usize], Some(t.id));
            assert_eq!(w.map.region_at(capital.hearth.0, capital.hearth.1), Some(capital.region));
            assert_eq!(w.census().tribe_people[i], STARTING_VILLAGERS);
        }
        assert_eq!(w.region_owner.iter().filter(|o| o.is_some()).count(), 4);
        assert!(w.villagers.iter().all(|v| v.species == w.tribes[v.tribe.0 as usize].species));
    }

    #[test]
    fn people_keep_off_other_tribes_land() {
        for seed in [2, 21, 99] {
            let mut w = World::from_setup(&GameSetup::with_ai_gods(seed, 64, 64, 3));
            for _ in 0..40 {
                run(&mut w, 100);
                for v in &w.villagers {
                    if v.activity == Activity::Gathering {
                        // Land settled by another tribe while this one
                        // walked out to it is given up, not worked.
                        let owner = w.owner_at(v.x, v.y);
                        let region = w.map.region_at(v.x, v.y).unwrap();
                        let just_settled = owner
                            .and_then(|o| w.tribes[o.0 as usize].settlement(region))
                            .is_some_and(|s| s.founded + 600 > w.tick);
                        assert!(
                            owner.is_none() || owner == Some(v.tribe) || just_settled,
                            "seed {seed}: villager {} poaching",
                            v.id
                        );
                    }
                    assert!(w.tribes[v.tribe.0 as usize].owns(v.home));
                }
            }
        }
    }

    #[test]
    fn gods_create_people_only_for_their_followers() {
        let mut w = World::from_setup(&GameSetup::with_ai_gods(8, 64, 64, 1));
        let theirs = w.tribes[1].capital().unwrap().hearth;
        let rejected = w.step(&[
            input(&w, P0, 0, Command::SpawnVillager { x: theirs.0, y: theirs.1 }),
            input(&w, PlayerId(1), 0, Command::SpawnVillager { x: theirs.0, y: theirs.1 }),
        ]);
        assert_eq!(rejected.len(), 1);
        assert_eq!((rejected[0].input.player, rejected[0].reason), (P0, RejectReason::NotYourLand));
        assert_eq!(w.census().tribe_people[1], STARTING_VILLAGERS + 1);
        assert!(w.villagers.iter().filter(|v| v.tribe == TribeId(1)).all(|v| v.species == SpeciesId::SAURAN));
    }

    #[test]
    fn tribes_settle_new_land_on_their_own() {
        for seed in [1, 7, 99] {
            let mut w = World::from_setup(&GameSetup::with_ai_gods(seed, 96, 96, 3));
            run(&mut w, 8000);
            let grown = w.tribes.iter().filter(|t| t.settlements.len() > 1).count();
            assert!(grown >= 2, "seed {seed}: only {grown} tribes settled new land");
            // Ownership and settlements agree, one owner per region.
            for t in &w.tribes {
                for s in &t.settlements {
                    assert_eq!(w.region_owner[s.region.0 as usize], Some(t.id));
                }
            }
            let owned: usize = w.tribes.iter().map(|t| t.settlements.len()).sum();
            assert_eq!(owned, w.region_owner.iter().filter(|o| o.is_some()).count());
        }
    }

    #[test]
    fn a_heeded_omen_draws_a_tribe_toward_it() {
        let mut w = World::from_setup(&GameSetup::with_ai_gods(4, 96, 96, 1));
        w.tribes[0].temperament.devotion = 100;
        w.tribes[0].stockpile.food = 500;
        let capital = w.tribes[0].capital().unwrap().region;
        let target = *w.map.regions[capital.0 as usize]
            .neighbours
            .iter()
            .find(|r| w.region_owner[r.0 as usize].is_none())
            .expect("a free neighbour");
        let (x, y) = w.map.regions[target.0 as usize].center;
        assert!(w.step(&[input(&w, P0, 0, Command::Omen { x, y })]).is_empty());
        assert!(w.tribes[0].omen.unwrap().heeded);
        run(&mut w, TRIBE_THINK_INTERVAL as u32);
        assert_eq!(w.region_owner[target.0 as usize], Some(TribeId(0)));
        assert!(w.villagers.iter().any(|v| v.home == target));
        run(&mut w, TRIBE_THINK_INTERVAL as u32);
        assert!(w.tribes[0].omen.is_none(), "a fulfilled omen is forgotten");
    }

    #[test]
    fn omens_need_land_and_followers() {
        let mut w = World::from_setup(&GameSetup::with_ai_gods(4, 64, 64, 40));
        let ghost = PlayerId(w.players.len() as u8 - 1);
        assert!(w.followers(ghost).next().is_none(), "more gods than regions");
        let (x, y) = w.tribes[0].capital().unwrap().hearth;
        let rejected = w.step(&[
            input(&w, P0, 0, Command::Omen { x: 0, y: 0 }),
            input(&w, ghost, 0, Command::Omen { x, y }),
        ]);
        let reasons: Vec<_> = rejected.iter().map(|r| r.reason).collect();
        assert_eq!(reasons, [RejectReason::NoLandNearby, RejectReason::NoFollowers]);
    }

    #[test]
    fn gods_meet_through_their_believers() {
        let mut w = World::from_setup(&GameSetup::with_ai_gods(1, 96, 96, 3));
        assert!(w.players.iter().all(|p| p.known_gods == 0), "tribes start apart");
        run(&mut w, 20_000);
        for p in &w.players {
            assert!(!p.knows(p.id));
            for q in &w.players {
                assert_eq!(p.knows(q.id), q.knows(p.id), "meeting is mutual");
            }
        }
        assert!(w.players.iter().any(|p| p.known_gods != 0), "nobody met in 20,000 ticks");
    }

    #[test]
    fn powers_cost_faith_and_prayers_refill_it() {
        let mut w = World::new(3, 64, 64);
        let (hx, hy) = w.tribes[0].capital().unwrap().hearth;
        assert_eq!(w.players[0].faith, START_FAITH);
        assert!(w.step(&[input(&w, P0, 0, Command::SpawnVillager { x: hx, y: hy })]).is_empty());
        // Tick 0 also paid the god by its believers' faith.
        let belief: u32 = w.villagers.iter().filter(|v| v.god == P0).map(|v| v.faith as u32).sum();
        let after_spawn = START_FAITH - SPAWN_FAITH_COST + FAITH_BASE + belief / faith::FAITH_PER_POINT;
        assert_eq!(w.players[0].faith, after_spawn);

        // Too little faith: refused, nothing spent, nothing changed.
        w.players[0].faith = OMEN_FAITH_COST - 1;
        let mut control = w.clone();
        let rejected = w.step(&[input(&w, P0, 1, Command::Omen { x: hx, y: hy })]);
        assert_eq!(rejected[0].reason, RejectReason::NotEnoughFaith);
        control.step(&[]);
        assert_eq!(w.state_hash(), control.state_hash());

        run(&mut w, FAITH_INTERVAL as u32 * 3);
        assert!(w.players[0].faith > OMEN_FAITH_COST - 1, "prayers refill faith");
    }

    #[test]
    fn crowding_levels_follow_species_tolerance() {
        assert_eq!(crowding_level(crowding_percent(19, 100, SpeciesId::VARKATHI)), 0);
        assert_eq!(crowding_level(crowding_percent(20, 100, SpeciesId::VARKATHI)), 1);
        assert_eq!(crowding_level(crowding_percent(30, 100, SpeciesId::VARKATHI)), 2);
        assert_eq!(crowding_level(crowding_percent(1_000, 100, SpeciesId::VARKATHI)), 3);
        // Saurans want more room: the same 20 people crowd them more.
        assert_eq!(crowding_level(crowding_percent(20, 100, SpeciesId::SAURAN)), 1);
        assert_eq!(crowding_level(crowding_percent(23, 100, SpeciesId::SAURAN)), 2);
        assert_eq!(crowding_percent(u32::MAX, 1, SpeciesId::SAURAN), u32::MAX);
    }

    #[test]
    fn overcrowding_brings_sickness_but_no_cap() {
        let mut w = World::new(12, 64, 64);
        let capital = w.tribes[0].capital().unwrap().clone();
        let land = w.map.regions[capital.region.0 as usize].land_tiles;
        // Six times what humans tolerate, all at one hearth.
        for _ in 0..land * 120 / 100 {
            w.spawn_villager(TribeId(0), capital.region, capital.hearth, Origin::Founder);
        }
        w.tribes[0].stockpile.food = 100_000;
        assert_eq!(w.census().crowding[capital.region.0 as usize], 3);
        run(&mut w, 400);
        assert!(w.stats.crowding_deaths > 0, "nobody fell sick");
        assert!(w.population() > 0);
        // Births still happen: crowding costs food, it never forbids.
        w.tribes[0].housing = 10_000;
        let births = w.stats.births;
        run(&mut w, 400);
        assert!(w.stats.births > births, "no births at all in a crowded tribe");
    }

    #[test]
    fn crowded_people_go_hungry_sooner() {
        let mut calm = World::new(12, 64, 64);
        let mut packed = calm.clone();
        let capital = calm.tribes[0].capital().unwrap().clone();
        let land = packed.map.regions[capital.region.0 as usize].land_tiles;
        for _ in 0..land * 60 / 100 {
            packed.spawn_villager(TribeId(0), capital.region, capital.hearth, Origin::Founder);
        }
        // Compare the same five founders, with no food to eat.
        for w in [&mut calm, &mut packed] {
            w.tribes[0].stockpile.food = 0;
            w.step(&[]);
        }
        for id in 1..=STARTING_VILLAGERS {
            let hunger = |w: &World| w.villagers.iter().find(|v| v.id == id).map(|v| v.hunger);
            if let (Some(a), Some(b)) = (hunger(&calm), hunger(&packed)) {
                assert!(b >= a);
            }
        }
        // Keep the larder bare, so nobody eats what others bring home.
        for _ in 0..60 {
            for w in [&mut calm, &mut packed] {
                w.tribes[0].stockpile.food = 0;
                w.step(&[]);
            }
        }
        let total = |w: &World| -> u32 {
            w.villagers.iter().filter(|v| v.id <= STARTING_VILLAGERS).map(|v| v.hunger).sum()
        };
        assert!(total(&packed) > total(&calm));
    }

    #[test]
    fn people_are_born_of_parents_and_marked_by_life() {
        let mut w = World::from_setup(&GameSetup::with_ai_gods(7, 96, 96, 1));
        assert!(w.villagers.iter().all(|v| v.parents == [0, 0]), "founders have no parents");
        run(&mut w, 8_000);
        let children: Vec<&Villager> = w.villagers.iter().filter(|v| v.parents != [0, 0]).collect();
        assert!(!children.is_empty(), "nobody was born");
        for c in &children {
            assert_ne!(c.parents[0], c.parents[1], "a child of one parent");
            assert!(c.parents.iter().all(|&p| p < c.id), "parents are older than the child");
        }
        // Settlers learned to wander.
        assert!(w.villagers.iter().any(|v| v.personality.has(Quirk::Wanderer)));
        // Not everyone is the same.
        let mut kinds: Vec<Archetype> = w.villagers.iter().map(|v| v.personality.archetype()).collect();
        kinds.sort_by_key(|a| *a as u8);
        kinds.dedup();
        assert!(kinds.len() >= 4, "only {} kinds of people", kinds.len());
    }

    #[test]
    fn miracles_and_divine_creation_leave_marks() {
        let mut w = World::new(3, 64, 64);
        let (hx, hy) = w.tribes[0].capital().unwrap().hearth;
        w.map.set_terrain(hx + 1, hy, Terrain::Grass);
        assert!(w.villagers.iter().all(|v| !v.personality.has(Quirk::MiracleTouched)));
        let rejected = w.step(&[
            input(&w, P0, 0, Command::Bless { x: hx, y: hy }),
            input(&w, P0, 1, Command::SpawnVillager { x: hx, y: hy }),
        ]);
        assert!(rejected.is_empty());
        assert!(w.villagers.iter().any(|v| v.personality.has(Quirk::MiracleTouched)), "nobody saw it");
        let made: Vec<&Villager> = w.villagers.iter().filter(|v| v.personality.has(Quirk::Godmade)).collect();
        assert_eq!(made.len(), 1, "one person made by the god");
        assert_eq!(made[0].parents, [0, 0]);
    }

    #[test]
    fn devout_and_sociable_people_live_differently() {
        // Each world run twice: once with everyone devout and reserved,
        // once with everyone doubting and talkative. Several worlds, since
        // how much time a tribe has to spare depends on its culture.
        let set = |w: &mut World, piety: u8, soc: u8| {
            for v in &mut w.villagers {
                v.personality.traits[Trait::Piety as usize] = piety;
                v.personality.traits[Trait::Sociability as usize] = soc;
            }
        };
        let (mut prayers, mut talks) = ([0u32; 2], [0u32; 2]);
        for seed in [12345, 2, 3] {
            let base = World::new(seed, 64, 64);
            let mut devout = base.clone();
            let mut chatty = base;
            set(&mut devout, 100, 0);
            set(&mut chatty, 0, 100);
            for _ in 0..3_000 {
                for (i, w) in [&mut devout, &mut chatty].into_iter().enumerate() {
                    w.step(&[]);
                    // Newborns take after these parents' nature, not the
                    // override, so keep only the founders in the count.
                    for v in w.villagers.iter().filter(|v| v.id <= STARTING_VILLAGERS) {
                        prayers[i] += (v.activity == Activity::Praying) as u32;
                        talks[i] += (v.activity == Activity::Talking) as u32;
                    }
                }
            }
        }
        assert!(prayers[0] > prayers[1] * 3 + 10, "prayers {prayers:?}");
        assert!(talks[1] > talks[0] * 3 + 10, "talks {talks:?}");
    }

    // Gathering speed 100 for food, like the reference body.
    const H: SpeciesId = SpeciesId::VARKATHI;
    const F: Resource = Resource::Food;

    #[test]
    fn species_gather_at_their_own_speed() {
        let p = Personality { traits: [50; 8], ..Default::default() };
        // Saurans forage faster than Gorathi and fell trees slower.
        let g = SpeciesId::GORATHI;
        assert!(gather_ticks(&p, SpeciesId::SAURAN, Resource::Food) < gather_ticks(&p, g, Resource::Food));
        assert!(gather_ticks(&p, SpeciesId::SAURAN, Resource::Wood) > gather_ticks(&p, g, Resource::Wood));
    }

    #[test]
    fn saurans_outlast_gorathi_without_food() {
        // No food: Saurans (low metabolism, high starve-at) must all live
        // longer than the Gorathi founders (high metabolism).
        let mut w = World::new(5, 64, 64);
        assert_eq!(w.tribes[0].species, SpeciesId::GORATHI);
        let capital = w.tribes[0].capital().unwrap().clone();
        w.tribes[0].species = SpeciesId::SAURAN;
        for _ in 0..5 {
            w.spawn_villager(TribeId(0), capital.region, capital.hearth, Origin::Founder);
        }
        for v in &mut w.villagers {
            v.hunger = 0;
            v.lifespan = u32::MAX;
        }
        let mut last_human = 0;
        let mut first_sauran = None;
        for t in 0..2_000 {
            w.tribes[0].stockpile.food = 0;
            w.step(&[]);
            let alive = |s: SpeciesId| w.villagers.iter().any(|v| v.species == s);
            let all = |s: SpeciesId| w.villagers.iter().filter(|v| v.species == s).count() == 5;
            if alive(SpeciesId::GORATHI) {
                last_human = t;
            }
            if first_sauran.is_none() && !all(SpeciesId::SAURAN) {
                first_sauran = Some(t);
            }
        }
        assert!(first_sauran.unwrap_or(u32::MAX) > last_human, "{first_sauran:?} vs {last_human}");
    }

    #[test]
    fn diligent_people_work_faster() {
        let mut lazy = Personality { traits: [50; 8], ..Default::default() };
        lazy.traits[Trait::Diligence as usize] = 0;
        let mut keen = lazy;
        keen.traits[Trait::Diligence as usize] = 100;
        assert_eq!(gather_ticks(&Personality { traits: [50; 8], ..Default::default() }, H, F), GATHER_TICKS);
        assert!(gather_ticks(&keen, H, F) < GATHER_TICKS && GATHER_TICKS < gather_ticks(&lazy, H, F));
        keen.quirks = Quirk::Tireless.bit();
        assert!(gather_ticks(&keen, H, F) < GATHER_TICKS / 2);
    }

    #[test]
    fn blessing_water_is_rejected() {
        let mut w = World::new(4, 32, 32);
        for y in 0..5 {
            for x in 0..5 {
                w.map.set_terrain(x, y, Terrain::Water);
            }
        }
        let rejected = w.step(&[input(&w, P0, 0, Command::Bless { x: 2, y: 2 })]);
        assert_eq!(rejected[0].reason, RejectReason::NothingToBless);
    }
}
