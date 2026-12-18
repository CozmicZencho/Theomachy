# Species: biology design and plan

Status: agreed design (Dec 2026), built in 0.6.1 (biology on the old two
species) and 0.6.2 (the seven starting species below). Numbers are starting
points to tune in headless, not final balance.

**Roster change (Cozmic, Dec 18):** no Humans; the game is purely fantasy.
The seven starting species are Gorathi (orcs), Sauran, Grivven (goblins),
Varkathi (hobgoblins), Ursari (bearfolk), Aelvari (elves) and Mirethi
(amphibious, frog-like). Grivven and Varkathi branch from the same family
tree: Grivven are short, green, short-lived and breed in numbers; Varkathi
are taller, orange and sturdier. Vargari, Durnari and Avarin from the first
draft are not in the roster; their rows below are kept only as ideas.

All species are our own designs: none is taken from *Nebula's Civilization*
or from any other book or game.

## The rule: biology, not culture

A species is a **body**, not a culture. Its row in the trait table may say how
long its people live, how much they eat, how fast they walk, what climate
suits them and how crowded they can live. It never says that they are
aggressive, peaceful, clever, primitive, devout, loyal or advanced.

Temperament, faith, politics, technology and identity come from the
simulation: from each person's inherited and learned personality, from the
land they live on, from what happened to them, and from the gods. Two tribes
of one species can end up with different gods, governments and customs, and
one god can be worshipped by several species.

Biology may still shape behaviour **indirectly**, and that is fine because it
goes through needs, not labels. A hungry, high-metabolism people may raid
more often because it is hungry, not because its species is warlike. The test
for any species field is: *would this still make sense to a biologist?*

### Personality leanings are cultural (resolved in PR 15)

PR 15 first gave each species a personality leaning, which broke the rule
above. Cozmic chose (Dec 18) to move it to the tribe, and PR 15 now does:

- `SpeciesTraits` has no `personality` field.
- Each `Tribe` has a `culture: [Leaning; 8]`, rolled from the world `Rng`
  at founding (means 50, up to 15 either way), like 0.4's boldness and
  devotion.
- Founders and god-made people are rolled around their tribe's culture; a
  child is pulled a fifth of the way toward it from its parents' nature.
- A settlement that breaks away and founds a tribe takes its parent's
  culture, each leaning drifted up to 6.
- A child's species is its parents'; only two people of the same species
  have a child together.

Individual quirks such as *long-lived* and *tireless* are biology of one
person and are fine as they are.

## Today (main, plus PR 15)

| Attribute | Where | State |
| --- | --- | --- |
| Stable id | `SpeciesId(u8)`, append-only, in saves, hash and C ABI (`TheoVillager.species`, `TheoTribe.species`) | Done |
| Lifespan | `min_lifespan` + random `lifespan_spread`, in ticks | Done |
| Fertility (cost) | `birth_food_cost`, multiplied by crowding | Done |
| Population density tolerance | `crowd_tolerance`, people per 100 land tiles; drives crowding levels 0 to 3 | Done |
| Age of maturity | PR 15: `ADULT_AGE_PERCENT` = 15% of `min_lifespan`, only for choosing parents | Partial, global rule |
| Personality leaning | Not a species attribute: `Tribe::culture` (PR 15) | Done, as culture |
| Name for UI | `SpeciesTraits::name` (headless only; not in the ABI) | Done |

Everything else is a global constant shared by every species today: hunger
per tick and its thresholds (`EAT_AT_HUNGER`, `STARVE_AT_HUNGER`), step time
(`MOVE_TICKS`), gather time and load, house capacity, sickness odds, fatigue
(PR 15) and explore radius (PR 15). Those constants are where most new
species fields plug in.

Two smaller findings:

- A child's species comes from `tribe.species`. Once people convert and
  settlements change hands (0.5.4), a tribe can hold several species, so a
  child's species should come from its parents. Parents of different species
  have no children for now (no hybrids), so the parent picker should only pair
  people of the same species.
- Start tribes get species by `i % SPECIES.len()`. With eight species that
  hands out species with no regard to land. Until 0.8, keep it for tests but
  let `GameSetup` choose per seat; from 0.8, species homelands come from
  world generation (see the plan).

## Attribute map: now, soon, later

"Now" means it hooks into a system that exists today or in PR 15, as an
integer percent of the human value (100) or an integer amount.

| Attribute | Fits | Hooks into | Notes |
| --- | --- | --- | --- |
| Lifespan (average and max) | Done | `min_lifespan`, `lifespan_spread` | Average = min + spread / 2; max = min + spread |
| Age of maturity | Now | Per-species `adult_age` in ticks, replacing the 15% rule | Children under it don't work, carry or found settlements, and can't be parents |
| Fertility | Now | `birth_food_cost` (done) plus `fertility`: percent chance a growth check that has food and room produces a birth | 100 = today's behaviour |
| Metabolism | Now | Hunger gain per tick, percent | Hunger becomes fixed-point (x100) in a `u32` so 85% and 135% are exact |
| Starvation endurance | Now | `STARVE_AT_HUNGER` per species | How long a person survives without food |
| Endurance | Now (PR 15) | Fatigue gain, percent | Lower is better |
| Size and strength | Now (partly) | Carry load, percent; people per house (`HOUSE_CAPACITY`) | Combat strength waits for raids (0.5.5) and war (0.13) |
| Movement speed | Now | Per-step progress accumulator: progress += speed each tick, step at 300 | Replaces the flat `MOVE_TICKS`; `step_progress_permille` reads the accumulator |
| Disease resistance | Now | Crowding sickness odds, percent | Later also plague and climate sickness |
| Density tolerance | Done | `crowd_tolerance` | |
| Sensory range | Now (PR 15) | `EXPLORE_RADIUS` per species, and how far a person notices food | Scouting, ambush and night in 0.13 |
| Gathering efficiency | Now | Gather time per resource (food, wood, stone), percent | |
| Terrain affinity | Now, coarse | Weight per current `Terrain` kind when a tribe picks land to settle | A stand-in until climate; no penalties yet |
| Temperature tolerance | 0.8 | Climate per region | Comfort band plus tolerance width |
| Precipitation | 0.8 | Climate per region | |
| Elevation | 0.8 | Elevation exported from world gen | Avarin and Durnari like it high |
| Biome | 0.8 | Biome per region | |
| Freshwater | 0.8 | Rivers, lakes, coast | Mirethi depend on it |
| Diet and food sources | 0.8 to 0.10 | Food kinds (plants, game, fish, later crops) | Today there is one food (berries), so diet has nothing to choose between |
| Swimming, climbing, gliding | 0.8 | Terrain movement costs | Mirethi and Saurans fast in water; Avarin cross rough ground |
| Mitigation (clothing, shelter, fire, irrigation) | 0.10 to 0.11 | Buildings and technology widen tolerance bands | |
| Combat (strength, reach, speed) | 0.5.5 (raids), 0.13 (war) | Raid and battle outcomes | |
| Regional adaptation | After 0.8, likely 0.15 or 1.x | Climate plus generations | See its own section |

## Species roster and trait matrix

100 is a middling reference body for every percent column (no species is the reference). Higher is better except Metabolism and
Fatigue, where lower is better. Ticks are at speed 1 (10 ticks/s).

### Now columns (built, 0.6.2)

| Id | Species | Lifespan min + spread | Adult at | Birth food | Fertility % | Metabolism % | Starve at % | Fatigue % | Carry % | Per house | Move % | Sickness resist % | Crowd tolerance | Sight (tiles) | Gather food / wood / stone % | Land: open / forest / hills / berries % | Tint |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | Gorathi | 5,000 + 2,500 | 750 | 18 | 110 | 125 | 100 | 95 | 150 | 3 | 100 | 120 | 22 | 7 | 95 / 115 / 120 | 120 / 90 / 120 / 90 | dark olive |
| 1 | Sauran | 7,500 + 4,000 | 1,100 | 20 | 90 | 75 | 140 | 105 | 110 | 4 | 90 | 110 | 15 | 8 | 110 / 90 / 100 | 100 / 100 / 80 / 120 | teal |
| 2 | Grivven | 3,500 + 1,500 | 450 | 8 | 140 | 80 | 75 | 110 | 70 | 6 | 105 | 80 | 30 | 9 | 100 / 85 / 90 | 100 / 120 / 100 / 100 | bright green |
| 3 | Varkathi | 5,500 + 2,500 | 800 | 16 | 100 | 110 | 100 | 90 | 120 | 4 | 100 | 105 | 20 | 8 | 100 / 105 / 110 | 110 / 100 / 110 / 90 | orange |
| 4 | Ursari | 7,000 + 3,000 | 1,200 | 22 | 80 | 130 | 150 | 90 | 140 | 3 | 95 | 115 | 14 | 8 | 125 / 110 / 90 | 80 / 130 / 100 / 120 | brown |
| 5 | Aelvari | 14,000 + 6,000 | 2,400 | 30 | 60 | 85 | 110 | 100 | 85 | 4 | 110 | 90 | 12 | 10 | 120 / 110 / 75 | 90 / 140 / 70 / 110 | pale silver |
| 6 | Mirethi | 5,000 + 2,500 | 750 | 12 | 125 | 100 | 90 | 110 | 90 | 4 | 85 | 85 | 20 | 8 | 130 / 85 / 70 | 110 / 90 / 60 / 130 | aqua |

Fertility above 100 is the chance of twins. Land affinity weighs each kind
of tile when a tribe picks a region to settle (a coarse stand-in until
climate, 0.8).

Not in the roster (first-draft ideas only):

| Species | Lifespan min + spread | Adult at | Birth food | Fertility % | Metabolism % | Starve at % | Fatigue % | Carry % | Per house | Move % | Sickness resist % | Crowd tolerance | Sight (tiles) | Gather food / wood / stone % |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Vargari | 4,500 + 2,000 | 650 | 12 | 120 | 125 | 85 | 80 | 100 | 4 | 120 | 100 | 18 | 11 | 120 / 90 / 85 |
| Durnari | 9,000 + 3,000 | 1,400 | 18 | 80 | 95 | 120 | 75 | 130 | 5 | 80 | 120 | 28 | 7 | 85 / 90 / 140 |
| Avarin | 5,500 + 2,500 | 850 | 16 | 90 | 120 | 85 | 100 | 70 | 4 | 140 | 100 | 16 | 12 | 105 / 80 / 80 |

### Later columns (need climate, biomes and food kinds, 0.8+)

| Species | Comfort temperature | Tolerance width | Wetness | Elevation | Freshwater need | Diet (plants / game / fish) | Movement extras |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Human | Temperate | Wide | Any | Low to mid | Normal | 50 / 30 / 20 | None |
| Sauran | Hot | Narrow, steep in the cold | Wet | Low | Normal | 30 / 40 / 30 | Swims well |
| Vargari | Cold to cool | Medium, poor in heat | Dry to moderate | Any | Normal | 20 / 65 / 15 | Fast over open ground |
| Gorathi | Temperate to warm | Medium | Dry to moderate | Mid (plains, hills) | Normal | 40 / 45 / 15 | Ignores rough-ground slowdown |
| Aelvari | Temperate | Medium | Moderate to wet | Low to mid | Normal | 70 / 20 / 10 | Fast through forest |
| Durnari | Cool to cold | Medium | Any | High | Low | 45 / 40 / 15 | Climbs well, slow in water |
| Mirethi | Warm | Medium | Very wet | Low | **High**: suffers far from water | 35 / 10 / 55 | Fast in water, slow far from it |
| Avarin | Cool to temperate | Medium | Dry to moderate | High | Normal | 60 / 25 / 15 | Crosses hills and gaps as if flat |

### Each species in one line

- **Gorathi**: big and strong: carry and quarry well, resist sickness, but
  eat a lot and fit three to a house. Like open land and hills.
- **Sauran**: cold-blooded. Eat little and survive hunger long, live long, but
  breed slowly, need room, and (0.8) do badly in the cold.
- **Grivven**: small and short-lived: grow up fastest, breed often and
  cheaply (twins are common), pack six to a house and tolerate crowding, but
  starve quickly, carry little and fall sick easily.
- **Varkathi**: the Grivven's taller kin: sturdy all-rounders that tire
  little and carry well, with average breeding. The closest to a
  generalist.
- **Ursari**: bearfolk: huge appetites but the longest hunger endurance,
  strong foragers and carriers, slow to breed and needing room. Like forest
  and berries.
- **Aelvari**: very long lives and skilled foragers, but very slow to mature
  and breed, and need the most room. Like forest.
- **Mirethi**: fast breeders (often twins) and the best foragers, but frail,
  slow on land and poor at stone; (0.8) tied to freshwater.

## Environmental suitability (0.8 on)

Suitability is a **spectrum, never a wall**. No region is forbidden to any
species.

- Each factor (temperature, precipitation, elevation, biome, freshwater
  distance, local food kinds) gives a score 0 to 100 from integer bands: 100
  inside the species' comfort range, falling linearly over its tolerance
  width, with a floor (for example 30) so the worst land is hard, not lethal.
- A region's suitability for a species is the weighted average of its
  factors, an integer 0 to 100.
- Below 100, effects scale smoothly: more food needed, lower fertility,
  slower maturity, more sickness. These are the same knobs as the "now"
  columns, so there is one code path for biology.
- **Mitigation** widens tolerance bands rather than adding special cases:
  clothing and fire widen the cold side, shelter and stone houses widen both
  sides (0.10), irrigation and wells shorten freshwater distance (0.11).
  Technology never changes a species' table row.
- Species homelands: from 0.8, world generation seeds each species' first
  tribes in regions that suit it, so a species starts where it belongs and
  spreads out by its own choices.

Because climate is static for a world (or changes slowly by rule),
suitability is computed once per region per species at world generation and
when climate changes, not per tick.

## Regional adaptation (long term)

Populations slowly adapt to where they live, without ever changing their
`SpeciesId`.

- Each person carries a tiny inherited adaptation, for example three signed
  bytes (heat, cold, aridity), passed on like personality nature: mean of the
  parents plus a small drift toward the climate of the birth region and a
  small mutation, clamped to a modest range (for example plus or minus 20
  percent of a tolerance band).
- It shifts that person's comfort band, so a line of Saurans that stays in
  the desert for many generations becomes noticeably better at heat and
  dryness than wetland Saurans.
- When a tribe's average adaptation passes a threshold, the UI can name it as
  a regional variant ("dune Saurans"). The name is a presentation label read
  from state; the sim reads only the numbers.
- Further divergence into a new species is out of scope until an
  evolutionary system gives a reason for it.

Needs: climate (0.8) and enough generations in a game to matter, so this fits
the long-game balance work in 0.15, or a 1.x update.

## Balance

No species may be best at everything, and each should have a land where it is
the strongest choice.

1. **Trade-off axes.** Each species pays for what it gets along a few
   biological trade-offs:
   - *Slow and long-lived* (long life, late maturity, low fertility, high
     birth cost) against *fast and short-lived*.
   - *Big* (carry, strength, sickness resistance) against *cheap* (low
     metabolism, more per house).
   - *Specialist* (narrow comfort band, strong at home) against *generalist*
     (wide band, average everywhere).
2. **Pareto test in `cargo test`.** For every pair of species A and B, A must
   be strictly worse than B in at least one "now" column. This catches a row
   that silently dominates another after a tweak.
3. **Point budget, as a guide.** Each column gets a weight (value per percent
   above or below Human), and each species' weighted sum stays within a band
   around zero. The weights come from headless results, not guesses, and are
   documented next to the table.
4. **Headless trials.** `theomachy-headless --species-trial` runs each species
   alone, then each pair, over many seeds for 20,000 ticks, and prints
   population, births, deaths by cause, food per person and land held. Target
   at first: on today's map, every species ends within about 15% of the average species'
   population; from 0.8, each species wins on its home land and loses off it.
   This is a tool, not a CI gate: CI keeps gating only on determinism and the
   performance budget.
5. **Table fingerprint test.** A test hashes the `SPECIES` table and compares
   it to a constant. Editing any row fails the test until the constant is
   updated, which is the reminder to bump `SIM_VERSION` and re-record the
   golden replay.

## Technical design

- **Data stays a const table** in `core/sim/src/species.rs`, indexed by an
  append-only `SpeciesId(u8)` (append-only from 1.0; renumbered once in
  0.6.2): 0 Gorathi, 1 Sauran, 2 Grivven, 3 Varkathi, 4 Ursari, 5 Aelvari,
  6 Mirethi.
  A const table is compiled in, so every peer has the same rules whenever
  `SIM_VERSION` matches. If modding is wanted later, the table can move to a
  data file embedded with `include_str!`; its hash then joins `SIM_VERSION`
  in the multiplayer handshake.
- **Integers only.** Percent fields multiply in `u64` and divide once, with
  truncation, and products of several percents are combined in one place.
  Hunger and movement move to fixed-point accumulators so non-round percents
  are exact.
- **Group the fields.** `SpeciesTraits` grows into small sub-structs
  (`life`, `body`, `work`, `senses`, later `climate`, `diet`) so the table
  stays readable at eight rows.
- **Effective biology cache.** Each tribe (later each settlement) keeps a
  derived, non-serialized `Biology` struct: its species' row adjusted by
  region suitability and mitigation. It is rebuilt on the tribe's own think
  slot, and rebuilt after load, so per-tick code reads one cached struct.
  Because it is pure derived data it adds nothing to saves or the hash.
- **Saves and hash.** `SpeciesId` is already in saves and the state hash.
  New per-person state (fixed-point hunger, move progress, later adaptation)
  is serialized and hashed, with a `SAVE_FORMAT_VERSION` bump each time.
  Every row change is a `SIM_VERSION` bump and golden replay re-record.
- **Unity.** Unity maps `species` to a model, using a tinted placeholder
  until art exists. One ABI addition is worth making when the UI needs it:
  `theo_species_count` and `theo_species_info` (name and a few display
  numbers), so the Unity UI never hard-codes species data. That is an ABI
  bump with the matching C# change.
- **Mixed tribes.** Each person's species is their own; a tribe's species
  becomes "the species most of its people are", for display. Biology is
  applied per person from their own species.

## Performance at the 32-god scale

The benchmark (`headless --bench`: 512x512, 32 gods, 10,000 ticks) runs at
about 0.39 ms/tick mean against a 6 ms budget (PR 15 figures).

- **Table lookups**: `traits()` is a bounds-checked index into a static array
  of eight small rows, which stays in cache. Negligible.
- **Per-person, per-tick cost**: a few extra integer multiplies (hunger,
  movement, fatigue), reading the cached `Biology`. Even at 50,000 people
  that is well under 0.1 ms/tick.
- **Suitability**: computed per region per species at world generation. With
  around 2,600 regions on the largest map and eight species, that is about
  21 KB, and no per-tick work.
- **Adaptation**: about 3 bytes per person, and updated only at birth.
- **Background tier (0.8)**: aggregate regions use the same `Biology` numbers
  in their per-region formulas, so species cost nothing extra there.
- **Watch item**: per-tile species checks inside path search (swimming,
  climbing) would be the one real cost. Keep them as per-species movement
  cost tables looked up per tile kind, not branches.

The `--bench` budget catches regressions, and each species micro version
should report its bench numbers in the PR.

## Plan by version

Each step is a micro version with its own `SIM_VERSION` bump where rules
change. Nothing below starts until this design is reviewed.

| When | Step |
| --- | --- |
| **0.5.2 (PR 15, before merge)** | Move personality leanings from species to tribe culture. Done in PR 15. |
| **0.5.4** | Children take their parents' species; parents must share a species. |
| **0.6.1** | Species biology v1 on the two existing species: grouped table, adult age, fertility, fixed-point metabolism, starve-at, fatigue, carry and per-house, move accumulator, sickness resistance, sight, gather rates. Pareto and fingerprint tests. `headless --species-trial`. Built (see notes below). |
| **0.6.2** | The six new species as table rows (ids 2 to 7) with placeholder tints in Unity, coarse terrain affinity for picking land, `GameSetup` choice of species per seat, `theo_species_info` in the ABI. Balance pass in headless. Built. |
| **0.9 on** | Species emblems on the far-zoom map and in the UI (fur tuft for beastkin, scale for lizard-kin), then 3D models per species as art arrives. Unity only. |
| **0.8** | Climate, biomes, elevation and freshwater feed suitability; homelands from world gen; food kinds and diets; swimming, climbing and gliding movement costs. |
| **0.10** | Shelter and building mitigation; housing types per body size. |
| **0.11** | Technology mitigation: clothing, fire, irrigation, wells widen tolerance bands. |
| **0.5.5 and 0.13** | Body size, strength, speed, endurance and senses feed raids, then war. |
| **0.14 to 0.15** | Balance across all species with AI gods on the largest world; regional adaptation if there is room, otherwise 1.x. |

Notes on 0.6.1 as built:

- Adult age only gates who can be a parent. Founders and god-made people
  start at age 0, so "children don't work or found settlements" waits until
  people can start at an adult age.
- Fertility above 100 counted as 100 until 0.6.2 made the rest the chance
  of twins.
- Fatigue has no stored remainder: the gain is spread exactly over each
  person's 100-tick beat (`per_beat`). Walking tires at half the work rate.
- Gathering speed uses the resource of the tile actually worked.
- No `Biology` cache yet: with no suitability there is nothing to adjust,
  so per-tick code reads the static table row. The cache arrives with
  suitability (0.8).
- Trial (8 seeds, 64x64, 20,000 ticks): alone, Saurans end at 105% of
  Human's population; side by side, 93%. Bench unchanged (0.70 ms/tick mean
  against 0.68 on main, same machine).

Notes on 0.6.2 as built:

- Humans are gone and the roster is the seven above (ids renumbered; save
  format 16, replay format 2, ABI 7).
- `PlayerSetup::species` chooses a seat's species; `None` takes them in
  turn. There is no species picker in Unity's new-game screen yet.
- `theo_species_count` and `theo_species_info` (name, tint, a few display
  numbers). Unity draws each person in their species' tint with a rim in
  their tribe's colour, and reads names from the plugin.
- Trial (8 seeds, 64x64, 20,000 ticks): alone, every species ends between
  86% (Ursari) and 111% (Sauran, Mirethi) of the mean; side by side, every
  pair between 82% and 117%. Bench 0.78 ms/tick mean.

Decided (Dec 18): 0.6 is species and creature domains, and AI rival gods
move to 0.7, so they are built and balanced with all seven species already
in play.

## Open questions

- Hybrids between species: never, or a rare biological rule later?
- Should a god's opening domain (0.6) favour any species, or stay species-
  blind? Species-blind fits the rule that species and gods are independent.
- How many species in one match by default: all seven, or a subset chosen
  per world so a small map isn't crowded with peoples?
