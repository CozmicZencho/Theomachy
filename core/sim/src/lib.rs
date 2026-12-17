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

pub mod clock;
pub mod input;
pub mod map;
pub mod player;
pub mod region;
pub mod replay;
pub mod rng;
pub mod save;
pub mod session;
pub mod species;

pub use clock::Clock;
pub use input::{Input, RejectReason, Rejection};
pub use map::{Island, IslandId, Map, Resource, Terrain, Tile};
pub use player::{GameSetup, PantheonId, Player, PlayerId, PlayerKind, PlayerSetup, MAX_PLAYERS};
pub use region::{Region, RegionId};
pub use replay::{Replay, ReplayError, ReplayReport};
pub use rng::Rng;
pub use save::{LoadError, SAVE_FORMAT_VERSION};
pub use session::Session;
pub use species::{SpeciesId, SpeciesTraits, SPECIES};

/// The rules version. Two builds with the same `SIM_VERSION` turn the same
/// setup and inputs into the same game, bit for bit. Saves, replays and (in
/// 2.0) the multiplayer handshake refuse a different one.
///
/// Bump it whenever simulation behaviour changes, even if no struct changes
/// shape: a new rule, a retuned constant, a bug fix that alters outcomes.
/// The golden replay test fails when behaviour changes, as a reminder; then
/// bump this and re-record the golden replay (see `core/replays/README.md`).
pub const SIM_VERSION: u32 = 3;

use serde::{Deserialize, Serialize};

/// Ticks between villager steps from one tile to the next.
pub const MOVE_TICKS: u8 = 3;
/// Ticks spent working a tile before carrying a load home.
pub const GATHER_TICKS: u16 = 12;
/// Most a villager carries per trip.
pub const CARRY_CAPACITY: u16 = 5;
/// Hunger at which a villager eats one food from the stockpile.
pub const EAT_AT_HUNGER: u16 = 150;
/// Hunger at which a villager starves.
pub const STARVE_AT_HUNGER: u16 = 600;
/// How often the village checks whether it can grow.
pub const GROWTH_INTERVAL: u64 = 40;
/// Food spent to raise a new villager.
pub const BIRTH_FOOD_COST: u32 = 15;
/// Starting housing, and housing added per house.
pub const START_HOUSING: u32 = 8;
pub const HOUSE_CAPACITY: u32 = 4;
pub const HOUSE_WOOD_COST: u32 = 20;
pub const HOUSE_STONE_COST: u32 = 10;
/// Ticks between berry bushes regrowing one unit of food.
pub const BERRY_REGROW_INTERVAL: u64 = 25;
pub const STARTING_VILLAGERS: u32 = 5;
/// Tiles a blessing reaches in each direction (a 5x5 square).
pub const BLESS_RADIUS: i32 = 2;

/// What a god wants to do. It reaches the world wrapped in an [`Input`] that
/// says who sent it and for which tick; the world validates it first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Divine creation: a new villager appears at (or near) the tile.
    SpawnVillager { x: i32, y: i32 },
    /// Divine blessing: grass around the tile bursts into berry bushes.
    Bless { x: i32, y: i32 },
}

/// What a villager is doing. Values are part of the C ABI.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    Idle = 0,
    Walking = 1,
    Gathering = 2,
    Returning = 3,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Villager {
    pub id: u32,
    pub species: SpeciesId,
    pub x: i32,
    pub y: i32,
    pub activity: Activity,
    /// What this villager is out to fetch.
    pub job: Resource,
    pub carrying: Option<(Resource, u16)>,
    /// Remaining steps, next step last.
    pub path: Vec<(i32, i32)>,
    pub move_cooldown: u8,
    pub work_left: u16,
    pub hunger: u16,
    pub age: u32,
    pub lifespan: u32,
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
            (MOVE_TICKS - self.move_cooldown) as u32 * 1000 / MOVE_TICKS as u32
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
    fn add(&mut self, resource: Resource, amount: u32) {
        match resource {
            Resource::Food => self.food += amount,
            Resource::Wood => self.wood += amount,
            Resource::Stone => self.stone += amount,
        }
    }
}

/// The settlement. Today there is one, owned by player 0; tribes (0.4) turn
/// this into many, each owned by a god.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Village {
    pub owner: PlayerId,
    /// The species born here.
    pub species: SpeciesId,
    pub home: (i32, i32),
    pub stockpile: Stockpile,
    pub housing: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub births: u32,
    pub deaths: u32,
    pub houses: u32,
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
    pub village: Village,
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
        let map = Map::generate(seed, setup.width, setup.height);
        // The village starts in the middle of the largest island.
        let center = (map.width as i32 / 2, map.height as i32 / 2);
        let home = map.largest_island().map_or(center, |island| island.center);
        let players = (0u8..)
            .zip(setup.seats())
            .map(|(i, seat)| Player { id: PlayerId(i), kind: seat.kind, pantheon: None })
            .collect();
        let mut world = World {
            seed,
            tick: 0,
            map,
            players,
            village: Village {
                owner: PlayerId(0),
                species: SpeciesId::HUMAN,
                home,
                stockpile: Stockpile { food: 30, wood: 0, stone: 0 },
                housing: START_HOUSING,
            },
            villagers: Vec::new(),
            stats: Stats::default(),
            rng: Rng::new(seed),
            next_villager_id: 1,
        };
        for _ in 0..STARTING_VILLAGERS {
            world.spawn_villager(home.0, home.1);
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

    /// People living in each region, indexed by `RegionId`, counted from
    /// where every villager stands right now. Crowding (people per land
    /// tile of a region) is what the planned "overpopulated" modifier will
    /// read; it is not a rule yet.
    pub fn region_populations(&self) -> Vec<u32> {
        let mut counts = vec![0u32; self.map.regions.len()];
        for v in &self.villagers {
            if let Some(r) = self.map.region_at(v.x, v.y) {
                counts[r.0 as usize] += 1;
            }
        }
        counts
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

        let mut alive = Vec::with_capacity(self.villagers.len());
        for mut v in std::mem::take(&mut self.villagers) {
            if self.update_villager(&mut v) {
                alive.push(v);
            } else {
                self.stats.deaths += 1;
            }
        }
        self.villagers = alive;

        if self.tick % BERRY_REGROW_INTERVAL == 0 {
            self.regrow_berries();
        }
        if self.tick % GROWTH_INTERVAL == 0 {
            self.grow_village();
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
                if self.village.owner != input.player {
                    return Err(RejectReason::NotYourVillage);
                }
                let (x, y) = self.map.nearest_walkable(x, y).ok_or(RejectReason::NoLandNearby)?;
                self.spawn_villager(x, y);
            }
            Command::Bless { x, y } => {
                if !self.map.in_bounds(x, y) {
                    return Err(RejectReason::OutOfBounds);
                }
                let mut blessed = false;
                for dy in -BLESS_RADIUS..=BLESS_RADIUS {
                    for dx in -BLESS_RADIUS..=BLESS_RADIUS {
                        let (tx, ty) = (x + dx, y + dy);
                        if self.map.get(tx, ty).is_some_and(|t| t.terrain == Terrain::Grass) {
                            self.map.set_terrain(tx, ty, Terrain::Berries);
                            blessed = true;
                        }
                    }
                }
                if !blessed {
                    return Err(RejectReason::NothingToBless);
                }
            }
        }
        Ok(())
    }

    fn spawn_villager(&mut self, x: i32, y: i32) {
        let id = self.next_villager_id;
        self.next_villager_id += 1;
        let species = self.village.species;
        let traits = species.traits();
        let lifespan = traits.min_lifespan + self.rng.below(traits.lifespan_spread);
        self.villagers.push(Villager {
            id,
            species,
            x,
            y,
            activity: Activity::Idle,
            job: Resource::Food,
            carrying: None,
            path: Vec::new(),
            move_cooldown: 0,
            work_left: 0,
            hunger: self.rng.below(EAT_AT_HUNGER as u32) as u16,
            age: 0,
            lifespan,
        });
        self.stats.births += 1;
    }

    /// Advances one villager by one tick. Returns false if it died.
    fn update_villager(&mut self, v: &mut Villager) -> bool {
        v.age += 1;
        v.hunger = v.hunger.saturating_add(1);
        if v.hunger >= EAT_AT_HUNGER && self.village.stockpile.food > 0 {
            self.village.stockpile.food -= 1;
            v.hunger = 0;
        }
        if v.hunger >= STARVE_AT_HUNGER || v.age >= v.lifespan {
            return false;
        }

        match v.activity {
            Activity::Idle => self.choose_task(v),
            Activity::Walking | Activity::Returning => {
                if v.move_cooldown > 0 {
                    v.move_cooldown -= 1;
                }
                if v.move_cooldown == 0 {
                    if let Some((nx, ny)) = v.path.pop() {
                        v.x = nx;
                        v.y = ny;
                        v.move_cooldown = MOVE_TICKS;
                    }
                    if v.path.is_empty() {
                        self.arrive(v);
                    }
                }
            }
            Activity::Gathering => {
                v.work_left = v.work_left.saturating_sub(1);
                if v.work_left == 0 {
                    self.finish_gathering(v);
                }
            }
        }
        true
    }

    fn choose_task(&mut self, v: &mut Villager) {
        // Food first when the larder is thin. Otherwise a quarter of the
        // villagers (by id) cut wood and a quarter quarry stone, until there is
        // enough banked for a couple of houses; everyone else gathers food.
        let s = self.village.stockpile;
        let hungry_village = s.food < 10 + self.population() * 4;
        v.job = match v.id % 4 {
            _ if hungry_village => Resource::Food,
            2 if s.wood < HOUSE_WOOD_COST * 3 => Resource::Wood,
            3 if s.stone < HOUSE_STONE_COST * 3 => Resource::Stone,
            _ => Resource::Food,
        };
        let job = v.job;
        let path = self
            .map
            .find_path((v.x, v.y), |_, _, t| t.amount > 0 && t.terrain.resource() == Some(job))
            .or_else(|| {
                // Nothing of that kind left: take anything gatherable.
                self.map.find_path((v.x, v.y), |_, _, t| t.amount > 0 && t.terrain.resource().is_some())
            });
        if let Some(path) = path {
            v.path = path;
            v.activity = Activity::Walking;
            v.move_cooldown = MOVE_TICKS;
        }
    }

    fn arrive(&mut self, v: &mut Villager) {
        match v.activity {
            Activity::Walking => {
                v.activity = Activity::Gathering;
                v.work_left = GATHER_TICKS;
            }
            Activity::Returning => {
                if let Some((resource, amount)) = v.carrying.take() {
                    self.village.stockpile.add(resource, amount as u32);
                }
                v.activity = Activity::Idle;
            }
            _ => {}
        }
    }

    fn finish_gathering(&mut self, v: &mut Villager) {
        let taken = match self.map.get_mut(v.x, v.y) {
            Some(tile) if tile.amount > 0 => {
                let resource = tile.terrain.resource();
                let n = tile.amount.min(CARRY_CAPACITY);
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
        let home = self.village.home;
        match self.map.find_path((v.x, v.y), |x, y, _| (x, y) == home) {
            Some(path) => {
                v.path = path;
                v.activity = Activity::Returning;
                v.move_cooldown = MOVE_TICKS;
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

    fn grow_village(&mut self) {
        let population = self.population();
        let village = &mut self.village;
        let s = &mut village.stockpile;
        if population + 2 >= village.housing && s.wood >= HOUSE_WOOD_COST && s.stone >= HOUSE_STONE_COST {
            s.wood -= HOUSE_WOOD_COST;
            s.stone -= HOUSE_STONE_COST;
            village.housing += HOUSE_CAPACITY;
            self.stats.houses += 1;
        }
        let reserve = population * 2;
        if population < village.housing && village.stockpile.food >= BIRTH_FOOD_COST + reserve {
            village.stockpile.food -= BIRTH_FOOD_COST;
            let (x, y) = village.home;
            self.spawn_villager(x, y);
        }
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
        for v in &self.villagers {
            h.u32(v.id);
            h.u32(v.species.0 as u32);
            h.u32(v.x as u32);
            h.u32(v.y as u32);
            h.u32(v.activity as u32);
            h.u32(v.job as u32);
            h.u32(v.carrying.map_or(0, |(r, n)| (r as u32 + 1) << 16 | n as u32));
            h.u32(v.path.len() as u32);
            h.u32(v.move_cooldown as u32);
            h.u32(v.work_left as u32);
            h.u32(v.hunger as u32);
            h.u32(v.age);
            h.u32(v.lifespan);
        }
        let village = &self.village;
        h.u32(village.owner.0 as u32);
        h.u32(village.species.0 as u32);
        h.u32(village.home.0 as u32);
        h.u32(village.home.1 as u32);
        h.u32(village.stockpile.food);
        h.u32(village.stockpile.wood);
        h.u32(village.stockpile.stone);
        h.u32(village.housing);
        h.0
    }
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
        let (hx, hy) = a.village.home;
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
        let s = w.village.stockpile;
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
        let (hx, hy) = w.village.home;
        let rejected = w.step(&[input(&w, P0, 0, Command::SpawnVillager { x: hx, y: hy })]);
        assert!(rejected.is_empty());
        assert!(w.population() > before);
    }

    #[test]
    fn bless_turns_grass_into_berries() {
        let mut w = World::new(3, 64, 64);
        let (hx, hy) = w.village.home;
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
        let (hx, hy) = w.village.home;
        let tick = w.tick;
        let cases = [
            (PlayerId(7), Command::Bless { x: hx, y: hy }, RejectReason::UnknownPlayer),
            (P0, Command::Bless { x: i32::MAX, y: i32::MIN }, RejectReason::OutOfBounds),
            (P0, Command::SpawnVillager { x: -1, y: 0 }, RejectReason::OutOfBounds),
            (PlayerId(1), Command::SpawnVillager { x: hx, y: hy }, RejectReason::NotYourVillage),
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
