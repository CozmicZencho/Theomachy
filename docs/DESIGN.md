# Design notes

Cozmic's design ideas for Theomachy, with where each one stands in the code
and how it should be built so the simulation stays deterministic and
multiplayer-ready.

The one rule behind most of this: **the Rust simulation decides what happens;
Unity only decides how it looks.** Anything that depends on the camera, the
frame rate or the player's machine must never feed back into the simulation.

## The ideas

### Unity UI + Rust backend — in place
Rust owns all state and rules (`core/sim`); Unity renders and forwards input
through the C ABI (`core/ffi`). Keep it that way: when a feature needs new
data on screen, add a copy function to the ABI rather than duplicating rules
in C#.

### u64 world seed / map size — in place
`World::new(seed: u64, width, height)`. Map generation is a pure function of
the seed and tile coordinates, so a seed always gives the same world.

### Province / region id map — next, and worth doing early
A `u16` region id per tile, generated from the seed (for example, seed points
spread over each landmass and grown outward by BFS). It becomes the unit for
ownership, tribes, borders, background simulation and the map UI.

On the Unity side, use the classic grand-strategy technique: upload the region
ids as a texture once, and colour regions through a small lookup texture you
update when ownership changes. Borders come from a shader comparing
neighbouring ids. Nothing has to be re-meshed when a region changes hands.

### Chunked procedural world — yes for generation and rendering
Generation is already coordinate-pure (`hash2(seed, x, y)` noise), so any
chunk can be generated on its own and always comes out the same. Use chunks
for generating large worlds and for streaming meshes in Unity.

Keep simulation state independent of which chunks happen to be loaded. If the
camera loading a chunk could change what happens in it, two players looking
at different places would desync.

### Simulation scales: active vs. background — yes, tiered by importance
Two tiers is the right idea, but choose the tier from game state, not from
the camera:

- **Active**: full per-villager simulation every tick. For regions that matter
  by the rules of the game: the player's followers, contested regions, places
  a divine power touched recently.
- **Background**: aggregate per-region numbers (population, stock, growth)
  updated on a slower cadence, for example every 10 ticks.

Promotion and demotion happen at tick boundaries by deterministic rules, so
every peer and every replay makes the same choice. Promotion seeds villagers
from the aggregates with the world RNG.

### Paper-to-3D terrain map; LOD, culling and zoom crossfade — Unity side
These are presentation only and can be as elaborate as you like. Drive both
the paper map and the 3D terrain from the same simulation data (terrain, and
later elevation and region ids exported through the ABI). Crossfade on zoom
in Unity; the simulation never knows the zoom level.

The core currently exports terrain type per tile. Exporting the elevation
value it already computes is the first ABI addition this needs.

### Visual theme: gods above, history below — agreed Dec 2026
Two looks, each where it fits:

- **Celestial** for menus and loading screens (the god's view from the
  heavens): night sky, drifting starfield, faint nebulae, the rim of a world
  glowing below, gold title type, night-blue panels with gold edges. Placeholder
  in `unity/Assets/Theomachy/Scripts/UI/CelestialBackdrop.cs` and `MenuGui.cs`.
- **History** for the in-game map and HUD (the mortal world): parchment, ink
  borders, illuminated-manuscript touches, in the spirit of a grand-strategy
  map. Not built yet; the in-game HUD is still plain IMGUI.

Celestial also sets the game apart from other god games and grand-strategy
titles, so if one look has to win somewhere, pick celestial. Like everything
in Unity, both are presentation only and never feed the sim.

### Crates
- **`rand_chacha`** — adopted. `Rng` wraps `ChaCha8Rng`, whose output per seed
  is covered by the crate's stability promise, and it serializes into saves.
  Avoid `rand::thread_rng()` and anything OS-seeded anywhere in the sim.
- **`serde`** — adopted. Every world type derives `Serialize`/`Deserialize`.
- **`bincode` → `postcard` instead.** bincode was declared unmaintained in
  2025 ([RUSTSEC-2025-0141](https://rustsec.org/advisories/RUSTSEC-2025-0141)).
  `postcard` is a maintained, compact serde format with a documented, stable
  wire format. Saves carry a `THEO` magic and a format version
  (`core/sim/src/save.rs`), so old saves fail clearly instead of decoding
  into garbage. Bump the version whenever a saved struct changes shape.
- **`noise` / `fastnoise-lite`** — use with care. Both compute in floating
  point, and float results can differ across CPUs, compilers and platforms
  (fused multiply-add, `sin`/`cos`/`sqrt` implementations). Options, best
  first:
  1. keep integer or fixed-point noise in the sim (what the core does now);
  2. use float noise only for one-off generation, and send the generated map
     inside saves and multiplayer handshakes so nobody regenerates it;
  3. use float noise only for visuals in Unity.

  Never use floats in the ongoing per-tick simulation.

## Milestones, in order

1. **Islands on the map.** One island exists today. Next: several islands and
   the region id map, which the rest builds on.
2. **Tribes / tribal setup.** Villages become tribes that own regions, with
   their own stockpiles and identity.
3. **AI NPCs.** Tribe-level decision making (expand, gather, worship, fight)
   and smarter villagers. Keep AI decisions inside the deterministic sim.
4. **Full world generation.** Continents, climate, biomes, rivers, chunked
   generation at large sizes, and the background simulation tier to make
   large worlds affordable.
