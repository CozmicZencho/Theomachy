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
//!                      [--scripted] [--record FILE] [--map] [--regions] [--tribes] [--people]
//!   theomachy-headless --replay FILE [--map] [--regions] [--tribes] [--people]
//!   theomachy-headless --bench [--seed N] [--ticks N] [--size N] [--ai-gods N]
//!                      [--budget-us N]
//!   theomachy-headless --domain-opening [any of the run options above]
//!   theomachy-headless --species-trial [--seed N] [--ticks N] [--size N] [--seeds N]
//!
//! `--scripted` makes every god issue a few commands on a fixed schedule, so
//! a recording exercises inputs, ordering and validation. `--replay` plays a
//! replay file and exits with status 1 if any hash differs from the recording.
//! `--regions` prints the region map (one letter per region, cycling) and the
//! most crowded regions at the end, for tuning the overpopulated modifier.
//! `--tribes` prints every tribe at the end: its god, species, people,
//! regions, stockpile, temperament and omen. On `--map`, hearths show their
//! tribe's number. `--people` prints, per tribe, its people's average
//! traits, their most common archetypes and how many carry each quirk.
//!
//! `--bench` is the performance benchmark CI runs: by default the largest
//! map (512x512) with 32 gods and their tribes, for 10,000 ticks with no
//! input. It reports ms/tick (mean, slowest tick, and the slowest second of
//! play at speed 5, i.e. 160 ticks in a row) and exits with status 1 when
//! the mean or the slowest second goes over `--budget-us` microseconds per
//! tick (default 6,000: speed 5 runs 160 ticks a second, so each may take
//! about 6 ms). Single slow ticks are reported but not failed on, since a
//! shared CI runner can stall for a moment; a whole slow second can't hide.
//!
//! `--domain-opening` starts gods with no people (0.6.4): every tribe
//! believes in no god until gods win believers through their creatures
//! (with `--scripted`, each god chooses a domain and guides people).
//!
//! `--species-trial` is a balancing tool (`docs/SPECIES.md`), not a CI gate:
//! each species alone with two tribes, then each pair side by side, over
//! `--seeds` seeds (default 8, from `--seed`) for `--ticks` (default 20,000)
//! with no input. It prints, per species, the average people, births,
//! deaths, food per person and regions held at the end, and each species'
//! population as a percent of the average species'.

use std::time::{Duration, Instant};
use theomachy_sim::rng::Rng;
use theomachy_sim::{Archetype, Quirk, Trait};
use theomachy_sim::{
    Command, GameSetup, Opening, PlayerId, Replay, Session, SpeciesId, Terrain, Tribe, World, DOMAINS,
    SIM_VERSION, SPECIES,
};

/// How hearths are marked on the `--map`, by tribe id.
const TRIBE_MARKS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";

/// Ticks in one second of play at the top speed (speed 5).
const TOP_SPEED_TICKS: usize = 160;
/// Default benchmark budget per tick, in microseconds: 1/160 s, rounded down.
const DEFAULT_BUDGET_US: u64 = 6_000;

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
    show_people: bool,
    bench: bool,
    budget_us: u64,
    species_trial: bool,
    seeds: u64,
    domain_opening: bool,
}

fn main() {
    let opts = parse_args();
    if opts.bench {
        bench(&opts);
    } else if opts.species_trial {
        species_trial(&opts);
    } else if let Some(path) = &opts.replay {
        play_replay(path, opts.show_map, opts.show_regions, opts.show_tribes, opts.show_people);
    } else {
        run(&opts);
    }
}

fn run(opts: &Options) {
    let mut setup = GameSetup::with_ai_gods(opts.seed, opts.size, opts.size, opts.ai_gods);
    if opts.domain_opening {
        setup.opening = Opening::Domains;
    }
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
    if opts.show_people {
        print_people(session.world());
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
        // Each god chooses its creature domain at the start (a second choice
        // later is refused), then now and then sends a creature to lead one
        // of its believers to a place near them.
        if session.world().tick == 0 || rng.chance(1, 20) {
            session.submit(god, Command::ChooseDomain { domain: i % DOMAINS.len() as u8 });
        }
        if rng.chance(1, 2) {
            let world = session.world();
            // With no believers yet (the domain opening), anyone will do.
            let mut people: Vec<_> = world.villagers.iter().filter(|v| v.god == god).collect();
            if people.is_empty() {
                people = world.villagers.iter().collect();
            }
            if !people.is_empty() {
                let v = people[rng.below(people.len() as u32) as usize];
                let (x, y) = (v.x + rng.below(13) as i32 - 6, v.y + rng.below(13) as i32 - 6);
                session.submit(god, Command::Guide { person: v.id, x, y });
            }
        }
        // A dream to one of its believers about somewhere near their home,
        // now and then: some true, some false, some about the sea (refused).
        if rng.chance(1, 3) {
            let world = session.world();
            let believers: Vec<_> = world.villagers.iter().filter(|v| v.god == god).collect();
            if !believers.is_empty() {
                let v = believers[rng.below(believers.len() as u32) as usize];
                let (x, y) = (v.x + rng.below(21) as i32 - 10, v.y + rng.below(21) as i32 - 10);
                let (person, symbol, meaning) = (v.id, rng.below(8) as u8, rng.below(3) as u8);
                session.submit(god, Command::Dream { person, x, y, symbol, meaning });
            }
        }
    }
}

/// What one species ended a trial game with, summed over its tribes.
#[derive(Default, Clone, Copy)]
struct SpeciesTally {
    people: u64,
    births: u64,
    deaths: u64,
    food: u64,
    regions: u64,
    games: u64,
}

/// Plays one game per seed with the given species seated in turn, and adds
/// each species' end state to `tally`.
fn trial(opts: &Options, seats: &[SpeciesId], tally: &mut [SpeciesTally]) {
    for k in 0..opts.seeds {
        let seed = opts.seed.wrapping_add(k);
        let mut setup = GameSetup::with_ai_gods(seed, opts.size, opts.size, seats.len() - 1);
        for (seat, species) in setup.players.iter_mut().zip(seats) {
            seat.species = Some(*species);
        }
        let mut world = World::from_setup(&setup);
        // Births and deaths per species, counted as people come and go.
        let mut born = vec![0u64; SPECIES.len()];
        let mut died = vec![0u64; SPECIES.len()];
        let mut alive: Vec<(u32, SpeciesId)> = world.villagers.iter().map(|v| (v.id, v.species)).collect();
        for _ in 0..opts.ticks {
            world.step(&[]);
            let now: Vec<(u32, SpeciesId)> = world.villagers.iter().map(|v| (v.id, v.species)).collect();
            // Both lists are in id order: births append, deaths remove.
            let (mut i, mut j) = (0, 0);
            while i < alive.len() || j < now.len() {
                match (alive.get(i), now.get(j)) {
                    (Some(a), Some(b)) if a.0 == b.0 => (i, j) = (i + 1, j + 1),
                    (Some(a), Some(b)) if a.0 < b.0 => {
                        died[a.1 .0 as usize] += 1;
                        i += 1;
                    }
                    (Some(a), None) => {
                        died[a.1 .0 as usize] += 1;
                        i += 1;
                    }
                    (_, Some(b)) => {
                        born[b.1 .0 as usize] += 1;
                        j += 1;
                    }
                    (None, None) => break,
                }
            }
            alive = now;
        }
        let mut played = vec![false; SPECIES.len()];
        for s in seats {
            played[s.0 as usize] = true;
        }
        for (s, t) in tally.iter_mut().enumerate() {
            if !played[s] {
                continue;
            }
            let ours = || world.tribes.iter().filter(|t| t.species.0 as usize == s);
            t.games += 1;
            t.people += world.villagers.iter().filter(|v| v.species.0 as usize == s).count() as u64;
            t.food += ours().map(|t| t.stockpile.food as u64).sum::<u64>();
            t.regions += ours().map(|t| t.settlements.len() as u64).sum::<u64>();
            t.births += born[s];
            t.deaths += died[s];
        }
    }
}

fn print_trial(title: &str, tally: &[SpeciesTally]) {
    println!("{title}");
    println!(
        "  {:<8} {:>7} {:>7} {:>7} {:>9} {:>8} {:>9}",
        "species", "people", "births", "deaths", "food/pp", "regions", "vs mean"
    );
    let played: Vec<&SpeciesTally> = tally.iter().filter(|t| t.games > 0).collect();
    let mean = played.iter().map(|t| t.people * 1_000 / t.games).sum::<u64>() / played.len().max(1) as u64;
    for (s, t) in tally.iter().enumerate() {
        if t.games == 0 {
            continue;
        }
        let g = t.games;
        let per_game = t.people * 1_000 / g;
        println!(
            "  {:<8} {:>7} {:>7} {:>7} {:>9} {:>8} {:>8}%",
            SPECIES[s].name,
            t.people / g,
            t.births / g,
            t.deaths / g,
            t.food / t.people.max(1),
            t.regions / g,
            per_game * 100 / mean.max(1)
        );
    }
}

/// Each species alone (two tribes of it), then each pair side by side.
fn species_trial(opts: &Options) {
    println!(
        "sim version {SIM_VERSION}, species trial: {} seed(s) from {}, {}x{} map, {} ticks, no input",
        opts.seeds, opts.seed, opts.size, opts.size, opts.ticks
    );
    let n = SPECIES.len() as u8;
    let mut alone = vec![SpeciesTally::default(); SPECIES.len()];
    for s in 0..n {
        trial(opts, &[SpeciesId(s), SpeciesId(s)], &mut alone);
    }
    print_trial("alone (two tribes of one species), per game:", &alone);
    for a in 0..n {
        for b in a + 1..n {
            let mut pair = vec![SpeciesTally::default(); SPECIES.len()];
            trial(opts, &[SpeciesId(a), SpeciesId(b)], &mut pair);
            let title = format!(
                "{} and {} side by side, per game:",
                SPECIES[a as usize].name, SPECIES[b as usize].name
            );
            print_trial(&title, &pair);
        }
    }
}

/// Times every tick of a large match and checks it against the budget.
fn bench(opts: &Options) {
    let setup = GameSetup::with_ai_gods(opts.seed, opts.size, opts.size, opts.ai_gods);
    let started = Instant::now();
    let mut session = Session::new(setup);
    let generation = started.elapsed();
    let world = session.world();
    println!(
        "bench: sim version {SIM_VERSION}, seed {}, {}x{} map, {} god(s), {} tribe(s), {} ticks; world built in {} ms",
        opts.seed,
        world.map.width,
        world.map.height,
        world.players.len(),
        world.tribes.len(),
        opts.ticks,
        generation.as_millis()
    );
    let mut times: Vec<Duration> = Vec::with_capacity(opts.ticks as usize);
    let report_every = (opts.ticks / 10).max(1);
    for _ in 0..opts.ticks {
        let t = Instant::now();
        session.step();
        times.push(t.elapsed());
        let world = session.world();
        if world.tick % report_every == 0 {
            let recent = &times[times.len().saturating_sub(report_every as usize)..];
            let mean = recent.iter().sum::<Duration>() / recent.len().max(1) as u32;
            println!(
                "tick {:>6}  people {:>6}  regions held {:>4}  mean of last {} ticks {:.3} ms",
                world.tick,
                world.population(),
                world.region_owner.iter().filter(|o| o.is_some()).count(),
                recent.len(),
                mean.as_secs_f64() * 1e3
            );
        }
    }
    if times.is_empty() {
        return;
    }
    let total: Duration = times.iter().sum();
    let mean = total / times.len() as u32;
    let (worst_tick, worst) =
        times.iter().enumerate().max_by_key(|&(_, d)| *d).map(|(i, d)| (i, *d)).unwrap();
    let window = TOP_SPEED_TICKS.min(times.len());
    let mut sum: Duration = times[..window].iter().sum();
    let mut worst_second = sum;
    for i in window..times.len() {
        sum = sum + times[i] - times[i - window];
        worst_second = worst_second.max(sum);
    }
    let worst_second_mean = worst_second / window as u32;
    let mut sorted = times.clone();
    sorted.sort();
    let p99 = sorted[(sorted.len() * 99 / 100).min(sorted.len() - 1)];
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    println!("state hash {:016x}", session.world().state_hash());
    println!(
        "ms/tick: mean {:.3}, p99 {:.3}, worst {:.3} (tick {}), slowest {window}-tick second {:.3} per tick",
        ms(mean),
        ms(p99),
        ms(worst),
        worst_tick,
        ms(worst_second_mean)
    );
    let budget = Duration::from_micros(opts.budget_us);
    if mean > budget || worst_second_mean > budget {
        eprintln!(
            "OVER BUDGET: {:.3} ms/tick allowed (speed 5 needs {} ticks a second)",
            ms(budget),
            TOP_SPEED_TICKS
        );
        std::process::exit(1);
    }
    println!("OK: within the {:.3} ms/tick budget", ms(budget));
}

fn play_replay(path: &str, show_map: bool, show_regions: bool, show_tribes: bool, show_people: bool) {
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
        if (show_map || show_regions || show_tribes || show_people) && world.tick == replay.end_tick {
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
        if show_people {
            print_people(&world);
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
    let believers = world.believers();
    let faith: Vec<String> = world
        .players
        .iter()
        .map(|p| format!("god {}: {} faith, {} believers", p.id.0, p.faith, believers[p.id.0 as usize]))
        .collect();
    println!("{}", faith.join("; "));
    println!(
        "talks across gods {}, conversions {}, breakaways {}, festivals {}, raids {} ({} dead)",
        world.stats.foreign_talks,
        world.stats.conversions,
        world.stats.breakaways,
        world.stats.festivals,
        world.stats.raids,
        world.stats.raid_deaths
    );
    println!("dreams found true {}, false {}", world.stats.dreams_true, world.stats.dreams_false);
    println!(
        "{:>5} {:>4} {:>7} {:>6} {:>7} {:>6} {:>6} {:>6} {:>5} {:>5} {:>5} {:>6}  omen",
        "tribe",
        "god",
        "species",
        "people",
        "regions",
        "food",
        "wood",
        "stone",
        "bold",
        "devot",
        "faith",
        "loyal%"
    );
    for t in &world.tribes {
        let mut omen = match t.omen {
            None => String::from("-"),
            Some(o) => format!("region {} {}", o.region.0, if o.heeded { "heeded" } else { "ignored" }),
        };
        if let Some(image) = t.image {
            omen += &format!("; sees its god as a {}", image.name());
        }
        if let Some(r) = t.last_raid {
            omen += &format!(
                "; last raid tick {} on tribe {}: {} {} vs {}, loot {}, lost {}/{}",
                r.tick,
                r.target.0,
                if r.won { "won" } else { "lost" },
                r.raiders,
                r.defenders,
                r.loot,
                r.raiders_lost,
                r.defenders_lost
            );
        }
        let people: Vec<_> = world.villagers.iter().filter(|v| v.tribe == t.id).collect();
        let n = people.len().max(1) as u32;
        let mean_faith = people.iter().map(|v| v.faith as u32).sum::<u32>() / n;
        let loyal = people.iter().filter(|v| v.god == t.patron).count() as u32 * 100 / n;
        println!(
            "{:>5} {:>4} {:>7} {:>6} {:>7} {:>6} {:>6} {:>6} {:>5} {:>5} {:>5} {:>6}  {omen}",
            t.id.0,
            t.patron.0,
            t.species.traits().name,
            census.tribe_people[t.id.0 as usize],
            t.settlements.len(),
            t.stockpile.food,
            t.stockpile.wood,
            t.stockpile.stone,
            t.temperament.boldness,
            t.temperament.devotion,
            mean_faith,
            loyal
        );
    }
}

/// Per tribe: average traits, the three commonest archetypes, and how many
/// people carry each quirk.
fn print_people(world: &World) {
    let short: Vec<&str> = Trait::ALL.iter().map(|t| &t.name()[..3]).collect();
    println!("{:>5} {:>6}  {}  archetypes; quirks", "tribe", "people", short.join(" "));
    for t in &world.tribes {
        let people: Vec<_> = world.villagers.iter().filter(|v| v.tribe == t.id).collect();
        if people.is_empty() {
            continue;
        }
        let n = people.len() as u32;
        let means: Vec<String> = Trait::ALL
            .iter()
            .map(|&tr| format!("{:>3}", people.iter().map(|v| v.personality.get(tr)).sum::<u32>() / n))
            .collect();
        let mut kinds = [0u32; 13];
        for v in &people {
            kinds[v.personality.archetype() as usize] += 1;
        }
        let mut ranked: Vec<(u32, usize)> = kinds.iter().enumerate().map(|(i, &c)| (c, i)).collect();
        ranked.sort_by_key(|&(c, i)| (std::cmp::Reverse(c), i));
        let top: Vec<String> = ranked
            .iter()
            .take(3)
            .filter(|(c, _)| *c > 0)
            .map(|&(c, i)| format!("{} {c}", archetype_name(i)))
            .collect();
        let quirks: Vec<String> = Quirk::ALL
            .iter()
            .map(|&q| (q, people.iter().filter(|v| v.personality.has(q)).count()))
            .filter(|&(_, c)| c > 0)
            .map(|(q, c)| format!("{} {c}", q.name()))
            .collect();
        println!("{:>5} {:>6}  {}  {}; {}", t.id.0, n, means.join(" "), top.join(", "), quirks.join(", "));
        // What they are up to right now, by task.
        let mut doing = [0u32; 6];
        for v in &people {
            doing[v.task as usize] += 1;
        }
        println!(
            "{:>12} gathering {}, resting {}, praying {}, talking {}, visiting {}, exploring {}",
            "", doing[0], doing[1], doing[2], doing[3], doing[4], doing[5]
        );
    }
}

fn archetype_name(i: usize) -> &'static str {
    const ALL: [Archetype; 13] = [
        Archetype::Ordinary,
        Archetype::Traitorous,
        Archetype::Opportunist,
        Archetype::Zealot,
        Archetype::Firebrand,
        Archetype::Mystic,
        Archetype::Gossip,
        Archetype::Loner,
        Archetype::Toiler,
        Archetype::Timid,
        Archetype::Steadfast,
        Archetype::Seeker,
        Archetype::Skeptic,
    ];
    ALL[i].name()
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
        show_people: false,
        bench: false,
        budget_us: DEFAULT_BUDGET_US,
        species_trial: false,
        seeds: 8,
        domain_opening: false,
    };
    let mut sized = false;
    let mut ticked = false;
    let mut seated = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = || args.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or_else(|| usage());
        match arg.as_str() {
            "--seed" => opts.seed = number(),
            "--ticks" => {
                opts.ticks = number();
                ticked = true;
            }
            "--size" => {
                opts.size = number() as u32;
                sized = true;
            }
            "--ai-gods" => {
                opts.ai_gods = number() as usize;
                seated = true;
            }
            "--bench" => opts.bench = true,
            "--budget-us" => opts.budget_us = number(),
            "--species-trial" => opts.species_trial = true,
            "--domain-opening" => opts.domain_opening = true,
            "--seeds" => opts.seeds = number().max(1),
            "--scripted" => opts.scripted = true,
            "--map" => opts.show_map = true,
            "--regions" => opts.show_regions = true,
            "--tribes" => opts.show_tribes = true,
            "--people" => opts.show_people = true,
            "--record" => opts.record = Some(args.next().unwrap_or_else(|| usage())),
            "--replay" => opts.replay = Some(args.next().unwrap_or_else(|| usage())),
            _ => usage(),
        }
    }
    // A species trial runs long enough for several generations.
    if opts.species_trial && !ticked {
        opts.ticks = 20_000;
    }
    // The benchmark defaults to the largest match: 512x512, 32 gods.
    if opts.bench {
        if !sized {
            opts.size = 512;
        }
        if !ticked {
            opts.ticks = 10_000;
        }
        if !seated {
            opts.ai_gods = 31;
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
        "usage: theomachy-headless [--seed N] [--ticks N] [--size N] [--ai-gods N] [--scripted] [--record FILE] [--map] [--regions] [--tribes] [--people]\n       \
         theomachy-headless --replay FILE [--map] [--regions] [--tribes] [--people]\n       \
         theomachy-headless --bench [--seed N] [--ticks N] [--size N] [--ai-gods N] [--budget-us N]\n       \
         theomachy-headless --species-trial [--seed N] [--ticks N] [--size N] [--seeds N]"
    );
    std::process::exit(2);
}
