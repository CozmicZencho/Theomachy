# Rust core

The root `CLAUDE.md` hard rules apply to everything here. In particular: no
floats, no unseeded randomness, and no hash-map iteration in `sim`.

## Crates

- `sim`: the whole game. It has no I/O, no engine, and no wall-clock time.
  - `lib.rs`: `World`, villagers, economy, `Command`s, and `state_hash`.
  - `map.rs`: tiles, map generation from integer value noise, and BFS pathfinding.
  - `clock.rs`: turns wall time into ticks (pause and speed).
  - `rng.rs`: `Rng` (ChaCha8) and `hash2`, a stateless coordinate hash for generation.
  - `save.rs`: versioned saves (`THEO` magic, a `u16` version, then postcard).
- `ffi`: the C ABI over `sim`. Every function null-checks its pointers. Bulk
  data is copied into buffers the caller owns, and no Rust pointers leak out
  except the opaque handle. Struct sizes are pinned by a test.
- `headless`: a terminal runner that prints stats, the state hash and an
  ASCII map.

## Conventions

- Iteration order must be stable. Villagers are processed in `Vec` order,
  deaths are removed afterwards, and births are appended.
- Map generation must stay a pure function of `(seed, x, y)` so the world can
  be chunked later.
- Gameplay constants live at the top of `sim/src/lib.rs`. Retune them with
  `headless` across several seeds, not just one.
- Any change that alters simulation behaviour changes state hashes. That is
  expected, but the determinism tests must still pass: same seed and same
  commands give the same hash, and frame timing doesn't matter.
- Pinned values (the first RNG output, FFI struct sizes) are there to fail
  loudly. Update them only on purpose, together with a save-format or ABI
  version bump.
- Release builds use `panic = "abort"`, so a panic must never unwind into C#.
- Run `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and
  `cargo test` before pushing. CI uses the latest stable clippy, which can be
  stricter than your local toolchain.
