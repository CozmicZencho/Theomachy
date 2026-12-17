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
//! - player input only enters through [`Command`]s, applied at tick boundaries.

pub mod clock;
pub mod map;
pub mod rng;
pub mod save;

pub use clock::Clock;
pub use map::{Map, Resource, Terrain, Tile};
pub use rng::Rng;
pub use save::{LoadError, SAVE_FORMAT_VERSION};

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
/// Shortest natural lifespan in ticks; each villager gets a random extra.
pub const MIN_LIFESPAN: u32 = 6_000;
pub const LIFESPAN_SPREAD: u32 = 3_000;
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

/// Player input. Commands are queued and applied at the start of the next
/// tick, in the order received, so every peer applies them identically.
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub births: u32,
    pub deaths: u32,
    pub houses: u32,
}

/// The whole simulation state, plus the clock that paces it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub seed: u64,
    pub tick: u64,
    pub map: Map,
    pub home: (i32, i32),
    pub villagers: Vec<Villager>,
    pub stockpile: Stockpile,
    pub housing: u32,
    pub stats: Stats,
    pub clock: Clock,
    rng: Rng,
    next_villager_id: u32,
    pending: Vec<Command>,
}

impl World {
    pub fn new(seed: u64, width: u32, height: u32) -> Self {
        let map = Map::generate(seed, width, height);
        let center = (map.width as i32 / 2, map.height as i32 / 2);
        let home = map.nearest_walkable(center.0, center.1).unwrap_or(center);
        let mut world = World {
            seed,
            tick: 0,
            map,
            home,
            villagers: Vec::new(),
            stockpile: Stockpile { food: 30, wood: 0, stone: 0 },
            housing: START_HOUSING,
            stats: Stats::default(),
            clock: Clock::default(),
            rng: Rng::new(seed),
            next_villager_id: 1,
            pending: Vec::new(),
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

    /// Queues a command for the start of the next tick.
    pub fn queue(&mut self, command: Command) {
        self.pending.push(command);
    }

    /// Feeds wall time to the clock and runs however many ticks are due.
    /// Returns the number of ticks run.
    pub fn advance(&mut self, elapsed_micros: u64) -> u32 {
        let ticks = self.clock.advance(elapsed_micros);
        for _ in 0..ticks {
            self.step();
        }
        ticks
    }

    /// Runs exactly one simulation tick.
    pub fn step(&mut self) {
        for command in std::mem::take(&mut self.pending) {
            self.apply(command);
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
    }

    fn apply(&mut self, command: Command) {
        match command {
            Command::SpawnVillager { x, y } => {
                if let Some((x, y)) = self.map.nearest_walkable(x, y) {
                    self.spawn_villager(x, y);
                }
            }
            Command::Bless { x, y } => {
                for dy in -2..=2 {
                    for dx in -2..=2 {
                        let (tx, ty) = (x + dx, y + dy);
                        if self.map.get(tx, ty).is_some_and(|t| t.terrain == Terrain::Grass) {
                            self.map.set_terrain(tx, ty, Terrain::Berries);
                        }
                    }
                }
            }
        }
    }

    fn spawn_villager(&mut self, x: i32, y: i32) {
        let id = self.next_villager_id;
        self.next_villager_id += 1;
        let lifespan = MIN_LIFESPAN + self.rng.below(LIFESPAN_SPREAD);
        self.villagers.push(Villager {
            id,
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
        if v.hunger >= EAT_AT_HUNGER && self.stockpile.food > 0 {
            self.stockpile.food -= 1;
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
        let s = self.stockpile;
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
                    self.stockpile.add(resource, amount as u32);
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
        let home = self.home;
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
        let s = &mut self.stockpile;
        if self.villagers.len() as u32 + 2 >= self.housing
            && s.wood >= HOUSE_WOOD_COST
            && s.stone >= HOUSE_STONE_COST
        {
            s.wood -= HOUSE_WOOD_COST;
            s.stone -= HOUSE_STONE_COST;
            self.housing += HOUSE_CAPACITY;
            self.stats.houses += 1;
        }
        let reserve = self.population() * 2;
        if self.population() < self.housing && self.stockpile.food >= BIRTH_FOOD_COST + reserve {
            self.stockpile.food -= BIRTH_FOOD_COST;
            let (x, y) = self.home;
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
        for t in &self.map.tiles {
            h.u32(t.terrain as u32);
            h.u32(t.amount as u32);
        }
        for v in &self.villagers {
            h.u32(v.id);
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
        h.u32(self.stockpile.food);
        h.u32(self.stockpile.wood);
        h.u32(self.stockpile.stone);
        h.u32(self.housing);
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

    fn run(world: &mut World, ticks: u32) {
        for _ in 0..ticks {
            world.step();
        }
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
    fn same_commands_same_history() {
        let mut a = World::new(7, 64, 64);
        let mut b = World::new(7, 64, 64);
        for w in [&mut a, &mut b] {
            run(w, 200);
            w.queue(Command::SpawnVillager { x: 10, y: 10 });
            w.queue(Command::Bless { x: 32, y: 32 });
            run(w, 2000);
        }
        assert_eq!(a.state_hash(), b.state_hash());
    }

    #[test]
    fn frame_timing_does_not_change_results() {
        // 60 fps vs 30 fps for the same wall time must give the same state.
        let mut a = World::new(11, 64, 64);
        let mut b = World::new(11, 64, 64);
        for _ in 0..600 {
            a.advance(16_667);
        }
        for _ in 0..300 {
            b.advance(33_334);
        }
        assert_eq!(a.tick, b.tick);
        assert_eq!(a.state_hash(), b.state_hash());
    }

    #[test]
    fn villagers_gather_and_multiply() {
        let mut w = World::new(12345, 64, 64);
        let start = w.population();
        run(&mut w, 3000);
        assert!(w.population() > start, "population {} did not grow from {}", w.population(), start);
        assert!(w.stats.births > 0);
        assert!(w.stockpile.wood + w.stockpile.stone + w.stats.houses > 0, "nobody gathered wood or stone");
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
        w.queue(Command::SpawnVillager { x: w.home.0, y: w.home.1 });
        w.step();
        assert!(w.population() > before);
    }

    #[test]
    fn bless_turns_grass_into_berries() {
        let mut w = World::new(3, 64, 64);
        let (hx, hy) = w.home;
        w.map.set_terrain(hx + 1, hy, Terrain::Grass);
        let rev = w.map.revision;
        w.queue(Command::Bless { x: hx, y: hy });
        w.step();
        assert_eq!(w.map.get(hx + 1, hy).unwrap().terrain, Terrain::Berries);
        assert_ne!(w.map.revision, rev);
    }

    #[test]
    fn paused_world_does_not_tick() {
        let mut w = World::new(1, 32, 32);
        w.clock.set_paused(true);
        assert_eq!(w.advance(5_000_000), 0);
        assert_eq!(w.tick, 0);
    }
}
