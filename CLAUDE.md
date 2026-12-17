# Theomachy

A real-time god simulation game, inspired by the novel *Nebula's Civilization*
but using original mechanics, names and content only. Don't copy characters,
places, terms or plot from the novel.

## Architecture

- `core/sim` is a Rust library that owns the game: all state, rules and
  randomness. It is **deterministic** and runs on **fixed ticks**.
- `core/ffi` is the C ABI (`cdylib`) that Unity loads as a native plugin for
  single-player.
- `core/headless` runs the sim without Unity. It is a balancing tool today and
  will become the dedicated multiplayer server.
- `unity/` is the Unity project. It renders, takes input and shows UI. It
  never decides what happens in the world.
- Pause and speed live in the Rust `Clock`: paused runs 0 ticks, and speeds
  1 to 5 run 10/20/40/80/160 ticks per second. Frame rate never changes
  results.

Multiplayer plan: the server owns the clock, collects every player's
`Command`s, and peers stay in sync through determinism (lockstep) or state
broadcast. `World::state_hash()` detects desyncs.

## Hard rules

These keep the sim deterministic, which multiplayer, replays and saves depend
on. Breaking one is a bug even if every test passes.

1. No `f32`/`f64` in simulation state or per-tick logic. Use integers or
   fixed-point. Unity may use floats for presentation only.
2. All randomness comes from the world's `Rng` (seeded ChaCha8). Never use
   `thread_rng`, OS entropy, time, or pointer addresses.
3. Never iterate a `HashMap`/`HashSet` in the sim. Use `Vec`, `BTreeMap`, or
   sort first.
4. Player input enters only as a `Command`, queued for the next tick.
5. Simulation tiers, chunk loading and level of detail must be decided from
   game state, never from the camera or what a player is looking at.
6. If a serialized struct changes shape, bump `SAVE_FORMAT_VERSION`
   (`core/sim/src/save.rs`).
7. If an FFI signature or `#[repr(C)]` struct changes, update
   `unity/Assets/Theomachy/Scripts/Native/TheomachyNative.cs` to match and
   bump `THEO_ABI_VERSION` and `AbiVersion` together.

## Commands

```sh
cargo test                                   # all Rust tests (determinism, save/load, FFI)
cargo clippy --all-targets -- -D warnings    # CI runs this on latest stable
cargo fmt --check                            # CI runs this
cargo run --release -p theomachy-headless -- --seed 7 --ticks 20000 --map
scripts/build-native.sh                      # build the plugin into unity/Assets/Plugins (macOS/Linux)
scripts\build-native.ps1                     # same on Windows
```

CI (`.github/workflows/rust.yml`) runs fmt, clippy and tests, then builds the
plugin on Windows, macOS and Linux. There is no Unity CI, so Unity changes
must be checked in the editor.

## Unity

- Editor: **Unity 6.7 LTS, 6000.7.1f1** (pinned in
  `unity/ProjectSettings/ProjectVersion.txt`).
- See `unity/CLAUDE.md` for Unity-specific notes.

## Roadmap

1.0 is single-player, 2.0 adds multiplayer on the same sim.
`docs/ROADMAP.md` has the full plan, including Phase 0 (players, stamped
commands, replays, cross-platform hash checks) that comes before Milestone 1.

Milestones, in order:

1. Islands: several islands plus a per-tile region (province) id map.
2. Tribes: villages become tribes that own regions.
3. AI NPCs: tribe-level decisions, kept inside the deterministic sim.
4. Full world generation: continents, climate, chunked generation, and a
   background simulation tier.

`docs/DESIGN.md` has the reasoning behind each design idea and the crate
choices: `rand_chacha`, `serde`, and `postcard` rather than bincode, which is
unmaintained.
