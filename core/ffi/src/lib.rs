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

use theomachy_sim::{Command, World};

/// Bumped whenever a signature or struct layout here changes. The C# side
/// checks it at startup so a stale plugin binary fails with a clear message.
pub const THEO_ABI_VERSION: u32 = 2;

pub struct TheoSim {
    world: World,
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
    pub speed: u8,
    pub paused: u8,
    pub _reserved: [u8; 6],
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
    /// 0 idle, 1 walking, 2 gathering, 3 returning.
    pub activity: u8,
    /// 0 nothing, 1 food, 2 wood, 3 stone.
    pub carrying: u8,
    pub _reserved: [u8; 2],
}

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

/// Creates a world. Width and height are clamped to 16..=512.
#[no_mangle]
pub extern "C" fn theo_sim_create(seed: u64, width: u32, height: u32) -> *mut TheoSim {
    Box::into_raw(Box::new(TheoSim { world: World::new(seed, width, height) }))
}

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
    sim_mut(handle).map_or(0, |s| s.world.advance(elapsed_micros))
}

/// Runs exactly `ticks` ticks regardless of pause or speed.
#[no_mangle]
pub extern "C" fn theo_sim_step(handle: *mut TheoSim, ticks: u32) {
    if let Some(s) = sim_mut(handle) {
        for _ in 0..ticks {
            s.world.step();
        }
    }
}

#[no_mangle]
pub extern "C" fn theo_sim_set_paused(handle: *mut TheoSim, paused: u8) {
    if let Some(s) = sim_mut(handle) {
        s.world.clock.set_paused(paused != 0);
    }
}

/// Speed level 1 (slowest) to 5 (fastest); out-of-range values are clamped.
#[no_mangle]
pub extern "C" fn theo_sim_set_speed(handle: *mut TheoSim, speed: u8) {
    if let Some(s) = sim_mut(handle) {
        s.world.clock.set_speed(speed);
    }
}

#[no_mangle]
pub extern "C" fn theo_sim_get_stats(handle: *const TheoSim, out: *mut TheoStats) -> u8 {
    let (Some(s), false) = (sim(handle), out.is_null()) else { return 0 };
    let w = &s.world;
    let stats = TheoStats {
        tick: w.tick,
        population: w.population(),
        housing: w.housing,
        food: w.stockpile.food,
        wood: w.stockpile.wood,
        stone: w.stockpile.stone,
        births: w.stats.births,
        deaths: w.stats.deaths,
        houses: w.stats.houses,
        ticks_per_second: w.clock.ticks_per_second(),
        tick_alpha_permille: w.clock.alpha_permille(),
        speed: w.clock.speed(),
        paused: w.clock.paused() as u8,
        _reserved: [0; 6],
    };
    // SAFETY: out is non-null and points to caller-owned TheoStats.
    unsafe { out.write(stats) };
    1
}

#[no_mangle]
pub extern "C" fn theo_sim_map_width(handle: *const TheoSim) -> u32 {
    sim(handle).map_or(0, |s| s.world.map.width)
}

#[no_mangle]
pub extern "C" fn theo_sim_map_height(handle: *const TheoSim) -> u32 {
    sim(handle).map_or(0, |s| s.world.map.height)
}

/// Increases whenever any tile's terrain changes. Re-copy the map only when
/// this differs from the last value you saw.
#[no_mangle]
pub extern "C" fn theo_sim_map_revision(handle: *const TheoSim) -> u32 {
    sim(handle).map_or(0, |s| s.world.map.revision)
}

/// Writes the village home tile to `out_x`, `out_y`. Returns 1 on success.
#[no_mangle]
pub extern "C" fn theo_sim_home(handle: *const TheoSim, out_x: *mut i32, out_y: *mut i32) -> u8 {
    let (Some(s), false, false) = (sim(handle), out_x.is_null(), out_y.is_null()) else { return 0 };
    // SAFETY: both pointers are non-null and caller-owned.
    unsafe {
        out_x.write(s.world.home.0);
        out_y.write(s.world.home.1);
    }
    1
}

/// Copies one terrain byte per tile, row by row from (0, 0), into `out`
/// (which holds `capacity` bytes). Returns the number of bytes written.
#[no_mangle]
pub extern "C" fn theo_sim_copy_terrain(handle: *const TheoSim, out: *mut u8, capacity: u32) -> u32 {
    let (Some(s), false) = (sim(handle), out.is_null()) else { return 0 };
    let tiles = &s.world.map.tiles;
    let n = tiles.len().min(capacity as usize);
    // SAFETY: out is non-null with room for `capacity` >= n bytes.
    let dst = unsafe { std::slice::from_raw_parts_mut(out, n) };
    for (d, t) in dst.iter_mut().zip(tiles) {
        *d = t.terrain as u8;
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
    let villagers = &s.world.villagers;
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
            _reserved: [0; 2],
        };
    }
    n as u32
}

/// Divine power: queue a new villager at (or near) a tile.
#[no_mangle]
pub extern "C" fn theo_sim_cmd_spawn_villager(handle: *mut TheoSim, x: i32, y: i32) {
    if let Some(s) = sim_mut(handle) {
        s.world.queue(Command::SpawnVillager { x, y });
    }
}

/// Divine power: queue a blessing that turns nearby grass into berry bushes.
#[no_mangle]
pub extern "C" fn theo_sim_cmd_bless(handle: *mut TheoSim, x: i32, y: i32) {
    if let Some(s) = sim_mut(handle) {
        s.world.queue(Command::Bless { x, y });
    }
}

/// Writes a save of the world into `out` if it fits in `capacity` bytes.
/// Always returns the save's full size: call once with a null buffer to learn
/// the size, then again with a buffer that large.
#[no_mangle]
pub extern "C" fn theo_sim_save(handle: *const TheoSim, out: *mut u8, capacity: u32) -> u32 {
    let Some(s) = sim(handle) else { return 0 };
    let bytes = s.world.save();
    if !out.is_null() && bytes.len() <= capacity as usize {
        // SAFETY: out is non-null with room for `capacity` >= len bytes.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
    }
    bytes.len() as u32
}

/// Creates a world from save bytes. Returns null if they are not a valid save
/// for this build (wrong file, unsupported format version, or damaged).
#[no_mangle]
pub extern "C" fn theo_sim_load(bytes: *const u8, len: u32) -> *mut TheoSim {
    if bytes.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: bytes is non-null and points to `len` caller-owned bytes.
    let slice = unsafe { std::slice::from_raw_parts(bytes, len as usize) };
    match World::load(slice) {
        Ok(world) => Box::into_raw(Box::new(TheoSim { world })),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Fingerprint of the full simulation state, for desync detection.
#[no_mangle]
pub extern "C" fn theo_sim_state_hash(handle: *const TheoSim) -> u64 {
    sim(handle).map_or(0, |s| s.world.state_hash())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    #[test]
    fn struct_layouts_match_the_csharp_side() {
        // TheomachyNative.cs relies on these exact sizes.
        assert_eq!(std::mem::size_of::<TheoStats>(), 56);
        assert_eq!(std::mem::size_of::<TheoVillager>(), 28);
    }

    #[test]
    fn null_handles_are_harmless() {
        let null = ptr::null_mut();
        assert_eq!(theo_sim_advance(null, 1_000_000), 0);
        theo_sim_step(null, 10);
        theo_sim_set_paused(null, 1);
        theo_sim_cmd_bless(null, 0, 0);
        assert_eq!(theo_sim_get_stats(null, ptr::null_mut()), 0);
        assert_eq!(theo_sim_copy_terrain(null, ptr::null_mut(), 0), 0);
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

        theo_sim_get_stats(h, &mut stats);
        let mut villagers = vec![TheoVillager::default(); stats.population as usize];
        let n = theo_sim_copy_villagers(h, villagers.as_mut_ptr(), villagers.len() as u32);
        assert_eq!(n, stats.population);

        theo_sim_cmd_spawn_villager(h, 32, 32);
        theo_sim_step(h, 1);
        let mut after = TheoStats::default();
        theo_sim_get_stats(h, &mut after);
        assert!(after.population >= stats.population);
        assert_ne!(theo_sim_state_hash(h), 0);

        let size = theo_sim_save(h, ptr::null_mut(), 0);
        let mut save = vec![0u8; size as usize];
        assert_eq!(theo_sim_save(h, save.as_mut_ptr(), size), size);
        let loaded = theo_sim_load(save.as_ptr(), size);
        assert!(!loaded.is_null());
        assert_eq!(theo_sim_state_hash(loaded), theo_sim_state_hash(h));
        assert!(theo_sim_load(save.as_ptr(), 3).is_null());

        theo_sim_destroy(loaded);
        theo_sim_destroy(h);
    }
}
