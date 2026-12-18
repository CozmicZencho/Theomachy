//! C ABI over the simulation, for Unity's P/Invoke.
//!
//! Conventions:
//! - A simulation is an opaque `TheoSim*` handle from `theo_sim_create` and
//!   must be released with `theo_sim_destroy`.
//! - Every function tolerates a null handle and returns 0 / does nothing.
//! - Bulk data is copied into caller-owned buffers (`theo_sim_copy_*`), so
//!   C# never holds a pointer into Rust memory.
//! - Structs are `#[repr(C)]` and mirrored exactly in
//!   `unity/Assets/Theomachy/Scripts/Native/TheomachyNative.cs`. Change both
//!   together and bump `THEO_ABI_VERSION`.
//!
//! The release profile uses `panic = "abort"`: a bug in the simulation crashes
//! loudly rather than unwinding into C#, which is undefined behaviour.

// These functions exist to be called from C#, where `unsafe fn` means nothing.
// Each one null-checks its pointers and documents what it expects instead.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use theomachy_sim::domain::Finds;
use theomachy_sim::dreams::Outcome;
use theomachy_sim::{
    Command, GameSetup, Opening, PlayerId, RegionId, Session, TribeId, DOMAINS, SIM_VERSION, SPECIES,
};

/// Bumped whenever a signature or struct layout here changes. The C# side
/// checks it at startup so a stale plugin binary fails with a clear message.
pub const THEO_ABI_VERSION: u32 = 9;

pub struct TheoSim {
    session: Session,
}

impl TheoSim {
    fn boxed(session: Session) -> *mut TheoSim {
        Box::into_raw(Box::new(TheoSim { session }))
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TheoStats {
    pub tick: u64,
    pub population: u32,
    pub housing: u32,
    pub food: u32,
    pub wood: u32,
    pub stone: u32,
    pub births: u32,
    pub deaths: u32,
    pub houses: u32,
    pub ticks_per_second: u32,
    /// Fraction of the way to the next tick, 0..=1000, for smooth rendering.
    pub tick_alpha_permille: u32,
    /// Commands the sim has refused since the game began.
    pub rejected_commands: u32,
    /// Gods in the match, 1..=32. The local human is player 0.
    pub player_count: u32,
    /// Tribes in the match (living or not); `theo_sim_copy_tribes` sizes.
    pub tribe_count: u32,
    /// Deaths from sickness in overcrowded regions since the game began.
    pub crowding_deaths: u32,
    /// Since the game began: people who turned to another god, settlements
    /// that broke away, festivals, raids, deaths in raids, and dreams found
    /// true or false.
    pub conversions: u32,
    pub breakaways: u32,
    pub festivals: u32,
    pub raids: u32,
    pub raid_deaths: u32,
    pub dreams_true: u32,
    pub dreams_false: u32,
    /// Creature guidances that led someone to food, or to nothing.
    pub guides_found: u32,
    pub guides_failed: u32,
    /// People who believe in the local god (player 0), wherever they live.
    pub local_believers: u32,
    pub speed: u8,
    pub paused: u8,
    pub _reserved: [u8; 6],
}

/// A command the sim refused, and why.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TheoRejection {
    /// The tick the command was meant for.
    pub tick: u64,
    pub seq: u32,
    pub player: u8,
    /// 1 unknown player, 2 off the map, 3 not your land, 4 no land nearby,
    /// 5 nothing to bless, 6 too late, 7 no followers, 8 not enough faith,
    /// 9 no such person, 10 no such dream.
    pub reason: u8,
    /// 1 spawn villager, 2 bless, 3 omen, 4 dream.
    pub command: u8,
    pub _reserved: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TheoVillager {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    /// Tile being stepped onto; equals (x, y) when standing still.
    pub next_x: i32,
    pub next_y: i32,
    /// Progress from (x, y) to (next_x, next_y), 0..=1000, in whole ticks.
    pub step_permille: u32,
    /// 0 idle, 1 walking, 2 gathering, 3 returning, 4 resting, 5 praying,
    /// 6 talking.
    pub activity: u8,
    /// 0 nothing, 1 food, 2 wood, 3 stone.
    pub carrying: u8,
    /// Species id; `theo_species_info` gives its name and placeholder tint.
    pub species: u8,
    /// Why they are walking or what they are doing: 0 gathering, 1 resting,
    /// 2 praying, 3 talking, 4 visiting, 5 exploring, 6 checking a dream,
    /// 7 following a creature.
    pub task: u8,
    /// The tribe this villager belongs to.
    pub tribe: u32,
}

/// The domain id `theo_sim_domain` gives for a god with none yet.
pub const THEO_NO_DOMAIN: u32 = u32::MAX;

/// One creature domain, for display (`theo_domain_info`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TheoDomain {
    /// Name, UTF-8, padded with zero bytes (always at least one).
    pub name: [u8; 16],
    /// Faith a guidance costs.
    pub guide_cost: u32,
    /// Farthest place from the person, in tiles each way.
    pub reach: u32,
    /// Base percent chance that a person follows.
    pub lure: u32,
    /// Where its creatures find food: 0 berry bushes, 1 the water's edge,
    /// 2 any grass or forest.
    pub finds: u32,
    /// The dream symbols it may use, one bit per symbol id.
    pub symbols: u32,
}

/// One species, for display (`theo_species_info`). Read it from the table
/// rather than hard-coding species in Unity.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TheoSpecies {
    /// Name, UTF-8, padded with zero bytes (always at least one).
    pub name: [u8; 16],
    /// Placeholder colour, 0xRRGGBB, until the species has art.
    pub tint: u32,
    /// Lifespan in ticks: the shortest, and the most added at random.
    pub min_lifespan: u32,
    pub lifespan_spread: u32,
    /// Age in ticks from which they can be parents.
    pub adult_age: u32,
    /// People a house holds.
    pub per_house: u32,
    /// Walking speed, percent of the reference body.
    pub speed: u32,
    /// People per 100 land tiles before a region feels crowded.
    pub crowd_tolerance: u32,
}

/// Everything about one person, for the person card. `theo_sim_person`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TheoPerson {
    pub id: u32,
    pub tribe: u32,
    /// The god they believe in (not always their tribe's); `THEO_NO_GOD`
    /// for none.
    pub god: u8,
    /// How strongly, 0..=100.
    pub faith: u8,
    pub species: u8,
    /// The named character their traits read as: 0 ordinary, 1 traitorous,
    /// 2 opportunist, 3 zealot, 4 firebrand, 5 mystic, 6 gossip, 7 loner,
    /// 8 toiler, 9 timid, 10 steadfast, 11 seeker, 12 skeptic.
    pub archetype: u8,
    /// Current traits, 0..=100: loyalty, ambition, piety, sociability,
    /// boldness, diligence, curiosity, temper.
    pub traits: [u8; 8],
    /// The traits they were born with (what their children inherit).
    pub nature: [u8; 8],
    /// One bit per quirk: 0 tireless, 1 long-lived, 2 silver-tongued,
    /// 3 iron-willed, 4 visionary, 5 godmade, 6 famine-scarred,
    /// 7 miracle-touched, 8 plague survivor, 9 bereaved, 10 wanderer,
    /// 11 convert, 12 veteran, 13 raided, 14 dream witness.
    pub quirks: u32,
    pub age: u32,
    pub lifespan: u32,
    /// Parent ids, 0 for none (founders and people a god made).
    pub parents: [u32; 2],
    /// Needs: hunger (eats at 150, starves at 600) and, 0..=1000, fatigue,
    /// loneliness and the urge to pray.
    pub hunger: u16,
    pub fatigue: u16,
    pub loneliness: u16,
    pub pray_urge: u16,
    /// As in `TheoVillager`.
    pub activity: u8,
    pub task: u8,
    pub _reserved: [u8; 2],
    pub x: i32,
    pub y: i32,
}

/// One region (province). Regions are fixed when the map is generated;
/// only `population` changes as the game runs.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TheoRegion {
    pub id: u32,
    pub island: u32,
    pub land_tiles: u32,
    /// Villagers standing in the region right now.
    pub population: u32,
    /// The tile nearest the region's middle, for labels.
    pub center_x: i32,
    pub center_y: i32,
    /// Regions sharing a land border with this one.
    pub neighbour_count: u32,
    /// The tribe that owns it, or `THEO_NO_TRIBE`.
    pub owner: u32,
    /// Overpopulation level, 0 (fine) to 3 (packed). Changes as people
    /// come and go.
    pub crowding: u32,
}

/// One tribe. Everything here can change as the game runs.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TheoTribe {
    pub id: u32,
    /// The god it follows; `THEO_NO_GOD` (255) for none yet.
    pub patron: u32,
    pub species: u32,
    pub population: u32,
    /// Regions it owns, one settlement each. 0 once it has died out.
    pub settlements: u32,
    pub housing: u32,
    pub food: u32,
    pub wood: u32,
    pub stone: u32,
    /// The hearth of its first settlement (meaningless with 0 settlements).
    pub capital_x: i32,
    pub capital_y: i32,
    /// Temperament, 0..=100 each.
    pub boldness: u8,
    pub devotion: u8,
    /// 0 no omen, 1 heeding its god's omen, 2 ignoring it.
    pub omen: u8,
    pub _reserved: u8,
    /// The region the omen points at, or `THEO_NO_REGION`.
    pub omen_region: u32,
    /// Mean faith of its people in its patron (unbelievers count 0), and
    /// the percent of them who still follow the patron.
    pub mean_faith: u8,
    pub loyal_percent: u8,
    /// How it pictures its god: 0 not yet, else dream symbol + 1 (1 wolf,
    /// 2 heron, 3 serpent, 4 stag, 5 owl, 6 bear, 7 salmon, 8 beetle).
    pub image: u8,
    /// Its latest dream: 0 none, 1 being checked, 2 true, 3 false,
    /// 4 never checked.
    pub dream: u8,
    pub dream_symbol: u8,
    /// 0 food, 1 settle, 2 danger.
    pub dream_meaning: u8,
    /// Its latest raid: 0 none, 1 won, 2 lost.
    pub raid: u8,
    /// Food per person it wants banked.
    pub stores: u8,
    /// The tribe it last raided, or `THEO_NO_TRIBE`.
    pub raid_target: u32,
    pub raid_tick: u32,
    pub raid_loot: u32,
    pub raid_raiders: u16,
    pub raid_defenders: u16,
    pub raid_raiders_lost: u16,
    pub raid_defenders_lost: u16,
}

/// One settlement: a tribe's hearth in a region it owns.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TheoSettlement {
    pub tribe: u32,
    pub region: u32,
    pub hearth_x: i32,
    pub hearth_y: i32,
}

/// Stored per tile for water, which belongs to no region.
pub const THEO_NO_REGION: u32 = u32::MAX;
/// Written where a region has no owner.
pub const THEO_NO_TRIBE: u32 = u32::MAX;

fn sim<'a>(handle: *const TheoSim) -> Option<&'a TheoSim> {
    // SAFETY: callers pass either null or a live handle from theo_sim_create.
    unsafe { handle.as_ref() }
}

fn sim_mut<'a>(handle: *mut TheoSim) -> Option<&'a mut TheoSim> {
    // SAFETY: as above, and Unity only touches a handle from one thread.
    unsafe { handle.as_mut() }
}

#[no_mangle]
pub extern "C" fn theo_abi_version() -> u32 {
    THEO_ABI_VERSION
}

/// How many species exist. Ids run from 0 to this, less one.
#[no_mangle]
pub extern "C" fn theo_species_count() -> u32 {
    SPECIES.len() as u32
}

/// Writes species `id` into `out`. Returns 1, or 0 (writing nothing) for an
/// unknown id or a null `out`.
#[no_mangle]
pub extern "C" fn theo_species_info(id: u32, out: *mut TheoSpecies) -> u32 {
    let Some(t) = SPECIES.get(id as usize) else { return 0 };
    if out.is_null() {
        return 0;
    }
    let mut name = [0u8; 16];
    let bytes = t.name.as_bytes();
    let n = bytes.len().min(name.len() - 1);
    name[..n].copy_from_slice(&bytes[..n]);
    let info = TheoSpecies {
        name,
        tint: t.tint,
        min_lifespan: t.life.min_lifespan,
        lifespan_spread: t.life.lifespan_spread,
        adult_age: t.life.adult_age,
        per_house: t.body.per_house,
        speed: t.body.speed,
        crowd_tolerance: t.body.crowd_tolerance,
    };
    // SAFETY: out is non-null and points to a TheoSpecies the caller owns.
    unsafe { out.write(info) };
    1
}

/// The rules version. Saves and replays from another version are refused.
#[no_mangle]
pub extern "C" fn theo_sim_version() -> u32 {
    SIM_VERSION
}

/// Creates a single-player world: one human god (player 0). Width and height
/// are clamped to 16..=512.
#[no_mangle]
pub extern "C" fn theo_sim_create(seed: u64, width: u32, height: u32) -> *mut TheoSim {
    TheoSim::boxed(Session::single_player(seed, width, height))
}

/// Creates a match with the human as player 0 plus `ai_gods` AI gods
/// (players 1..), at most 32 gods in all.
#[no_mangle]
pub extern "C" fn theo_sim_create_match(seed: u64, width: u32, height: u32, ai_gods: u32) -> *mut TheoSim {
    TheoSim::boxed(Session::new(GameSetup::with_ai_gods(seed, width, height, ai_gods as usize)))
}

/// Like `theo_sim_create_match`, with an opening: 0 every god starts with
/// a tribe, 1 gods start with only a creature domain to choose and no
/// people (every tribe believes in no god, shown as god `THEO_NO_GOD`).
/// Unknown values count as 0.
#[no_mangle]
pub extern "C" fn theo_sim_create_match_opening(
    seed: u64,
    width: u32,
    height: u32,
    ai_gods: u32,
    opening: u8,
) -> *mut TheoSim {
    let mut setup = GameSetup::with_ai_gods(seed, width, height, ai_gods as usize);
    setup.opening = if opening == 1 { Opening::Domains } else { Opening::Tribes };
    TheoSim::boxed(Session::new(setup))
}

/// The god id a person or tribe has while believing in no god.
pub const THEO_NO_GOD: u8 = u8::MAX;

/// Destroys a world. Passing null is a no-op.
#[no_mangle]
pub extern "C" fn theo_sim_destroy(handle: *mut TheoSim) {
    if !handle.is_null() {
        // SAFETY: the handle came from Box::into_raw in theo_sim_create and is
        // not used again by the caller.
        drop(unsafe { Box::from_raw(handle) });
    }
}

/// Feeds real elapsed time (microseconds) to the clock and runs the ticks
/// that are due at the current speed. Returns the number of ticks run.
#[no_mangle]
pub extern "C" fn theo_sim_advance(handle: *mut TheoSim, elapsed_micros: u64) -> u32 {
    sim_mut(handle).map_or(0, |s| s.session.advance(elapsed_micros))
}

/// Runs exactly `ticks` ticks regardless of pause or speed.
#[no_mangle]
pub extern "C" fn theo_sim_step(handle: *mut TheoSim, ticks: u32) {
    if let Some(s) = sim_mut(handle) {
        for _ in 0..ticks {
            s.session.step();
        }
    }
}

#[no_mangle]
pub extern "C" fn theo_sim_set_paused(handle: *mut TheoSim, paused: u8) {
    if let Some(s) = sim_mut(handle) {
        s.session.clock.set_paused(paused != 0);
    }
}

/// Speed level 1 (slowest) to 5 (fastest); out-of-range values are clamped.
#[no_mangle]
pub extern "C" fn theo_sim_set_speed(handle: *mut TheoSim, speed: u8) {
    if let Some(s) = sim_mut(handle) {
        s.session.clock.set_speed(speed);
    }
}

#[no_mangle]
pub extern "C" fn theo_sim_get_stats(handle: *const TheoSim, out: *mut TheoStats) -> u8 {
    let (Some(s), false) = (sim(handle), out.is_null()) else { return 0 };
    let (w, clock) = (s.session.world(), &s.session.clock);
    let total = |f: fn(&theomachy_sim::Tribe) -> u32| w.tribes.iter().map(f).sum::<u32>();
    let stats = TheoStats {
        tick: w.tick,
        population: w.population(),
        housing: total(|t| t.housing),
        food: total(|t| t.stockpile.food),
        wood: total(|t| t.stockpile.wood),
        stone: total(|t| t.stockpile.stone),
        births: w.stats.births,
        deaths: w.stats.deaths,
        houses: w.stats.houses,
        ticks_per_second: clock.ticks_per_second(),
        tick_alpha_permille: clock.alpha_permille(),
        rejected_commands: s.session.rejected_total(),
        player_count: w.players.len() as u32,
        tribe_count: w.tribes.len() as u32,
        crowding_deaths: w.stats.crowding_deaths,
        conversions: w.stats.conversions,
        breakaways: w.stats.breakaways,
        festivals: w.stats.festivals,
        raids: w.stats.raids,
        raid_deaths: w.stats.raid_deaths,
        dreams_true: w.stats.dreams_true,
        dreams_false: w.stats.dreams_false,
        guides_found: w.stats.guides_found,
        guides_failed: w.stats.guides_failed,
        local_believers: w.villagers.iter().filter(|v| v.god == PlayerId(0)).count() as u32,
        speed: clock.speed(),
        paused: clock.paused() as u8,
        _reserved: [0; 6],
    };
    // SAFETY: out is non-null and points to caller-owned TheoStats.
    unsafe { out.write(stats) };
    1
}

#[no_mangle]
pub extern "C" fn theo_sim_map_width(handle: *const TheoSim) -> u32 {
    sim(handle).map_or(0, |s| s.session.world().map.width)
}

#[no_mangle]
pub extern "C" fn theo_sim_map_height(handle: *const TheoSim) -> u32 {
    sim(handle).map_or(0, |s| s.session.world().map.height)
}

/// Increases whenever any tile's terrain changes. Re-copy the map only when
/// this differs from the last value you saw.
#[no_mangle]
pub extern "C" fn theo_sim_map_revision(handle: *const TheoSim) -> u32 {
    sim(handle).map_or(0, |s| s.session.world().map.revision)
}

/// Writes the hearth of player 0's first tribe (the local human's capital)
/// to `out_x`, `out_y`. Returns 1 on success, 0 if that god has no tribe
/// with land.
#[no_mangle]
pub extern "C" fn theo_sim_home(handle: *const TheoSim, out_x: *mut i32, out_y: *mut i32) -> u8 {
    let (Some(s), false, false) = (sim(handle), out_x.is_null(), out_y.is_null()) else { return 0 };
    let Some(home) = s.session.world().followers(PlayerId(0)).find_map(|t| t.capital()).map(|c| c.hearth)
    else {
        return 0;
    };
    // SAFETY: both pointers are non-null and caller-owned.
    unsafe {
        out_x.write(home.0);
        out_y.write(home.1);
    }
    1
}

/// Copies one terrain byte per tile, row by row from (0, 0), into `out`
/// (which holds `capacity` bytes). Returns the number of bytes written.
#[no_mangle]
pub extern "C" fn theo_sim_copy_terrain(handle: *const TheoSim, out: *mut u8, capacity: u32) -> u32 {
    let (Some(s), false) = (sim(handle), out.is_null()) else { return 0 };
    let tiles = &s.session.world().map.tiles;
    let n = tiles.len().min(capacity as usize);
    // SAFETY: out is non-null with room for `capacity` >= n bytes.
    let dst = unsafe { std::slice::from_raw_parts_mut(out, n) };
    for (d, t) in dst.iter_mut().zip(tiles) {
        *d = t.terrain as u8;
    }
    n as u32
}

#[no_mangle]
pub extern "C" fn theo_sim_island_count(handle: *const TheoSim) -> u32 {
    sim(handle).map_or(0, |s| s.session.world().map.islands.len() as u32)
}

#[no_mangle]
pub extern "C" fn theo_sim_region_count(handle: *const TheoSim) -> u32 {
    sim(handle).map_or(0, |s| s.session.world().map.regions.len() as u32)
}

/// Copies one region id per tile, row by row from (0, 0), into `out` (which
/// holds `capacity` values). Water tiles get `THEO_NO_REGION` (0xFFFFFFFF).
/// Regions never change after generation, so copy this once per world.
/// Returns the number of values written.
#[no_mangle]
pub extern "C" fn theo_sim_copy_tile_regions(handle: *const TheoSim, out: *mut u32, capacity: u32) -> u32 {
    let (Some(s), false) = (sim(handle), out.is_null()) else { return 0 };
    let regions = &s.session.world().map.tile_region;
    let n = regions.len().min(capacity as usize);
    // SAFETY: out is non-null with room for `capacity` >= n values.
    let dst = unsafe { std::slice::from_raw_parts_mut(out, n) };
    for (d, r) in dst.iter_mut().zip(regions) {
        *d = if *r == RegionId::NONE { THEO_NO_REGION } else { r.0 };
    }
    n as u32
}

/// Copies up to `capacity` regions, in id order, into `out`. Returns the
/// number written. `theo_sim_region_count` sizes the buffer.
#[no_mangle]
pub extern "C" fn theo_sim_copy_regions(handle: *const TheoSim, out: *mut TheoRegion, capacity: u32) -> u32 {
    let (Some(s), false) = (sim(handle), out.is_null()) else { return 0 };
    let world = s.session.world();
    let regions = &world.map.regions;
    let census = world.census();
    let n = regions.len().min(capacity as usize);
    // SAFETY: out is non-null with room for `capacity` >= n structs.
    let dst = unsafe { std::slice::from_raw_parts_mut(out, n) };
    for (d, r) in dst.iter_mut().zip(regions) {
        *d = TheoRegion {
            id: r.id.0,
            island: r.island.0,
            land_tiles: r.land_tiles,
            population: census.residents[r.id.0 as usize],
            center_x: r.center.0,
            center_y: r.center.1,
            neighbour_count: r.neighbours.len() as u32,
            owner: world.region_owner[r.id.0 as usize].unwrap_or(TribeId::NONE).0,
            crowding: census.crowding[r.id.0 as usize] as u32,
        };
    }
    n as u32
}

/// The gods that god `player` has met through its believers, one bit per
/// player id (bit 3 set: it knows player 3). 0 for an unknown player.
#[no_mangle]
pub extern "C" fn theo_sim_known_gods(handle: *const TheoSim, player: u8) -> u32 {
    sim(handle).and_then(|s| s.session.world().player(PlayerId(player))).map_or(0, |p| p.known_gods)
}

/// God `player`'s creature domain, or `THEO_NO_DOMAIN` if it has not
/// chosen one (or there is no such player).
#[no_mangle]
pub extern "C" fn theo_sim_domain(handle: *const TheoSim, player: u8) -> u32 {
    sim(handle)
        .and_then(|s| s.session.world().player(PlayerId(player)))
        .and_then(|p| p.domain)
        .map_or(THEO_NO_DOMAIN, |d| d.0 as u32)
}

/// God `player`'s faith: what its powers cost. 0 for an unknown player.
#[no_mangle]
pub extern "C" fn theo_sim_faith(handle: *const TheoSim, player: u8) -> u32 {
    sim(handle).and_then(|s| s.session.world().player(PlayerId(player))).map_or(0, |p| p.faith)
}

#[no_mangle]
pub extern "C" fn theo_sim_tribe_count(handle: *const TheoSim) -> u32 {
    sim(handle).map_or(0, |s| s.session.world().tribes.len() as u32)
}

/// Copies up to `capacity` tribes, in id order, into `out`. Returns the
/// number written. `theo_sim_tribe_count` sizes the buffer.
#[no_mangle]
pub extern "C" fn theo_sim_copy_tribes(handle: *const TheoSim, out: *mut TheoTribe, capacity: u32) -> u32 {
    let (Some(s), false) = (sim(handle), out.is_null()) else { return 0 };
    let world = s.session.world();
    let census = world.census();
    let n = world.tribes.len().min(capacity as usize);
    // SAFETY: out is non-null with room for `capacity` >= n structs.
    let dst = unsafe { std::slice::from_raw_parts_mut(out, n) };
    let mut faith = vec![(0u32, 0u32, 0u32); world.tribes.len()];
    for v in &world.villagers {
        let f = &mut faith[v.tribe.0 as usize];
        f.0 += 1;
        if v.god.is_god() && v.god == world.tribes[v.tribe.0 as usize].patron {
            f.1 += 1;
            f.2 += v.faith as u32;
        }
    }
    for (d, t) in dst.iter_mut().zip(&world.tribes) {
        let capital = t.capital().map_or((0, 0), |c| c.hearth);
        let (people, loyal, belief) = faith[t.id.0 as usize];
        let raid = t.last_raid;
        *d = TheoTribe {
            id: t.id.0,
            patron: t.patron.0 as u32,
            species: t.species.0 as u32,
            population: census.tribe_people[t.id.0 as usize],
            settlements: t.settlements.len() as u32,
            housing: t.housing,
            food: t.stockpile.food,
            wood: t.stockpile.wood,
            stone: t.stockpile.stone,
            capital_x: capital.0,
            capital_y: capital.1,
            boldness: t.temperament.boldness,
            devotion: t.temperament.devotion,
            omen: t.omen.map_or(0, |o| if o.heeded { 1 } else { 2 }),
            _reserved: 0,
            omen_region: t.omen.map_or(THEO_NO_REGION, |o| o.region.0),
            mean_faith: (belief / people.max(1)) as u8,
            loyal_percent: (loyal * 100 / people.max(1)) as u8,
            image: t.image.map_or(0, |s| s as u8 + 1),
            dream: t.dream.map_or(0, |d| match d.outcome {
                Outcome::Pending => 1,
                Outcome::True => 2,
                Outcome::False => 3,
                Outcome::Unchecked => 4,
            }),
            dream_symbol: t.dream.map_or(0, |d| d.symbol as u8),
            dream_meaning: t.dream.map_or(0, |d| d.meaning as u8),
            raid: raid.map_or(0, |r| if r.won { 1 } else { 2 }),
            stores: t.stores.min(255) as u8,
            raid_target: raid.map_or(THEO_NO_TRIBE, |r| r.target.0),
            raid_tick: raid.map_or(0, |r| r.tick.min(u32::MAX as u64) as u32),
            raid_loot: raid.map_or(0, |r| r.loot),
            raid_raiders: raid.map_or(0, |r| r.raiders.min(u16::MAX as u32) as u16),
            raid_defenders: raid.map_or(0, |r| r.defenders.min(u16::MAX as u32) as u16),
            raid_raiders_lost: raid.map_or(0, |r| r.raiders_lost.min(u16::MAX as u32) as u16),
            raid_defenders_lost: raid.map_or(0, |r| r.defenders_lost.min(u16::MAX as u32) as u16),
        };
    }
    n as u32
}

/// Settlements in the whole world (one per owned region).
#[no_mangle]
pub extern "C" fn theo_sim_settlement_count(handle: *const TheoSim) -> u32 {
    sim(handle).map_or(0, |s| s.session.world().tribes.iter().map(|t| t.settlements.len() as u32).sum())
}

/// Copies up to `capacity` settlements into `out`, tribe by tribe in
/// founding order. Returns the number written.
#[no_mangle]
pub extern "C" fn theo_sim_copy_settlements(
    handle: *const TheoSim,
    out: *mut TheoSettlement,
    capacity: u32,
) -> u32 {
    let (Some(s), false) = (sim(handle), out.is_null()) else { return 0 };
    let all = s.session.world().tribes.iter().flat_map(|t| t.settlements.iter().map(move |st| (t.id, st)));
    let mut n = 0usize;
    for (tribe, st) in all.take(capacity as usize) {
        let settlement = TheoSettlement {
            tribe: tribe.0,
            region: st.region.0,
            hearth_x: st.hearth.0,
            hearth_y: st.hearth.1,
        };
        // SAFETY: out is non-null with room for `capacity` > n structs.
        unsafe { out.add(n).write(settlement) };
        n += 1;
    }
    n as u32
}

/// Copies up to `capacity` villagers into `out`. Returns the number written.
/// Call `theo_sim_get_stats` for the population to size the buffer.
#[no_mangle]
pub extern "C" fn theo_sim_copy_villagers(
    handle: *const TheoSim,
    out: *mut TheoVillager,
    capacity: u32,
) -> u32 {
    let (Some(s), false) = (sim(handle), out.is_null()) else { return 0 };
    let villagers = &s.session.world().villagers;
    let n = villagers.len().min(capacity as usize);
    // SAFETY: out is non-null with room for `capacity` >= n structs.
    let dst = unsafe { std::slice::from_raw_parts_mut(out, n) };
    for (d, v) in dst.iter_mut().zip(villagers) {
        let (next_x, next_y) = v.next_tile();
        *d = TheoVillager {
            id: v.id,
            x: v.x,
            y: v.y,
            next_x,
            next_y,
            step_permille: v.step_progress_permille(),
            activity: v.activity as u8,
            carrying: v.carrying.map_or(0, |(r, _)| r as u8 + 1),
            species: v.species.0,
            task: v.task as u8,
            tribe: v.tribe.0,
        };
    }
    n as u32
}

/// Divine power for god `player`: a new villager at (or near) a tile, on
/// the next tick. The sim may refuse it; see `theo_sim_last_rejection`.
#[no_mangle]
pub extern "C" fn theo_sim_cmd_spawn_villager(handle: *mut TheoSim, player: u8, x: i32, y: i32) {
    if let Some(s) = sim_mut(handle) {
        s.session.submit(PlayerId(player), Command::SpawnVillager { x, y });
    }
}

/// Divine power for god `player`: nearby grass turns into berry bushes, on
/// the next tick. The sim may refuse it; see `theo_sim_last_rejection`.
#[no_mangle]
pub extern "C" fn theo_sim_cmd_bless(handle: *mut TheoSim, player: u8, x: i32, y: i32) {
    if let Some(s) = sim_mut(handle) {
        s.session.submit(PlayerId(player), Command::Bless { x, y });
    }
}

/// Divine power for god `player`: an omen over the region at a tile, on the
/// next tick. Each tribe following that god heeds it or not, by its
/// devotion; a heeding tribe tries to settle toward that region. The sim
/// may refuse it; see `theo_sim_last_rejection`.
#[no_mangle]
pub extern "C" fn theo_sim_cmd_omen(handle: *mut TheoSim, player: u8, x: i32, y: i32) {
    if let Some(s) = sim_mut(handle) {
        s.session.submit(PlayerId(player), Command::Omen { x, y });
    }
}

/// Divine power for god `player`: a dream sent to person `person` (a
/// villager id): `symbol` 0..=7 (wolf, heron, serpent, stag, owl, bear,
/// salmon, beetle), a place (x, y) and `meaning` 0 food, 1 settle, 2 danger.
/// Costs 20 faith. The person may not believe it; if they do, some go to see
/// whether it is true. The sim may refuse it; see `theo_sim_last_rejection`.
#[no_mangle]
pub extern "C" fn theo_sim_cmd_dream(
    handle: *mut TheoSim,
    player: u8,
    person: u32,
    x: i32,
    y: i32,
    symbol: u8,
    meaning: u8,
) {
    if let Some(s) = sim_mut(handle) {
        s.session.submit(PlayerId(player), Command::Dream { person, x, y, symbol, meaning });
    }
}

/// God `player` chooses its creature domain (`theo_domain_info` lists
/// them). Once per god, and free. The sim may refuse it.
#[no_mangle]
pub extern "C" fn theo_sim_cmd_choose_domain(handle: *mut TheoSim, player: u8, domain: u8) {
    if let Some(s) = sim_mut(handle) {
        s.session.submit(PlayerId(player), Command::ChooseDomain { domain });
    }
}

/// Minor miracle for god `player`: a creature of its domain tries to lead
/// person `person` (a villager id) to food at (x, y), within the domain's
/// reach of them. Costs the domain's guide cost. The person may not follow.
#[no_mangle]
pub extern "C" fn theo_sim_cmd_guide(handle: *mut TheoSim, player: u8, person: u32, x: i32, y: i32) {
    if let Some(s) = sim_mut(handle) {
        s.session.submit(PlayerId(player), Command::Guide { person, x, y });
    }
}

/// How many creature domains exist. Ids run from 0 to this, less one.
#[no_mangle]
pub extern "C" fn theo_domain_count() -> u32 {
    DOMAINS.len() as u32
}

/// Writes domain `id` into `out`. Returns 1, or 0 (writing nothing) for an
/// unknown id or a null `out`.
#[no_mangle]
pub extern "C" fn theo_domain_info(id: u32, out: *mut TheoDomain) -> u32 {
    let Some(d) = DOMAINS.get(id as usize) else { return 0 };
    if out.is_null() {
        return 0;
    }
    let mut name = [0u8; 16];
    let bytes = d.name.as_bytes();
    let n = bytes.len().min(name.len() - 1);
    name[..n].copy_from_slice(&bytes[..n]);
    let info = TheoDomain {
        name,
        guide_cost: d.guide_cost,
        reach: d.reach as u32,
        lure: d.lure,
        finds: match d.finds {
            Finds::Berries => 0,
            Finds::Shore => 1,
            Finds::Grubs => 2,
        },
        symbols: d.symbols.iter().fold(0, |m, s| m | 1 << *s as u32),
    };
    // SAFETY: out is non-null and points to a TheoDomain the caller owns.
    unsafe { out.write(info) };
    1
}

/// People who believe in god `player`, wherever they live.
#[no_mangle]
pub extern "C" fn theo_sim_believers(handle: *const TheoSim, player: u8) -> u32 {
    sim(handle).map_or(0, |s| {
        s.session.world().villagers.iter().filter(|v| v.god == PlayerId(player)).count() as u32
    })
}

/// The id of the person nearest tile (x, y) within `radius` tiles (in both
/// directions), or 0 if nobody is there. For clicking on people.
#[no_mangle]
pub extern "C" fn theo_sim_person_near(handle: *const TheoSim, x: i32, y: i32, radius: i32) -> u32 {
    let Some(s) = sim(handle) else { return 0 };
    let r = radius.clamp(0, 64);
    s.session
        .world()
        .villagers
        .iter()
        .filter(|v| (v.x - x).abs() <= r && (v.y - y).abs() <= r)
        .min_by_key(|v| ((v.x - x).abs() + (v.y - y).abs(), v.id))
        .map_or(0, |v| v.id)
}

/// Writes everything about person `id` to `out`. Returns 1 if they are
/// alive, 0 if not (or on a null pointer).
#[no_mangle]
pub extern "C" fn theo_sim_person(handle: *const TheoSim, id: u32, out: *mut TheoPerson) -> u8 {
    let (Some(s), false) = (sim(handle), out.is_null()) else { return 0 };
    let Some(v) = s.session.world().villagers.iter().find(|v| v.id == id) else { return 0 };
    let p = &v.personality;
    let person = TheoPerson {
        id: v.id,
        tribe: v.tribe.0,
        god: v.god.0,
        faith: v.faith,
        species: v.species.0,
        archetype: p.archetype() as u8,
        traits: p.traits,
        nature: p.nature,
        quirks: p.quirks,
        age: v.age,
        lifespan: v.lifespan,
        parents: v.parents,
        hunger: (v.hunger / theomachy_sim::HUNGER_SCALE).min(u16::MAX as u32) as u16,
        fatigue: v.fatigue,
        loneliness: v.loneliness,
        pray_urge: v.pray_urge,
        activity: v.activity as u8,
        task: v.task as u8,
        _reserved: [0; 2],
        x: v.x,
        y: v.y,
    };
    // SAFETY: out is non-null and points to a caller-owned TheoPerson.
    unsafe { out.write(person) };
    1
}

/// Writes the most recently refused command to `out`. Returns 1 if there is
/// one, 0 if nothing has been refused yet. `TheoStats.rejected_commands`
/// tells you when a new one arrives.
#[no_mangle]
pub extern "C" fn theo_sim_last_rejection(handle: *const TheoSim, out: *mut TheoRejection) -> u8 {
    let (Some(s), false) = (sim(handle), out.is_null()) else { return 0 };
    let Some(r) = s.session.recent_rejections().last() else { return 0 };
    let rejection = TheoRejection {
        tick: r.input.tick,
        seq: r.input.seq,
        player: r.input.player.0,
        reason: r.reason as u8,
        command: match r.input.command {
            Command::SpawnVillager { .. } => 1,
            Command::Bless { .. } => 2,
            Command::Omen { .. } => 3,
            Command::Dream { .. } => 4,
            Command::ChooseDomain { .. } => 5,
            Command::Guide { .. } => 6,
        },
        _reserved: 0,
    };
    // SAFETY: out is non-null and points to a caller-owned TheoRejection.
    unsafe { out.write(rejection) };
    1
}

/// Writes the game so far as a replay file into `out` if it fits in
/// `capacity` bytes. Always returns the replay's full size: call once with a
/// null buffer to learn the size, then again with a buffer that large.
/// `theomachy-headless --replay FILE` plays it back and checks every hash.
#[no_mangle]
pub extern "C" fn theo_sim_save_replay(handle: *const TheoSim, out: *mut u8, capacity: u32) -> u32 {
    let Some(s) = sim(handle) else { return 0 };
    copy_out(&s.session.replay().to_bytes(), out, capacity)
}

fn copy_out(bytes: &[u8], out: *mut u8, capacity: u32) -> u32 {
    if !out.is_null() && bytes.len() <= capacity as usize {
        // SAFETY: out is non-null with room for `capacity` >= len bytes.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
    }
    bytes.len() as u32
}

/// Writes a save of the world into `out` if it fits in `capacity` bytes.
/// Always returns the save's full size: call once with a null buffer to learn
/// the size, then again with a buffer that large.
#[no_mangle]
pub extern "C" fn theo_sim_save(handle: *const TheoSim, out: *mut u8, capacity: u32) -> u32 {
    let Some(s) = sim(handle) else { return 0 };
    copy_out(&s.session.save(), out, capacity)
}

/// Creates a world from save bytes. Returns null if they are not a valid save
/// for this build (wrong file, unsupported format or sim version, or damaged).
/// The loaded game starts unpaused at speed 1; set the pace again if needed.
#[no_mangle]
pub extern "C" fn theo_sim_load(bytes: *const u8, len: u32) -> *mut TheoSim {
    if bytes.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: bytes is non-null and points to `len` caller-owned bytes.
    let slice = unsafe { std::slice::from_raw_parts(bytes, len as usize) };
    match Session::load(slice) {
        Ok(session) => TheoSim::boxed(session),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Fingerprint of the full simulation state, for desync detection.
#[no_mangle]
pub extern "C" fn theo_sim_state_hash(handle: *const TheoSim) -> u64 {
    sim(handle).map_or(0, |s| s.session.world().state_hash())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    #[test]
    fn struct_layouts_match_the_csharp_side() {
        // TheomachyNative.cs relies on these exact sizes.
        assert_eq!(std::mem::size_of::<TheoStats>(), 112);
        assert_eq!(std::mem::size_of::<TheoVillager>(), 32);
        assert_eq!(std::mem::size_of::<TheoRejection>(), 16);
        assert_eq!(std::mem::size_of::<TheoRegion>(), 36);
        assert_eq!(std::mem::size_of::<TheoTribe>(), 80);
        assert_eq!(std::mem::size_of::<TheoPerson>(), 68);
        assert_eq!(std::mem::size_of::<TheoSettlement>(), 16);
        assert_eq!(std::mem::size_of::<TheoSpecies>(), 44);
        assert_eq!(std::mem::size_of::<TheoDomain>(), 36);
    }

    #[test]
    fn null_handles_are_harmless() {
        let null = ptr::null_mut();
        assert_eq!(theo_sim_advance(null, 1_000_000), 0);
        theo_sim_step(null, 10);
        theo_sim_set_paused(null, 1);
        theo_sim_cmd_bless(null, 0, 0, 0);
        assert_eq!(theo_sim_get_stats(null, ptr::null_mut()), 0);
        assert_eq!(theo_sim_last_rejection(null, ptr::null_mut()), 0);
        assert_eq!(theo_sim_save_replay(null, ptr::null_mut(), 0), 0);
        assert_eq!(theo_sim_copy_terrain(null, ptr::null_mut(), 0), 0);
        assert_eq!(theo_sim_copy_tile_regions(null, ptr::null_mut(), 0), 0);
        assert_eq!(theo_sim_copy_regions(null, ptr::null_mut(), 0), 0);
        assert_eq!(theo_sim_region_count(null), 0);
        assert_eq!(theo_sim_tribe_count(null), 0);
        assert_eq!(theo_sim_copy_tribes(null, ptr::null_mut(), 0), 0);
        assert_eq!(theo_sim_settlement_count(null), 0);
        assert_eq!(theo_sim_copy_settlements(null, ptr::null_mut(), 0), 0);
        theo_sim_cmd_omen(null, 0, 0, 0);
        assert_eq!(theo_sim_known_gods(null, 0), 0);
        assert_eq!(theo_sim_faith(null, 0), 0);
        assert_eq!(theo_sim_believers(null, 0), 0);
        assert_eq!(theo_sim_person_near(null, 0, 0, 1), 0);
        assert_eq!(theo_sim_person(null, 1, ptr::null_mut()), 0);
        theo_sim_cmd_dream(null, 0, 1, 0, 0, 0, 0);
        theo_sim_destroy(null);
    }

    #[test]
    fn round_trip_through_the_c_api() {
        let h = theo_sim_create(42, 64, 64);
        assert_eq!(theo_sim_map_width(h), 64);

        let mut stats = TheoStats::default();
        assert_eq!(theo_sim_get_stats(h, &mut stats), 1);
        assert_eq!(stats.tick, 0);
        assert_eq!(stats.speed, 1);

        assert_eq!(theo_sim_advance(h, 1_000_000), 10);
        theo_sim_set_speed(h, 5);
        assert_eq!(theo_sim_advance(h, 100_000), 16);
        theo_sim_set_paused(h, 1);
        assert_eq!(theo_sim_advance(h, 1_000_000), 0);

        let mut terrain = vec![0u8; 64 * 64];
        assert_eq!(theo_sim_copy_terrain(h, terrain.as_mut_ptr(), terrain.len() as u32), 4096);
        assert!(terrain.iter().all(|&t| t <= 4));

        // Regions: every land tile has one, water none, and the counts add up.
        assert!(theo_sim_island_count(h) >= 1);
        let region_count = theo_sim_region_count(h);
        assert!(region_count >= theo_sim_island_count(h));
        let mut tile_regions = vec![0u32; 64 * 64];
        assert_eq!(theo_sim_copy_tile_regions(h, tile_regions.as_mut_ptr(), 4096), 4096);
        let mut regions = vec![TheoRegion::default(); region_count as usize];
        assert_eq!(theo_sim_copy_regions(h, regions.as_mut_ptr(), region_count), region_count);
        for (t, r) in terrain.iter().zip(&tile_regions) {
            assert_eq!(*t == 0, *r == THEO_NO_REGION);
        }
        let land: u32 = regions.iter().map(|r| r.land_tiles).sum();
        assert_eq!(land as usize, terrain.iter().filter(|&&t| t != 0).count());

        theo_sim_get_stats(h, &mut stats);
        let people: u32 = regions.iter().map(|r| r.population).sum();
        assert_eq!(people, stats.population);
        let mut villagers = vec![TheoVillager::default(); stats.population as usize];
        let n = theo_sim_copy_villagers(h, villagers.as_mut_ptr(), villagers.len() as u32);
        assert_eq!(n, stats.population);

        let (mut hx, mut hy) = (0, 0);
        assert_eq!(theo_sim_home(h, &mut hx, &mut hy), 1);
        theo_sim_cmd_spawn_villager(h, 0, hx, hy);
        theo_sim_step(h, 1);
        let mut after = TheoStats::default();
        theo_sim_get_stats(h, &mut after);
        assert!(after.population > stats.population);
        assert_eq!(after.player_count, 1);
        assert_ne!(theo_sim_state_hash(h), 0);

        // A command from a god who isn't in the match is refused.
        let mut rejection = TheoRejection::default();
        assert_eq!(theo_sim_last_rejection(h, &mut rejection), 0);
        theo_sim_cmd_bless(h, 5, 32, 32);
        theo_sim_step(h, 1);
        theo_sim_get_stats(h, &mut after);
        assert_eq!(after.rejected_commands, 1);
        assert_eq!(theo_sim_last_rejection(h, &mut rejection), 1);
        assert_eq!((rejection.player, rejection.reason, rejection.command), (5, 1, 2));

        // The replay plays back to the same hash.
        let size = theo_sim_save_replay(h, ptr::null_mut(), 0);
        let mut replay = vec![0u8; size as usize];
        assert_eq!(theo_sim_save_replay(h, replay.as_mut_ptr(), size), size);
        let report = theomachy_sim::Replay::from_bytes(&replay).unwrap().play();
        assert!(report.matches());
        assert_eq!(report.end_hash, theo_sim_state_hash(h));
        assert_eq!(theo_sim_version(), SIM_VERSION);

        let size = theo_sim_save(h, ptr::null_mut(), 0);
        let mut save = vec![0u8; size as usize];
        assert_eq!(theo_sim_save(h, save.as_mut_ptr(), size), size);
        let loaded = theo_sim_load(save.as_ptr(), size);
        assert!(!loaded.is_null());
        assert_eq!(theo_sim_state_hash(loaded), theo_sim_state_hash(h));
        assert!(theo_sim_load(save.as_ptr(), 3).is_null());

        theo_sim_destroy(loaded);
        theo_sim_destroy(h);

        // Species info: every id answers, names are zero-terminated.
        assert_eq!(theo_species_count(), 7);
        let mut info = TheoSpecies::default();
        assert_eq!(theo_species_info(1, &mut info), 1);
        assert_eq!(&info.name[..7], b"Sauran\0");
        assert_eq!(theo_species_info(7, &mut info), 0);
        assert_eq!(theo_species_info(0, std::ptr::null_mut()), 0);

        // Domains: listed, chosen once.
        assert_eq!(theo_domain_count(), 5);
        let mut dom = TheoDomain::default();
        assert_eq!(theo_domain_info(0, &mut dom), 1);
        assert_eq!(&dom.name[..6], b"Swarm\0");
        assert_eq!(theo_domain_info(5, &mut dom), 0);
        let d = theo_sim_create(3, 32, 32);
        assert_eq!(theo_sim_domain(d, 0), THEO_NO_DOMAIN);
        theo_sim_cmd_choose_domain(d, 0, 2);
        theo_sim_step(d, 1);
        assert_eq!(theo_sim_domain(d, 0), 2);
        theo_sim_cmd_choose_domain(d, 0, 1);
        theo_sim_step(d, 1);
        assert_eq!(theo_sim_last_rejection(d, &mut rejection), 1);
        assert_eq!(rejection.command, 5);
        assert_eq!(theo_sim_domain(d, 0), 2);
        theo_sim_destroy(d);

        // The domain opening: nobody believes in any god yet.
        let o = theo_sim_create_match_opening(5, 96, 96, 1, 1);
        let mut tribes = vec![TheoTribe::default(); 2];
        assert_eq!(theo_sim_copy_tribes(o, tribes.as_mut_ptr(), 2), 2);
        assert_eq!((tribes[0].patron, tribes[1].patron), (THEO_NO_GOD as u32, THEO_NO_GOD as u32));
        assert_eq!(theo_sim_believers(o, 0), 0);
        theo_sim_destroy(o);

        let m = theo_sim_create_match(1, 32, 32, 50);
        theo_sim_get_stats(m, &mut stats);
        assert_eq!(stats.player_count, 32);
        theo_sim_destroy(m);

        // Two gods, two tribes, each owning its capital region.
        let m = theo_sim_create_match(5, 96, 96, 1);
        theo_sim_get_stats(m, &mut stats);
        assert_eq!(stats.tribe_count, 2);
        let mut tribes = vec![TheoTribe::default(); 2];
        assert_eq!(theo_sim_copy_tribes(m, tribes.as_mut_ptr(), 2), 2);
        assert_eq!((tribes[0].patron, tribes[1].patron), (0, 1));
        assert_eq!((tribes[0].species, tribes[1].species), (0, 1));
        let count = theo_sim_settlement_count(m);
        let mut settlements = vec![TheoSettlement::default(); count as usize];
        assert_eq!(theo_sim_copy_settlements(m, settlements.as_mut_ptr(), count), 2);
        let regions_n = theo_sim_region_count(m);
        let mut regions = vec![TheoRegion::default(); regions_n as usize];
        theo_sim_copy_regions(m, regions.as_mut_ptr(), regions_n);
        for st in &settlements {
            assert_eq!(regions[st.region as usize].owner, st.tribe);
        }
        assert_eq!(regions.iter().filter(|r| r.owner != THEO_NO_TRIBE).count(), 2);
        let mut villagers = vec![TheoVillager::default(); 16];
        let n = theo_sim_copy_villagers(m, villagers.as_mut_ptr(), 16);
        assert!(villagers[..n as usize].iter().any(|v| v.tribe == 1 && v.species == 1));
        // An omen over the capital is accepted.
        theo_sim_cmd_omen(m, 0, tribes[0].capital_x, tribes[0].capital_y);
        theo_sim_step(m, 1);
        assert_eq!(theo_sim_last_rejection(m, &mut rejection), 0);
        theo_sim_copy_tribes(m, tribes.as_mut_ptr(), 2);
        assert_ne!(tribes[0].omen, 0);
        assert_eq!(theo_sim_known_gods(m, 0), 0, "the two tribes start far apart");
        assert_eq!(theo_sim_known_gods(m, 9), 0);
        assert!(theo_sim_faith(m, 0) > 0);
        assert_eq!(theo_sim_believers(m, 0), tribes[0].population);

        // Click a person at the capital and read their card.
        let id = theo_sim_person_near(m, tribes[0].capital_x, tribes[0].capital_y, 3);
        assert_ne!(id, 0);
        let mut person = TheoPerson::default();
        assert_eq!(theo_sim_person(m, id, &mut person), 1);
        assert_eq!(person.id, id);
        assert!(person.traits.iter().all(|&t| t <= 100));
        assert_eq!(theo_sim_person(m, 0, &mut person), 0);

        // A dream to them about their own hearth is accepted; one with an
        // unknown symbol is refused.
        theo_sim_cmd_dream(m, 0, id, tribes[0].capital_x, tribes[0].capital_y, 1, 0);
        theo_sim_step(m, 1);
        assert_eq!(theo_sim_last_rejection(m, &mut rejection), 0);
        theo_sim_cmd_dream(m, 0, id, tribes[0].capital_x, tribes[0].capital_y, 42, 0);
        theo_sim_step(m, 1);
        assert_eq!(theo_sim_last_rejection(m, &mut rejection), 1);
        assert_eq!((rejection.reason, rejection.command), (10, 4));
        theo_sim_destroy(m);
    }
}
