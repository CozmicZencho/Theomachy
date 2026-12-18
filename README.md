# Theomachy

A god simulation game. Villages grow on procedurally generated islands; you
watch, pause, speed up time, and intervene with divine powers. The world runs
in real time like a Paradox grand strategy game or The Sims, and is built to
become multiplayer later.

## How it fits together

```
┌──────────────────────────── Unity (C#) ─────────────────────────────┐
│  rendering · camera · input · UI                                    │
│        │  real time elapsed, player commands      ▲ state to draw   │
│        ▼                                          │                 │
│  TheomachyNative.cs  ──── P/Invoke (C ABI) ────►  theomachy_ffi     │
└─────────────────────────────────────────────────────────┬───────────┘
                                                          │
                              ┌───────────────────────────▼──────────┐
                              │ theomachy-sim (Rust)                 │
                              │ deterministic, fixed-tick world:     │
                              │ map · villagers · economy · clock    │
                              └───────────────────────────▲──────────┘
                                                          │ later
                              ┌───────────────────────────┴──────────┐
                              │ theomachy-headless → dedicated server│
                              └──────────────────────────────────────┘
```

- **The Rust core owns the game.** All rules, all state, all randomness. Unity
  never decides what happens; it shows the world and forwards input.
- **Fixed ticks.** The world advances in discrete ticks (10 per second at
  speed 1). Pause runs zero ticks; speeds 2 to 5 run 2×, 4×, 8× and 16× as
  many. Frame rate never changes the outcome.
- **Deterministic.** The same seed and the same commands give bit-identical
  results on every machine: integer math only, one seeded RNG, no hash-map
  iteration, input only through queued `Command`s. `state_hash()` fingerprints
  the whole world so peers can detect a desync.
- **Multiplayer later, without a rewrite.** The same `World` runs inside a
  server (grown from `core/headless`). The server owns the clock and the
  speed, collects every player's commands, and either broadcasts them to
  clients that each run the sim (lockstep) or broadcasts the state.

## Repository layout

| Path | What it is |
| --- | --- |
| `core/sim` | The simulation library. No engine, no I/O, no floats. |
| `core/ffi` | C ABI over the simulation, built as the native plugin Unity loads. |
| `core/headless` | Runs the simulation in a terminal. Balancing tool today, server tomorrow. |
| `unity/` | The Unity project. Scripts live in `unity/Assets/Theomachy/Scripts`. |
| `scripts/build-native.*` | Builds the plugin and copies it into `unity/Assets/Plugins`. |

## Prerequisites

- [Rust](https://rustup.rs) (stable)
- [Unity Hub](https://unity.com/download) with **Unity 6.7 LTS (6000.7.1f1)**
- [Git LFS](https://git-lfs.com), then run `git lfs install` once per machine

## Build and run

1. **Build the native plugin.**

   macOS / Linux:
   ```sh
   scripts/build-native.sh
   ```
   Windows (PowerShell):
   ```powershell
   scripts\build-native.ps1
   ```
   This compiles `core/ffi` in release mode and copies the library into
   `unity/Assets/Plugins/` (that folder is git-ignored; it is build output).

2. **Open the Unity project.** In Unity Hub choose *Add → Add project from
   disk* and select the `unity` folder. It opens with Unity 6000.7.1f1 (pinned
   in `ProjectSettings/ProjectVersion.txt`). The first open takes a while as
   Unity builds `Library/`. Commit any new `.meta` files and
   `Packages/packages-lock.json` that Unity creates.

3. **Press Play** in any scene, even an empty one. `Bootstrap.cs` builds the
   world, map, villagers, camera and HUD automatically.

> **Render pipeline:** the project uses the Built-In Render Pipeline, which
> Unity deprecated in 6.5 and supports through the 6.7 LTS. Plan a move to URP
> before upgrading past 6.7. Input uses the legacy Input Manager.

> **Rebuilding the plugin:** Unity keeps a native plugin loaded until the
> editor quits. After running the build script again, restart Unity. On
> Windows, close Unity first, because it locks the DLL.

### Controls

| Input | Action |
| --- | --- |
| Space | Pause / resume |
| 1–5, or + / − | Game speed |
| WASD / arrow keys | Pan |
| Mouse wheel | Zoom |
| Left click | Bless the land: grass nearby becomes berry bushes |
| Right click | Create a villager |
| F5 / F9 | Quicksave / quickload |
| F6 | Save a replay |
| R | Map view: tribes, regions, islands, terrain |

## The first prototype

- A map of several islands generated from the seed (96×96 in Unity by
  default): water, grass, forest, hills and berry bushes. The village starts
  on the largest island.
- The land is split into regions (provinces) of about 100 tiles that never
  cross the sea. Unity draws them with their own colours and borders, and
  the HUD shows the region under the mouse and how crowded it is.
- Villagers path-find to the nearest food, wood or stone, gather it and carry
  it home to the stockpile.
- They eat from the stockpile, starve without food, and grow old and die.
- With spare food the village raises new villagers; with wood and stone it
  builds houses that raise the population cap.
- Felled forest and quarried hills turn to grass; berry bushes regrow.
- Save and load the whole world, RNG included, so a loaded game continues
  exactly as it would have. Saves are versioned (`core/sim/src/save.rs`).

## Working on the Rust core

```sh
cargo test                       # unit + determinism tests
cargo clippy --all-targets
cargo fmt
cargo run --release -p theomachy-headless -- --seed 7 --ticks 20000 --map
```

The headless runner prints population and stockpiles over time, the final
state hash, and with `--map` an ASCII map (`~` water, `.` grass, `T` forest,
`^` hills, `*` berries, `@` villagers, `H` home). `--regions` prints the
region map (a letter per region) and the most crowded regions.

Rules to keep the simulation deterministic:

- No `f32`/`f64` in simulation state or logic. Use integers or fixed-point.
- All randomness through the world's `Rng` (seeded ChaCha8). Never `rand::thread_rng`, time, or addresses.
- No iteration over `HashMap`/`HashSet`. Use `Vec`, `BTreeMap`, or sort first.
- Player actions enter only as `Command`s queued for the next tick.
- If you change gameplay, the determinism tests still must pass; if you
  change the RNG or hash, expect saves and replays to break.
- If a saved struct changes shape, bump `SAVE_FORMAT_VERSION`.

### Changing the C ABI

`core/ffi/src/lib.rs` and
`unity/Assets/Theomachy/Scripts/Native/TheomachyNative.cs` mirror each other
exactly. Change both together and bump `THEO_ABI_VERSION` / `AbiVersion`; the
C# side refuses to run against a mismatched plugin with a clear error.

## Design and roadmap

See [docs/DESIGN.md](docs/DESIGN.md) for the design notes (region map, chunked
generation, simulation tiers, terrain rendering, crate choices) and the
milestone order, and [docs/ROADMAP.md](docs/ROADMAP.md) for the version plan
to 1.0 and 2.0.

## License

MIT, see [LICENSE](LICENSE).
