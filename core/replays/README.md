# Replays

`golden.threplay` is the cross-platform determinism check. CI plays it on
Windows, macOS (Intel and Apple Silicon) and Linux, in release builds, and
fails if any state hash differs from the one recorded in the file. `cargo
test` also plays it (`golden_replay_still_matches`).

It was recorded with:

```sh
cargo run --release -p theomachy-headless -- \
  --seed 7 --ticks 8000 --size 64 --ai-gods 3 --scripted \
  --record core/replays/golden.threplay
```

Four gods (one human, three AI seats), each with a tribe, issue scripted
blessings, creations, omens, dreams, domain choices and creature guidance
every 250 ticks, some of which the sim
refuses, over 8,000 ticks: long enough for houses, births, old-age deaths,
berry regrowth and tribes settling new regions.

## When it fails

A failure on one OS only is a real determinism bug: something in the sim
depends on the platform. Find it before merging.

A failure everywhere after a change to the rules means the change altered
outcomes, which is expected for gameplay changes. Then:

1. Bump `SIM_VERSION` in `core/sim/src/lib.rs`.
2. Re-record with the command above.
3. Commit the new `golden.threplay` together with the rules change.

Play any replay back with:

```sh
cargo run --release -p theomachy-headless -- --replay path/to/file.threplay
```

Replays saved from Unity (F6) land in the game's persistent data folder under
`replays/`.
