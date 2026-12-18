# Rust core

The root `CLAUDE.md` hard rules apply to everything here. In particular: no
floats, no unseeded randomness, and no hash-map iteration in `sim`.

## Crates

- `sim`: the whole game. It has no I/O, no engine, and no wall-clock time.
  - `lib.rs`: `World`, villagers, tribe economy (gathering, houses,
    births), `Command`s, command
    validation (`World::apply`), `state_hash` and `SIM_VERSION`.
  - `player.rs`: `PlayerId`, `Player` (faith, gods met), `PantheonId` (always `None` for now),
    `GameSetup`, `MAX_PLAYERS` (32).
  - `input.rs`: `Input` (a command stamped with tick, player and seq) and
    `Rejection` / `RejectReason`.
  - `session.rs`: `Session`, which drives a `World`: clock, input queue,
    input delay, replay recording, recent rejections.
  - `replay.rs`: replay files (`THRP` magic, format version, `SIM_VERSION`,
    then postcard) and playback with hash checkpoints every 100 ticks.
  - `species.rs`: `SpeciesId` and the `SPECIES` trait table (`Life`,
    `Body`, `Work`, `Senses`; percents against Human's 100). Species
    differences live here as integers; Unity only maps ids to models. A row
    change fails the fingerprint test: bump `SIM_VERSION`, re-record the
    golden replay, update `SPECIES_FINGERPRINT`.
  - `map.rs`: tiles, island generation from integer value noise (each tile a
    pure function of seed, coordinates and map size), island labels, and BFS
    pathfinding.
  - `region.rs`: the region (province) id map: `RegionId` per land tile,
    the `Region` table (island, size, centre, neighbours), built once at
    generation. Regions never span islands. `World::region_populations`
    counts residents per region (by hearth), the input to the overcrowding
    rule.
  - `tribe.rs`: `TribeId`, `Tribe` (patron god, species, stockpile,
    housing, temperament, omen), `Settlement` (one per owned region, with a
    hearth) and starting placement. New tribes appear when settlements
    break away; tribes are never removed. Tribes decide for themselves; no command
    orders a tribe (the NPC-autonomy pillar in `docs/DESIGN.md`).
  - `personality.rs`: `Personality` (eight integer `Trait`s, inborn
    `nature`, `Quirk` bits), inheritance with tribe culture (`Culture`) and
    mutation, learned quirks, and `Archetype` names read from trait mixes.
  - `ai.rs`: the utility AI. Needs (fatigue, loneliness, urge to pray),
    `Choice`s scored by `utility` from needs and traits, staggered
    thinking, `Task` (why a person walks), and conversations (talkers
    paired by region every `TALK_ROUND` ticks).
  - `faith.rs`: per-person faith (`Villager::god`, `faith`), prayer and
    miracles, swaying in conversation, conversion, gods paid by belief,
    and settlements breaking away into a new or neighbouring tribe.
  - `decisions.rs`: what a tribe decides as a whole: its `Mood` (read
    from its people), festivals, raids (`Raid`, resolved in one step) and
    how much food per person it banks (`Tribe::stores`).
  - `dreams.rs`: dream omens: `Symbol`, `Meaning`, `Dream` (per tribe,
    with its `Outcome`), who believes and who goes to check, and what a
    true or false dream does. `Tribe::image` is how a tribe pictures its god.
  - `domain.rs`: creature domains (`DomainId`, the `DOMAINS` table), a
    god's one-time choice, and guidance: a creature leads one person to
    food if they choose to follow (`Villager::guide`, `Task::FollowCreature`).
    In the domain opening (`Opening::Domains`, 0.6.4) people start with no
    god (`PlayerId::NONE`); guard any `players[...]` index or `1 << god`
    against it.
  - `clock.rs`: turns wall time into ticks (pause and speed).
  - `rng.rs`: `Rng` (ChaCha8) and `hash2`, a stateless coordinate hash for generation.
  - `save.rs`: versioned saves of a `Session` (`THEO` magic, a `u16` format
    version, a `u32` `SIM_VERSION`, then postcard).
- `ffi`: the C ABI over `sim`. Every function null-checks its pointers. Bulk
  data is copied into buffers the caller owns, and no Rust pointers leak out
  except the opaque handle. Struct sizes are pinned by a test.
- `headless`: a terminal runner that prints stats, the state hash and an
  ASCII map, records replays (`--record`, with `--scripted` inputs from
  `--ai-gods` seats) and checks them (`--replay`). `--bench` is the
  performance budget CI enforces (512x512, 32 gods, 6 ms/tick).
  `--species-trial` compares species alone and in pairs (a tool, not a gate).

## Conventions

- `World::step(&inputs)` sorts inputs by `(player, seq)` and validates each
  one. A refused input must change no state at all, and its refusal must be
  deterministic too, because replays and peers re-run it.
- Iteration order must be stable. Villagers are processed in `Vec` order,
  deaths are removed afterwards, and births are appended.
- Map generation must stay a pure function of `(seed, x, y)` so the world can
  be chunked later.
- Gameplay constants live at the top of `sim/src/lib.rs`. Retune them with
  `headless` across several seeds, not just one.
- Any change that alters simulation behaviour changes state hashes. That is
  expected, but the determinism tests must still pass: same seed and same
  inputs give the same hash, and frame timing doesn't matter. The golden
  replay test will fail: bump `SIM_VERSION` and re-record it
  (`core/replays/README.md`).
- Pinned values (the first RNG output, FFI struct sizes) are there to fail
  loudly. Update them only on purpose, together with a save-format or ABI
  version bump.
- Release builds use `panic = "abort"`, so a panic must never unwind into C#.
- `overflow-checks = true` in release too: overflow aborts in every build.
  Validate command coordinates before doing arithmetic on them, and use
  `wrapping_*` where wrapping is intended (hashes).
- Run `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and
  `cargo test` before pushing. CI uses the latest stable clippy, which can be
  stricter than your local toolchain.
