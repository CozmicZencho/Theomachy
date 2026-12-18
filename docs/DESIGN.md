# Design notes

Cozmic's design ideas for Theomachy, with where each one stands in the code
and how it should be built so the simulation stays deterministic and
multiplayer-ready.

The one rule behind most of this: **the Rust simulation decides what happens;
Unity only decides how it looks.** Anything that depends on the camera, the
frame rate or the player's machine must never feed back into the simulation.

## Design pillar: the world lives on its own — agreed Dec 2026

Theomachy borrows one idea from open-world sandbox RPGs such as Kenshi: the
world is driven by its own people. Their NPCs act on their own and things
happen whether or not the player is watching. The difference is that in
Theomachy **the player is not a character at all**. The player is a god:
never in the world, never giving orders, only influencing it.

What that means for every system:

- **NPCs and tribes choose for themselves.** Where to gather, when to build,
  when to settle a new region, who to follow and later who to fight are
  decisions the sim makes for each tribe and person, from their own state,
  needs and temperament. No `Command` ever says "tribe, do X".
- **Gods influence, they don't control.** Divine powers change the world
  (bless the land, create a person) or send signs (omens, later visions and
  dreams). A tribe weighs a sign against its own needs and temperament and
  may ignore it. A devout tribe usually heeds; a proud one may not.
- **Things happen away from the player.** The whole world simulates at full
  fidelity wherever the camera is (the hard rule on tiers already requires
  this). A tribe on the far side of the map grows, starves or expands while
  you look elsewhere, and the player learns about it afterwards.
- **Tribes don't need a god to act.** A tribe follows a god (its patron),
  but a god with no commands (an AI seat that does nothing yet, or an idle
  human) still has a living tribe. AI gods (0.7) add influence; they are not
  what makes tribes move.
- **Imperfect, readable choices.** Decisions use the world `Rng` for
  variety, but they come from state the UI can show (crowding, food,
  temperament, a heeded or ignored omen), so a player can see why a tribe did
  what it did.

Since 0.4, tribes already follow this: each one decides on its own when it is
crowded enough or bold enough to settle a neighbouring region, and which one,
and a god's only lever is an omen the tribe may heed or ignore.

## The ideas

### Personalities — built in 0.5.2 (Cozmic, Dec 18)

Every person is someone. Eight integer traits, 0 to 100: loyalty, ambition,
piety, sociability, boldness, diligence, curiosity and temper. They come
from three places:

- **Inherited.** A child's inborn *nature* is the mean of its parents',
  pulled a fifth of the way toward its tribe's culture, plus a mutation
  large enough that siblings differ. Only nature passes on, never scars, so
  a famine marks one generation and not every generation after it.
- **Culture-leaning, overlapping.** Each tribe has a culture, a mean and
  spread per trait (`Tribe::culture`), rolled at founding around 50 (up to
  15 either way). Founders and god-made people are rolled around it, and
  children are pulled toward it. A settlement that breaks away takes its
  parent's culture, drifted up to 6 per trait. Species never carry
  leanings (species are biology only, `docs/SPECIES.md`), so two Sauran
  tribes can turn out zealous and skeptical. Spreads are wide, so a
  reserved person in a chatty tribe still happens.
- **Rare and innate.** About 1 birth in 40 brings a quirk neither parent
  had (tireless, long-lived, silver-tongued, iron-willed, visionary), and
  each parent's innate quirk passes on about a third of the time, so they
  run in families.
- **Learned.** Life leaves quirks that also shift the person's current
  traits: famine-scarred (hoards food, trusts the god less), miracle-touched
  (saw a blessing), plague survivor (wants room), bereaved (lost a parent),
  wanderer (founded a settlement), godmade (created by a god). Later
  micro versions add more (converts, raiders, dream witnesses).

Named characters (traitorous, opportunist, zealot, firebrand, mystic,
gossip, loner, toiler, timid, steadfast, seeker, skeptic) are read from
the trait mix for the UI; the rules read the traits, never the name. Small
founding groups drift apart, so one tribe can turn out mostly opportunists
and its neighbour mostly zealots.

### Utility AI — built in 0.5.3

People choose, nobody orders them. An idle person scores each thing they
could do (gather food, wood or stone, rest, pray, talk at the hearth, visit
the neighbours, explore) with integer weights from their needs and their
traits, adds a small whim, and does the best. The tribe's stores set how
much each resource is needed; diligence scales the will to work; fatigue
and low diligence pull toward rest; piety and hard times toward prayer;
sociability builds loneliness, and curiosity turns it toward strangers.
Everyone also has a lifelong liking for some kinds of work. So a tribe of
zealots spends visibly more time at the hearth praying, and a tribe of
gossips more time talking, from the same rules.

It stays cheap and deterministic: integer scores, ties to a fixed order,
each person thinking on their own beat (every 4 ticks, offset by id), each
tribe on its own slot of its 100-tick round, and bounded searches.

### Per-person faith and breakaways — built in 0.5.4

Belief belongs to people, not tribes. Each person follows a god with a
faith from 0 to 100. Left alone it settles where their piety puts it;
prayer, their god's miracles and fellow believers lift it; hunger,
crowding, a rival's miracle and strangers' talk wear it down. When people
of different gods talk (visitors at a neighbour's hearth, gatherers
meeting on unclaimed land, or a convert at home), each tries to sway the
other: conviction, sociability and a silver tongue against loyalty, an
iron will and the listener's openness. A doubter who is disloyal or
curious enough converts.

Gods are paid by belief itself (the sum of their believers' faith), so a
god gains from converts in a rival's tribe even before they break away.
When 60% of a settlement follows one rival god, it breaks away with its
share of the stores: into that god's tribe of the same people next door,
or as a new tribe. A tribe whose last settlement turns changes its god.
One species can split between gods, and a god can win a people it never
created. The player's lever is the same as always: miracles that shift the
odds, never an order.

### Tribe decisions: festivals and raids — built in 0.5.5

A tribe has no mind apart from its people. When it thinks, it reads its
temperament from them (their boldness, their faith in the patron) and
scores what it could do, like a person: a festival for its god when it is
devout and fed, a raid on a bordering tribe of another god when its people
are fierce, hungry, or see a rich, thinly held neighbour. A raid is one
step: the fiercest fifth of the tribe (never the timid) against the
defenders of one settlement, strength from their traits and numbers, luck
from the world `Rng`, deaths on both sides and food carried off. Raids
leave marks (veterans grow bolder and angrier; the raided grow loyal and
bitter) and make a tribe bank more food. So clashes come from who the
people are, not from a script. Full war is 0.13.

### Unity UI + Rust backend — in place
Rust owns all state and rules (`core/sim`); Unity renders and forwards input
through the C ABI (`core/ffi`). Keep it that way: when a feature needs new
data on screen, add a copy function to the ABI rather than duplicating rules
in C#.

### u64 world seed / map size — in place
`World::new(seed: u64, width, height)`. Map generation is a pure function of
the seed and tile coordinates, so a seed always gives the same world.

### Province / region id map — built in 0.3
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

### Full 3D with a campaign camera; LOD, culling and zoom — Unity side
Decided Dec 18 2026, replacing the earlier 2D and 2.5D plans: the game is
full 3D, viewed like the campaign map of Total War: Warhammer III, which is
how a god looks down on the world. Zoomed out, a strategic map (parchment
style, region borders) with markers for groups, notable people and
settlements, and species emblems (fur tuft for beastkin, scale for
lizard-kin). Zoomed in, the real place in 3D: distinct terrain and a
settlement's people walking about. The zoom level orchestrates what is
drawn (markers far, models close, LOD and culling between).

All of it is presentation only. Drive the map and the 3D world from the same
simulation data (terrain, elevation, region ids, people, settlements,
exported through the ABI); the simulation never knows the zoom level or
where the camera is. Starts with the 0.9 visual pass.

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

Version numbers for each milestone, and the species, AI-god and visual-pass
versions between them, are in `docs/ROADMAP.md`.

1. **Islands on the map.** Several islands and the region id map, which the
   rest builds on (done in 0.3).
2. **Tribes / tribal setup.** Villages become tribes that own regions, with
   their own stockpiles and identity, and decide for themselves when and
   where to expand (see the design pillar above).
3. **AI NPCs.** Tribe-level decision making (expand, gather, worship, fight)
   and smarter villagers. Keep AI decisions inside the deterministic sim.
4. **Full world generation.** Continents, climate, biomes, rivers, chunked
   generation at large sizes, and the background simulation tier to make
   large worlds affordable.
