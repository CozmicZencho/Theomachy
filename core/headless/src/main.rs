//! Runs the simulation with no Unity attached.
//!
//! Today this is a debugging and balancing tool: run thousands of ticks in a
//! second, print the village's progress and the state hash. Later it grows
//! into the dedicated multiplayer server: the same `World`, a network layer
//! that collects player `Command`s, and the server's own `Clock` deciding when
//! ticks happen.
//!
//! Usage: theomachy-headless [--seed N] [--ticks N] [--size N] [--map]

use theomachy_sim::{Terrain, World};

fn main() {
    let mut seed = 12345u64;
    let mut ticks = 5_000u64;
    let mut size = 64u32;
    let mut show_map = false;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().and_then(|v| v.parse::<u64>().ok());
        match arg.as_str() {
            "--seed" => seed = value().unwrap_or_else(|| usage()),
            "--ticks" => ticks = value().unwrap_or_else(|| usage()),
            "--size" => size = value().unwrap_or_else(|| usage()) as u32,
            "--map" => show_map = true,
            _ => usage(),
        }
    }

    let mut world = World::new(seed, size, size);
    println!("seed {seed}, {}x{} map, home at {:?}", world.map.width, world.map.height, world.home);
    println!(
        "{:>7} {:>5} {:>7} {:>6} {:>6} {:>6} {:>6} {:>6}",
        "tick", "pop", "housing", "food", "wood", "stone", "births", "deaths"
    );
    let report_every = (ticks / 10).max(1);
    for _ in 0..ticks {
        world.step();
        if world.tick % report_every == 0 {
            let s = &world.stockpile;
            println!(
                "{:>7} {:>5} {:>7} {:>6} {:>6} {:>6} {:>6} {:>6}",
                world.tick,
                world.population(),
                world.housing,
                s.food,
                s.wood,
                s.stone,
                world.stats.births,
                world.stats.deaths
            );
        }
    }
    println!("state hash {:016x}", world.state_hash());

    if show_map {
        print_map(&world);
    }
}

fn print_map(world: &World) {
    for y in 0..world.map.height as i32 {
        let row: String = (0..world.map.width as i32)
            .map(|x| {
                if (x, y) == world.home {
                    return 'H';
                }
                if world.villagers.iter().any(|v| (v.x, v.y) == (x, y)) {
                    return '@';
                }
                match world.map.get(x, y).map(|t| t.terrain) {
                    Some(Terrain::Water) => '~',
                    Some(Terrain::Grass) => '.',
                    Some(Terrain::Forest) => 'T',
                    Some(Terrain::Hills) => '^',
                    Some(Terrain::Berries) => '*',
                    None => ' ',
                }
            })
            .collect();
        println!("{row}");
    }
}

fn usage() -> ! {
    eprintln!("usage: theomachy-headless [--seed N] [--ticks N] [--size N] [--map]");
    std::process::exit(2);
}
