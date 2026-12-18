//! Runs the simulation with no Unity attached.
//!
//! Today this is a debugging, balancing and replay tool: run thousands of
//! ticks in a second, print the village's progress and the state hash, record
//! a replay, or play one back and check it. Later it grows into the dedicated
//! multiplayer server: the same `Session`, a network layer that collects
//! every god's `Input`s, and the server's own `Clock` deciding when ticks
//! happen.
//!
//! Usage:
//!   theomachy-headless [--seed N] [--ticks N] [--size N] [--ai-gods N]
//!                      [--scripted] [--record FILE] [--map] [--regions] [--tribes]
//!   theomachy-headless --replay FILE [--map] [--regions] [--tribes]
//!
//! `--scripted` makes every god issue a few commands on a fixed schedule, so
//! a recording exercises inputs, ordering and validation. `--replay` plays a
//! replay file and exits with status 1 if any hash differs from the recording.
//! `--regions` prints the region map (one letter per region, cycling) and the
//! most crowded regions at the end, for tuning the overpopulated modifier.
//! `--tribes` prints every tribe at the end: its god, species, people,
//! regions, stockpile, temperament and omen. On `--map`, hearths show their
//! tribe's number.

use theomachy_sim::rng::Rng;
use theomachy_sim::{Command, GameSetup, PlayerId, Replay, Session, Terrain, Tribe, World, SIM_VERSION};

/// How hearths are marked on the `--map`, by tribe id.
const TRIBE_MARKS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";

/// Ticks between scripted commands.
const SCRIPT_INTERVAL: u64 = 250;

struct Options {
    seed: u64,
    ticks: u64,
    size: u32,
    ai_gods: usize,
    scripted: bool,
    record: Option<String>,
    replay: Option<String>,
    show_map: bool,
    show_regions: bool,
    show_tribes: bool,
}

fn main() {
    let opts = parse_args();
    if let Some(path) = &opts.replay {
        play_replay(path, opts.show_map, opts.show_regions, opts.show_tribes);
    } else {
        run(&opts);
    }
}

fn run(opts: &Options) {
    let setup = GameSetup::with_ai_gods(opts.seed, opts.size, opts.size, opts.ai_gods);
    let mut session = Session::new(setup);
    let world = session.world();
    println!(
        "sim version {SIM_VERSION}, seed {}, {}x{} map, {} island(s), {} region(s), {} god(s), {} tribe(s)",
        opts.seed,
        world.map.width,
        world.map.height,
        world.map.islands.len(),
        world.map.regions.len(),
        world.players.len(),
        world.tribes.len()
    );
    print_header();
    // The script's choices come from their own generator, never the world's.
    let mut script_rng = Rng::new(opts.seed ^ 0x5C21_9700);
    let report_every = (opts.ticks / 10).max(1);
    for _ in 0..opts.ticks {
        if opts.scripted && session.world().tick % SCRIPT_INTERVAL == 0 {
            issue_scripted_commands(&mut session, &mut script_rng);
        }
        session.step();
        if session.world().tick % report_every == 0 {
            print_row(session.world());
        }
    }
    let replay = session.replay();
    println!("rejected inputs {}", session.rejected_total());
    println!("state hash {:016x}", replay.end_hash);

    if let Some(path) = &opts.record {
        std::fs::write(path, replay.to_bytes())
            .unwrap_or_else(|e| fail(&format!("cannot write {path}: {e}")));
        println!("recorded {} inputs over {} ticks to {path}", replay.inputs.len(), replay.end_tick);
    }
    if opts.show_map {
        print_map(session.world());
    }
    if opts.show_regions {
        print_regions(session.world());
    }
    if opts.show_tribes {
        print_tribes(session.world());
    }
}

/// Every god blesses a random tile and creates a villager near its own
/// tribe's capital; now and then it also tries to create one somewhere
/// random, and sends its tribes an omen about a random place. Some of these are refused (water, another tribe's land), which is
/// on purpose: refusals must replay identically too.
fn issue_scripted_commands(session: &mut Session, rng: &mut Rng) {
    let (w, h) = (session.world().map.width, session.world().map.height);
    for i in 0..session.world().players.len() as u8 {
        let god = PlayerId(i);
        let (x, y) = (rng.below(w) as i32, rng.below(h) as i32);
        session.submit(god, Command::Bless { x, y });
        let capital = session.world().followers(god).find_map(|t| t.capital()).map(|c| c.hearth);
        if let Some((hx, hy)) = capital {
            let (dx, dy) = (rng.below(7) as i32 - 3, rng.below(7) as i32 - 3);
            session.submit(god, Command::SpawnVillager { x: hx + dx, y: hy + dy });
        }
        if rng.chance(1, 4) {
            let (x, y) = (rng.below(w) as i32, rng.below(h) as i32);
            session.submit(god, Command::SpawnVillager { x, y });
        }
        if rng.chance(1, 3) {
            let (x, y) = (rng.below(w) as i32, rng.below(h) as i32);
            session.submit(god, Command::Omen { x, y });
        }
    }
}

fn play_replay(path: &str, show_map: bool, show_regions: bool, show_tribes: bool) {
    let bytes = std::fs::read(path).unwrap_or_else(|e| fail(&format!("cannot read {path}: {e}")));
    let replay = Replay::from_bytes(&bytes).unwrap_or_else(|e| fail(&format!("{path}: {e}")));
    let s = &replay.setup;
    println!(
        "replay {path}: sim version {}, seed {}, {}x{} map, {} god(s), {} inputs, {} ticks",
        replay.sim_version,
        s.seed,
        s.width,
        s.height,
        s.players.len(),
        replay.inputs.len(),
        replay.end_tick
    );
    print_header();
    let report_every = (replay.end_tick / 10).max(1);
    let mut last = None;
    let report = replay.play_with(|world| {
        if world.tick % report_every == 0 {
            print_row(world);
        }
        if (show_map || show_regions || show_tribes) && world.tick == replay.end_tick {
            last = Some(world.clone());
        }
    });
    println!(
        "checked {} checkpoints, {} inputs refused, final hash {:016x}",
        report.checkpoints_checked, report.rejected_inputs, report.end_hash
    );
    if let Some(world) = last {
        if show_map {
            print_map(&world);
        }
        if show_regions {
            print_regions(&world);
        }
        if show_tribes {
            print_tribes(&world);
        }
    }
    match report.first_divergence {
        None => println!("OK: replay matches the recording"),
        Some(d) => {
            eprintln!(
                "DESYNC: first difference by tick {}: expected {:016x}, got {:016x}",
                d.tick, d.expected, d.actual
            );
            std::process::exit(1);
        }
    }
}

fn print_header() {
    println!(
        "{:>7} {:>5} {:>7} {:>6} {:>6} {:>6} {:>6} {:>6}  people/regions per tribe",
        "tick", "pop", "housing", "food", "wood", "stone", "births", "deaths"
    );
}

/// World totals, then each tribe's people and regions.
fn print_row(world: &World) {
    let total = |f: fn(&Tribe) -> u32| world.tribes.iter().map(f).sum::<u32>();
    let census = world.census();
    let tribes: Vec<String> = world
        .tribes
        .iter()
        .map(|t| format!("{}/{}", census.tribe_people[t.id.0 as usize], t.settlements.len()))
        .collect();
    println!(
        "{:>7} {:>5} {:>7} {:>6} {:>6} {:>6} {:>6} {:>6}  {}",
        world.tick,
        world.population(),
        total(|t| t.housing),
        total(|t| t.stockpile.food),
        total(|t| t.stockpile.wood),
        total(|t| t.stockpile.stone),
        world.stats.births,
        world.stats.deaths,
        tribes.join(" ")
    );
}

/// One line per tribe: who it follows, what it is, what it has.
fn print_tribes(world: &World) {
    let census = world.census();
    let faith: Vec<String> = world.players.iter().map(|p| format!("god {}: {}", p.id.0, p.faith)).collect();
    println!("faith  {}", faith.join("  "));
    println!(
        "{:>5} {:>4} {:>7} {:>6} {:>7} {:>6} {:>6} {:>6} {:>5} {:>5}  omen",
        "tribe", "god", "species", "people", "regions", "food", "wood", "stone", "bold", "devot"
    );
    for t in &world.tribes {
        let omen = match t.omen {
            None => String::from("-"),
            Some(o) => format!("region {} {}", o.region.0, if o.heeded { "heeded" } else { "ignored" }),
        };
        println!(
            "{:>5} {:>4} {:>7} {:>6} {:>7} {:>6} {:>6} {:>6} {:>5} {:>5}  {omen}",
            t.id.0,
            t.patron.0,
            t.species.traits().name,
            census.tribe_people[t.id.0 as usize],
            t.settlements.len(),
            t.stockpile.food,
            t.stockpile.wood,
            t.stockpile.stone,
            t.temperament.boldness,
            t.temperament.devotion
        );
    }
}

fn print_map(world: &World) {
    for y in 0..world.map.height as i32 {
        let row: String = (0..world.map.width as i32)
            .map(|x| {
                // Hearths show their tribe's number (0-9, then letters).
                let hearth = world.tribes.iter().find(|t| t.settlements.iter().any(|s| s.hearth == (x, y)));
                if let Some(t) = hearth {
                    return TRIBE_MARKS[t.id.0 as usize % TRIBE_MARKS.len()] as char;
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

/// The region map, one letter per region (cycling through 52 letters), and
/// the five most crowded regions by residents per 100 land tiles, with
/// their owner and overpopulation level (0-3).
fn print_regions(world: &World) {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    for y in 0..world.map.height as i32 {
        let row: String = (0..world.map.width as i32)
            .map(|x| match world.map.region_at(x, y) {
                Some(r) => LETTERS[r.0 as usize % LETTERS.len()] as char,
                None => '~',
            })
            .collect();
        println!("{row}");
    }
    let census = world.census();
    let mut crowded: Vec<_> =
        world.map.regions.iter().map(|r| (r, census.residents[r.id.0 as usize])).collect();
    crowded.sort_by_key(|&(r, people)| (std::cmp::Reverse(people * 10_000 / r.land_tiles), r.id));
    println!(
        "{:>6} {:>6} {:>6} {:>6} {:>8} {:>6} {:>8}",
        "region", "island", "tiles", "people", "per 100", "owner", "crowding"
    );
    for (r, people) in crowded.into_iter().take(5) {
        let owner = world.region_owner[r.id.0 as usize].map_or(String::from("-"), |t| t.0.to_string());
        println!(
            "{:>6} {:>6} {:>6} {:>6} {:>8} {:>6} {:>8}",
            r.id.0,
            r.island.0,
            r.land_tiles,
            people,
            people * 100 / r.land_tiles,
            owner,
            census.crowding[r.id.0 as usize]
        );
    }
    println!("deaths from crowding {}", world.stats.crowding_deaths);
}

fn parse_args() -> Options {
    let mut opts = Options {
        seed: 12345,
        ticks: 5_000,
        size: 64,
        ai_gods: 0,
        scripted: false,
        record: None,
        replay: None,
        show_map: false,
        show_regions: false,
        show_tribes: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = || args.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or_else(|| usage());
        match arg.as_str() {
            "--seed" => opts.seed = number(),
            "--ticks" => opts.ticks = number(),
            "--size" => opts.size = number() as u32,
            "--ai-gods" => opts.ai_gods = number() as usize,
            "--scripted" => opts.scripted = true,
            "--map" => opts.show_map = true,
            "--regions" => opts.show_regions = true,
            "--tribes" => opts.show_tribes = true,
            "--record" => opts.record = Some(args.next().unwrap_or_else(|| usage())),
            "--replay" => opts.replay = Some(args.next().unwrap_or_else(|| usage())),
            _ => usage(),
        }
    }
    opts
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(2);
}

fn usage() -> ! {
    eprintln!(
        "usage: theomachy-headless [--seed N] [--ticks N] [--size N] [--ai-gods N] [--scripted] [--record FILE] [--map] [--regions] [--tribes]\n       \
         theomachy-headless --replay FILE [--map] [--regions] [--tribes]"
    );
    std::process::exit(2);
}
