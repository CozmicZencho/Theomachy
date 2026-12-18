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
- `World` is pure game state. A `Session` drives it and holds what is not
  game state: the `Clock` (pause and speed), the input queue and the replay
  log. Paused runs 0 ticks, and speeds 1 to 5 run 10/20/40/80/160 ticks per
  second. Frame rate never changes results.
- Every god, human or AI, is a `Player` with a `PlayerId` (up to 32 per
  match). Anything a god owns records its owner `PlayerId`.

Multiplayer plan: the server owns the clock, collects every player's
`Input`s, and peers stay in sync through determinism (lockstep).
`World::state_hash()` detects desyncs, and `SIM_VERSION` says two builds play
by identical rules.

## Hard rules

These keep the sim deterministic, which multiplayer, replays and saves depend
on. Breaking one is a bug even if every test passes.

1. No `f32`/`f64` in simulation state or per-tick logic. Use integers or
   fixed-point. Unity may use floats for presentation only.
2. All randomness comes from the world's `Rng` (seeded ChaCha8). Never use
   `thread_rng`, OS entropy, time, or pointer addresses.
3. Never iterate a `HashMap`/`HashSet` in the sim. Use `Vec`, `BTreeMap`, or
   sort first.
4. Player input enters only as a `Command` stamped into an `Input`
   (`tick`, `player`, `seq`), and the sim validates it. Unity never decides
   whether a command is allowed.
5. Simulation tiers, chunk loading and level of detail must be decided from
   game state, never from the camera or what a player is looking at.
6. If a serialized struct changes shape, bump `SAVE_FORMAT_VERSION`
   (`core/sim/src/save.rs`).
7. If an FFI signature or `#[repr(C)]` struct changes, update
   `unity/Assets/Theomachy/Scripts/Native/TheomachyNative.cs` to match and
   bump `THEO_ABI_VERSION` and `AbiVersion` together.
8. If simulation behaviour changes (any outcome, not just struct shapes),
   bump `SIM_VERSION` (`core/sim/src/lib.rs`) and re-record the golden replay
   (`core/replays/README.md`).
9. Integer overflow aborts in every build (`overflow-checks = true` in
   release too). Arithmetic meant to wrap must use `wrapping_*`.

## Commands

```sh
cargo test                                   # all Rust tests (determinism, save/load, FFI)
cargo clippy --all-targets -- -D warnings    # CI runs this on latest stable
cargo fmt --check                            # CI runs this
cargo run --release -p theomachy-headless -- --seed 7 --ticks 20000 --map
cargo run --release -p theomachy-headless -- --replay core/replays/golden.threplay
cargo run --release -p theomachy-headless -- --bench   # performance budget (CI)
scripts/build-native.sh                      # build the plugin into unity/Assets/Plugins (macOS/Linux)
scripts\build-native.ps1                     # same on Windows
```

CI (`.github/workflows/rust.yml`) runs fmt, clippy and tests, then builds the
plugin and plays the golden replay on Windows, macOS (Intel and Apple
Silicon) and Linux, failing if any hash differs, and runs the `--bench`
performance budget. There is no Unity CI, so Unity changes
must be checked in the editor.

## Unity

- Editor: **Unity 6.7 LTS, 6000.7.1f1** (pinned in
  `unity/ProjectSettings/ProjectVersion.txt`).
- See `unity/CLAUDE.md` for Unity-specific notes.

## Design rules

These come from the person who owns the game and hold for every feature.
Reasoning in `docs/DESIGN.md`.

- **NPC autonomy.** People and tribes decide for themselves from their own
  state, and the whole world lives on away from the player. A god is never a
  character and only influences (powers, omens, dreams, later visions). No
  `Command` ever orders a tribe or a person.
- **Species are biology only** (`docs/SPECIES.md`). No species is inherently
  aggressive, devout, loyal, smart or advanced. Culture, personality
  leanings, faith and technology belong to tribes and people. Species and
  gods are independent. Suitability to land is a penalty spectrum, never a
  ban.
- **Gods never trade.** Gods can talk and make agreements with no direct
  effect on the world. Pantheons benefit only through believers who worship
  several of their gods together.
- **No hard population cap.** Crowding per region is penalised instead.
- **AI gods are players.** They use the same `Command` path as a human, so
  every system must work with them in play.
- **Original content.** Our own names and mechanics, nothing lifted from the
  novel or other games.
- **Full 3D look, camera never feeds the sim.** From the 0.9 visual pass the
  game is full 3D with a campaign camera: zoomed out, a strategic map of
  markers (groups, notable people, settlements, species emblems); zoomed in,
  the real place with people walking about. All Unity, drawn from sim state.

## Roadmap and versions

1.0 is single-player, 2.0 adds multiplayer on the same sim. Versions are
major.minor.micro (0.5.4): a minor version is one playable, tested step
with a "done when", split into micro versions that each merge with CI green.
Minors count past 9 (0.10 follows 0.9). The last micro of each minor is a
check in the Unity editor by the owner. `docs/ROADMAP.md` has the full
plan, the current and next minor's micro tables, future ideas and pillars;
`docs/HISTORY.md` keeps the finished 0.2 to 0.5 tables (read only if needed).

| Version | Scope |
| --- | --- |
| 0.1 to 0.5 | Done: starter, multiplayer foundations, islands and regions, tribes, tribe and person AI (personalities, faith, raids, dream omens) |
| **0.6** | **Now, only the 0.6.5 Unity check left:** species biology v1 and the seven starting species (no Humans) (`docs/SPECIES.md`), creature domains and the first-believer opening |
| **0.7** | **Next** (micro sketch in ROADMAP, to agree): AI rival gods, gods-met panel, simple diplomacy |
| 0.8 | World generation: continents, climate, ecosystems, disasters, the Old World |
| 0.9 | Visual pass: start of full 3D, campaign camera (map of markers far, real 3D places close) |
| 0.10 to 0.13 | City building, science and eras, communities and nations, war |
| 0.14 to 0.16 | Versus loop, scale, release candidate, then 1.0 |

## Current state (update when a minor version finishes)

- 0.6.1 to 0.6.4 merged (PRs 20 to 23, Dec 18 2026): `SIM_VERSION` 18,
  save format 18, ABI 9. Seven species (Gorathi, Sauran, Grivven, Varkathi,
  Ursari, Aelvari, Mirethi; no Humans). Five creature domains with guides.
  `GameSetup::opening` picks the classic start (one tribe per god) or the
  domain start (tribes believe in no god; each god wins a first believer).
  `Cargo.toml` `version` still reads 0.5.7; set it when 0.6 closes.
- Next: the 0.6.5 Unity check, then agree the 0.7 micro split.
- Ideas not yet scheduled (ROADMAP, Future ideas): Divine Quirks
  (roguelite-style cards for believers' long experience, bonuses capped at
  5%), species emblems, the Old World, visions shaping cities.
- Work happens on a branch with a pull request; the owner reviews, checks
  Unity changes in the editor and merges. C# is not compiled in CI, so
  keep Unity changes small and say what to check.
- Before starting a minor version, split it into micro versions in
  `docs/ROADMAP.md` and get them agreed.

`docs/DESIGN.md` has the reasoning behind each design idea and the crate
choices: `rand_chacha`, `serde`, and `postcard` rather than bincode, which is
unmaintained.
