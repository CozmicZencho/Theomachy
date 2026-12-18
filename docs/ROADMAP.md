# Roadmap: 1.0 single-player, 2.0 multiplayer

Theomachy ships as a single-player **1.0**, then gains multiplayer in **2.0**.
The goal is that 2.0 is the same game with a network layer added, not a
rewrite: the rules, saves and balance players learned in 1.0 carry over
exactly, and a 2.0 match plays the same way a 1.0 game does.

That only works if 1.0 is built as a multiplayer game with one human in it.
Most of the hard part (a deterministic, fixed-tick Rust core with commands and
a state hash) is already in place. This document lists what is still missing,
in the order to build it, and the rules each milestone must keep.

## Where the code stands today

Already multiplayer-ready:

- Deterministic sim: integers only, seeded ChaCha8 `Rng`, stable iteration.
- Fixed ticks, with pause and speed in the Rust `Clock`.
- Player input enters as a `Command`, applied at a tick boundary.
- `World::state_hash()` and tests proving same seed + same commands give the
  same hash regardless of frame timing.
- Versioned saves (`THEO` magic, `SAVE_FORMAT_VERSION`) with a round-trip
  hash test.
- `core/headless` runs the sim without Unity and is meant to become the server.

Missing, and much cheaper to add now than after four milestones of content
(all closed in 0.2.1 to 0.2.5; kept here for the reasoning):

| Gap | Why it matters for 2.0 |
| --- | --- |
| Commands don't say **who** issued them or **for which tick** | Lockstep needs every peer to apply the same commands on the same tick in the same order. |
| There is one god, one `home`, one `stockpile` | Every per-player thing (faith, followers, powers) must be keyed by player from the start, or every system gets rewritten in 2.0. |
| `Clock` (pause/speed) lives inside `World` and its save | In multiplayer the server owns pause and speed; one player's machine must not. |
| No command validation | A peer can send any command. The sim must deterministically reject invalid ones (cost, range, ownership), never Unity. |
| No replay files | A replay (seed + command log) is the 2.0 network stream written to disk. It is also the best desync and regression test. |
| Determinism is only tested on one OS | Windows, macOS (Intel and Apple Silicon) and Linux must produce identical hashes. |
| Integer overflow behaves differently in debug and release | Debug builds abort on overflow and release builds wrap, so the same game could diverge between builds. |
| No single "sim version" | Peers, saves and replays need one number that says "these rules are identical". |

## Version plan: 0.1 to 1.0

### Version numbers: major.minor.micro

Versions have three parts, for example **0.2.1**:

- **Major** (the `1` in 1.0): a full release. 1.0 is single-player, 2.0 adds
  multiplayer.
- **Minor** (the `2` in 0.2): one playable, tested step toward the next
  release, as in the table below. A minor version is done when its "done
  when" holds and CI is green.
- **Micro** (the `1` in 0.2.1): one small, self-contained piece of a minor
  version, merged on its own with CI green. Each minor version is split into
  micro versions before work starts; the last micro version is the one that
  meets the "done when".

Minor numbers keep counting past 9: after 0.9 comes **0.10**, then 0.11 and
so on (0.10 is later than 0.9, not equal to 0.1). The game can take 20 or
more minor versions before 1.0; new milestones are inserted where they fit
and the later numbers shift.

After each micro version merges, set `version` in the root `Cargo.toml` to
it and tag it (`v0.2.1`). `SIM_VERSION` is separate: it bumps whenever rules
change, which can happen several times inside one micro version.

Each pre-1.0 minor version is one playable, tested step:

| Version | Scope | Done when |
| --- | --- | --- |
| **0.1** | Starter: one island, villagers gather and build, Bless and Spawn, pause/speed, versioned saves, Unity renders it. | Done. |
| **0.2** | Phase 0, multiplayer foundations: players and an empty pantheon slot per god, stamped commands, `Session` owning the clock, validation in the sim, replays, `SIM_VERSION`, one overflow behaviour. | Done: a Unity replay reproduced its final hash in headless, and CI plays the golden replay on Windows, macOS and Linux. |
| **0.3** (done) | Milestone 1, islands: several islands and the per-tile region id map, exported to Unity; region colours and borders drawn there. | Same seed gives the same islands and regions on every OS; regions visible in Unity. |
| **0.4** (done) | Milestone 2, tribes: villages become tribes that own regions, each with its own stockpile and identity, and each following a god (`PlayerId`). Tribes decide on their own when and where to settle new regions; gods only influence them (omens). The overpopulated modifier arrives here, per region. A second species. | Two tribes on one map, each following a different god, with ownership shown in Unity. |
| **0.5** (done) | Milestone 3a, tribe AI (after the CI performance benchmark, below): tribes decide to expand, gather, worship and fight, inside the sim on the world `Rng`. Fights are simple raids; real war comes in 0.13. Villager personalities and per-person faith spread by word of mouth, then dream omens (see Future ideas), with conversion to rival gods and settlements breaking away (see Future ideas). | A headless run of 20,000 ticks over several seeds shows tribes growing and clashing with no player input. |
| **0.6** | Species and domains: species biology v1, then the seven starting species (no Humans) as table rows with placeholder tints (plan in `docs/SPECIES.md`, 0.6.1 and 0.6.2). The opening: each god chooses a creature domain and wins its first believer through cheap creature miracles (see Future ideas). | Seven species play side by side in headless with no one dominating (the Pareto test), each visible in Unity, and a god can start with only a domain and win a first believer. |
| **0.7** | Milestone 3b, AI rival gods: AI gods issue the same `Command`s a human does, choose domains, and send omens and dreams. First real versus game: you against AI gods. Gods-met panel and simple god diplomacy (talk, agree on enemies or non-interference). Also an in-process lockstep test: two `Session`s fed the same inputs stay hash-identical. | You can play and finish a match against 3 or more AI gods. |
| **0.8** | Milestone 4, full world generation: continents (each a mainland plus its nearby islands, sharing a climate and geography), climate, biomes, rivers, ecosystems, natural disasters, species homelands, chunked generation, the background simulation tier. All player gods start on one shared continent; the **Old World** (see Future ideas) lies beyond it. | A 32-god-sized world generates identically on every OS and keeps up at speed 5 within the performance budget. |
| **0.9** | Visual pass, the start of 2.5D: terrain height from world generation's elevation, people and creatures drawn as walking sprites (placeholders per species) instead of dots, smooth movement between tiles. Unity only, plus an elevation export in the ABI; the sim never knows the camera. | A seed's world shows hills and valleys, and its people and creatures visibly walk about, with no change to any state hash. |
| **0.10** | Milestone 5, city building: villages grow into towns and cities, with buildings, districts, roads and specialised jobs, placed by the tribes themselves; gods steer them through visions (see Future ideas). | A tribe left alone for 50,000 ticks grows a town with several kinds of buildings, shown in Unity. |
| **0.11** | Milestone 6, scientific advancement: each people gains knowledge over time and moves through eras; discoveries unlock buildings, tools and units, and gods can inspire or suppress them. | Two tribes on one map reach different eras through play, and the difference shows in what they build. |
| **0.12** | Milestone 7, communities and nations: tribes join into communities (chiefdoms, city leagues) and then nations, with a capital, borders made of regions, and relations between peoples (peace, tribute, alliance, rivalry). | Nations form and split on their own in headless over several seeds, with their borders shown in Unity. |
| **0.13** | Milestone 8, war: armies raised from population, supply, battles and sieges decided in the sim, and regions changing hands, between tribes, communities and nations. Tech from 0.11 matters. | A war between two nations plays out to a peace with regions conquered, reproducibly from a replay. |
| **0.14** | Versus game loop: divine powers and their costs, faith, win conditions, balance against AI gods on large maps. | A full match against many AI gods ends in a win or a loss, and the numbers are tuned with headless across many seeds. |
| **0.15** | Scale and balance: late-game performance on the largest 32-god world, long-game balance across all systems. | A late-game 32-god world keeps up at speed 5 on the minimum-spec machine. |
| **0.16** | Release candidate: content freeze, save migrations, settings, tutorial, UI polish, real play sessions kept as replay regression tests. | Everything in the 1.0 release checklist below holds. |
| **1.0** | Single-player release. | Shipped. |

More milestones can go in between (for example trade, religion and
culture, or more species with their own art): add a row where it fits and
renumber the ones after it. AI rival gods stay early (0.7), so every later
system is built and balanced with AI gods using it from the start.

### 0.2 in micro versions

| Micro | Scope | State |
| --- | --- | --- |
| **0.2.1** | Players as data: `PlayerId`, up to 32 gods per match, an empty pantheon slot per god, the village records its owner. Species as data: a `SpeciesId` per villager and village, with a trait table (only Human so far). | Done |
| **0.2.2** | Stamped inputs `{ tick, player, seq, command }`, applied sorted by `(player, seq)`, and validation in the sim with a reason for every refusal. | Done |
| **0.2.3** | `Session` owns the clock (pause and speed) and the input queue, outside `World`; saves format 2. | Done |
| **0.2.4** | `SIM_VERSION`, and one overflow behaviour: `overflow-checks = true` in release, so every build aborts on overflow. | Done |
| **0.2.5** | Replay files, `theomachy-headless --record / --replay`, a checked-in golden replay played on Windows, macOS (Intel and Apple Silicon) and Linux in CI. Unity saves a replay with F6 and on quit. | Done (one PR, since the pieces depend on each other) |
| **0.2.6** | Check in the Unity 6.7 editor: play a game, save a replay, and confirm headless reproduces its final hash. That meets the 0.2 "done when". | Done (Dec 17 2026: a Unity replay reproduced its final hash in headless) |

### 0.3 in micro versions

| Micro | Scope | State |
| --- | --- | --- |
| **0.3.1** | Several islands: one possible island per 32-tile grid cell, jittered, some cells open sea, the map border always sea. Each tile's terrain is a pure function of seed, coordinates and map size. Islands labelled; the village starts on the largest. | Done |
| **0.3.2** | Region (province) id map: a `RegionId` per land tile, regions of about 100 tiles that never span islands, a region table (island, size, centre, neighbours), and people per region for the overpopulated modifier. `headless --regions`. | Done |
| **0.3.3** | Regions in Unity: ABI 4 exports region ids and the region table; the map draws region colours and borders (R cycles terrain, regions, islands); the HUD shows the region under the mouse. | Done |
| **0.3.4** | Check in the Unity 6.7 editor: regions visible, and a replay saved in Unity matches in headless. CI's golden replay covers "same islands and regions on every OS". That meets the 0.3 "done when". | Done (Dec 17 2026: regions shown in Unity, and a Unity replay matched in headless) |

### 0.4 in micro versions

| Micro | Scope | State |
| --- | --- | --- |
| **0.4.1** | Tribes as data: the single village becomes `World::tribes`, one tribe per god at start, placed far apart (farthest-point over regions, first on the largest island). Each tribe has a patron god, a species, its own stockpile and housing, and settlements (one per owned region, each with a hearth). `World::region_owner` per region. Villagers belong to a tribe and live at one of its hearths, and never gather in another tribe's regions. A second species, the Sauran, with its own lifespan, birth cost and crowding tolerance; tribes alternate species. Spawn only works on land your tribes own. | Done |
| **0.4.2** | Tribe autonomy: every 100 ticks each tribe looks at its own crowding, food, wood and temperament (boldness, devotion) and may settle a neighbouring free region, sending a third of its most crowded settlement there. A new divine power, **Omen** (a sign over a region): each tribe following that god heeds it or not, by its devotion, and a heeding tribe expands toward that region even when not crowded. `headless --tribes`. | Done |
| **0.4.3** | Overpopulation, per region, no hard cap: crowding is residents per 100 land tiles against the species' tolerance, in levels 0 to 3. Crowded people get hungry faster, work slower and fall sick, births there cost more food, and crowding is what pushes tribes to expand. | Done |
| **0.4.4** | Tribes in Unity: ABI 5 exports tribes, region owners and each villager's tribe; a Tribes map view (the default; R cycles tribes, regions, islands, terrain), hearth markers and villagers in tribe colours, Saurans drawn as diamonds, a tribe panel in the HUD, O sends an omen, and the new-game screen picks how many rival gods (default 1). Gods meet through their believers: `Player::known_gods`, groundwork for the gods-met panel. | Done |
| **0.4.5** | Faith: every god has faith (starts at 100, at most 1,000) that pays for its powers (bless 10, create 25, omen 15), refilled every 100 ticks by its believers' prayers (1, plus 1 per 5 believers). A power the god can't afford is refused (`NotEnoughFaith`) with nothing spent. The economy the creature-domain opening (see Future ideas) will build on. | Done |
| **0.4.6** | Check in the Unity 6.7 editor: two tribes following different gods, ownership shown, a replay saved in Unity matches in headless. That meets the 0.4 "done when". Also a collapsible HUD side panel with folding sections. | Done (Dec 17 2026: two tribes of different gods with their land shown in Unity) |

### 0.5 in micro versions

| Micro | Scope | State |
| --- | --- | --- |
| **0.5.1** | The performance benchmark in CI (below): `headless --bench`, 512x512 with 32 gods for 10,000 ticks, failing over 6 ms/tick (mean, or the slowest 160-tick second). Path searches reuse their working memory instead of clearing a map-sized buffer, and tribes count region resources once per round, about 10x faster on the largest map. | Done |
| **0.5.2** | Personalities (`personality.rs`, `docs/DESIGN.md`): every person has eight integer traits (loyalty, ambition, piety, sociability, boldness, diligence, curiosity, temper). Children inherit their two parents' nature with mutation; each tribe rolls its own culture (trait leanings with overlapping ranges, never by species; break-away tribes inherit and drift); rare innate quirks that run in families; learned quirks from life (famine, miracles, sickness, loss, settling new land, divine creation) that shift traits. Archetypes (traitorous, opportunist, zealot...) are read from trait mixes. First effects: diligence sets work speed, the restless lead new settlements, the famine-scarred hoard food, the long-lived live longer. `headless --people`. | Done |
| **0.5.3** | Utility AI for people (`ai.rs`): needs (fatigue, loneliness, the urge to pray) and eight choices (gather food, wood or stone, rest, pray, talk at the hearth, visit a neighbouring tribe's hearth, explore), each scored with integer weights from needs and traits, plus a small whim from the world `Rng`; ties go to the earlier choice. Each person's lifelong liking for kinds of work. People talking in one region are paired every 10 ticks; believers of two gods talking make the gods meet. Staggered thinking: an idle person thinks every 4 ticks on their own beat, and each tribe on its own slot of the 100-tick round. Prayers give the god faith. | Done |
| **0.5.4** | Per-person faith (`faith.rs`): every person follows a god with a faith of 0 to 100 that settles where their piety puts it, rises with prayer, their own god's miracles and fellow believers, and falls through hunger, crowding, a rival god's miracle and strangers' talk. Conversations sway by conviction, sociability and silver tongues against loyalty, iron will and openness; a doubter converts. Gods are paid by their believers' faith wherever they live (1 point per 250). A settlement with 60% turned to one rival god breaks away: it joins that god's tribe of the same people next door or founds a new tribe; a tribe whose last settlement turns changes its god. Omens are heeded by devotion and belief together. Children are raised in the more devout parent's faith. | Done |
| **0.5.5** | Tribe decisions (`decisions.rs`): a tribe's temperament is read from its people every time it thinks (boldness from theirs, devotion from their faith in the patron). It scores a **festival** (food for a feast; believers' faith and the god's rise; devout, fed tribes) against a **raid** on a bordering settlement of another god (the fiercest fifth strike for food; aggression, hunger, a rich or weakly held neighbour), resolved in one step from fighters' traits, numbers and luck, with deaths on both sides, loot, and veterans and raided people marked. **Stores**: tribes scarred by famine or raids bank more food per person, and their people gather it. Expansion as before. A test plays three seeds for 12,000 ticks with no input and checks growth and raids. | Done |
| **0.5.6** | Dream omens (`dreams.rs`): `Command::Dream { person, x, y, symbol, meaning }` (8 creature symbols; meanings food, settle, danger; 20 faith). The dreamer believes it or not (faith in that god, piety, curiosity, visionary); a believer and the boldest, most curious neighbours walk out to see. The first to arrive finds it true (berries there; free land next to the tribe; another god's land near) or false. True: the god gains 40 faith, the witnesses believe more, and a true dream from the patron makes its symbol the tribe's image of its god; a settle-dream draws the tribe there, a danger-dream makes it bank more food; another god's true dream can win converts. False costs trust; unchecked fades. `--scripted` now sends dreams, so the golden replay covers them. | Done |
| **0.5.7** | Unity (ABI 6): `TheoPerson` and `theo_sim_person_near`/`theo_sim_person` for a person card (Shift+click: traits now vs born, innate and learned quirks, needs, task, faith), `TheoTribe` gains faith, loyalty, image, stores, last raid and dream, `TheoStats` gains conversions, breakaways, festivals, raids and dreams; HUD Person, Faith and World sections; dream picker (symbol + meaning, D sends at the cursor). | Done (Dec 18 2026: person card and faith/raid HUD checked in Unity) |
| **0.5.8** | Check in the Unity 6.7 editor, and a 20,000-tick headless run over several seeds shows tribes growing and clashing with no player input. That meets the 0.5 "done when". Also the person card in its own closeable window and dreams sent with buttons (PR 17). | Done (Dec 18 2026: person window and dream sending work in Unity) |

### 0.6 in micro versions

Proposed (Dec 18 2026); 0.6.1 follows `docs/SPECIES.md`. The steps after
0.6.2 are a sketch to agree before they start.

| Micro | Scope | State |
| --- | --- | --- |
| **0.6.1** | Species biology v1 on Human and Sauran (`species.rs`): the table grouped into life, body, work and senses; per-species adult age (parents only), fertility, fixed-point metabolism (`Villager::hunger` in hundredths), starve-at, fatigue, carry, people per house, a walking-progress accumulator (`STEP_COST`), crowding-sickness resistance, sight (explore radius) and gathering speed per resource. Pareto and table-fingerprint tests. `headless --species-trial`. Save format 15, ABI unchanged. | Done |
| **0.6.2** | The seven starting species, no Humans (Cozmic, Dec 18): Gorathi, Sauran, Grivven, Varkathi, Ursari, Aelvari, Mirethi. Twins above 100% fertility, coarse land affinity when settling, species per seat in `GameSetup`, `theo_species_info` in the ABI (7), species tints with a tribe rim in Unity, balance pass with `--species-trial`. | Done |
| **0.6.3** | Creature domains (`domain.rs`): five domains (Swarm, Shoal, Flock, Pack, Burrow), each with a guide cost (2 to 6 faith), reach, lure and where its creatures find food (berry bushes, the water's edge, grubs on open land). `Command::ChooseDomain` (once per god, free) and `Command::Guide { person, x, y }`: a creature tries to lead one person to food; they decide whether to follow (hunger, curiosity, faith). Found: they eat, believe more (twice as much if hungry), the god gains 8 faith, and a tribe with no image of its god takes the creature's; another god's creature can win a convert. Nothing there: they trust the god less. A god with a domain dreams only as its creatures. ABI 8 (`theo_domain_info`, `theo_sim_domain`, the two commands, guide counts in stats); Unity: domain choice in Faith and gods, and a guide button in the person window. | Done |
| **0.6.4** | The first-believer opening: `GameSetup::opening` (`Opening::Tribes` as before, or `Opening::Domains`). In the domain opening the tribes are founded as usual but believe in no god (`PlayerId::NONE`, faith 0, patron none); each god has only its starting faith and a domain to choose. A person who believes in nothing and is fed by a god's creature comes to believe (15%, plus a quarter of piety and curiosity, plus 30 if hungry), at faith 50. From there belief spreads by word of mouth (believers sway unbelievers in conversation; unbelievers sway no one), and once 60% of a settlement follows one god the tribe takes that god (the 0.5.4 breakaway rule). Unbelievers don't pray to anyone, keep no faith and pay no god. `headless --domain-opening`; Unity new-game toggle "Start with only a domain" (ABI 9, `theo_sim_create_match_opening`). | In review |
| **0.6.5** | Check in the Unity 6.7 editor. That meets the 0.6 "done when". | Not started |

### Before 0.5: a performance benchmark in CI

0.5 puts real decision making into every tribe and person, so a
large-world benchmark comes first and runs in CI:

- `headless --bench` (built in 0.5.1): the largest map (512x512) with 32
  gods and their tribes, run for 10,000 ticks, reporting ms/tick (mean,
  p99, worst, and the slowest 160-tick second). CI runs it in release and
  fails when the mean or the slowest second goes over the budget for
  speed 5 (160 ticks/s, 6 ms/tick), so a slow change shows up in its own
  PR. Single slow ticks are reported but not failed on, since a shared
  runner can stall for a moment.
- NPC AI is built to fit that budget: **staggered thinking** (each tribe
  and person decides on its own slot of ticks, not all on one tick, as
  tribes already take turns every 100 ticks) and **integer utility
  scores** (each option scored with integer weights, ties broken by id),
  which keep it deterministic and cheap.

### Design notes for 0.3 and 0.4

- **No hard population cap.** Housing paces births, but nothing in the
  rules stops a region from growing without limit. Instead the
  **overpopulated** modifier (0.4.3) applies negative effects when too many
  people crowd one region. Crowding is residents (people whose hearth is
  there) per 100 land tiles, against the owning species' tolerance (Humans
  20, Saurans 15), in levels: 0 below it, 1 from 100%, 2 from 150%, 3 from
  200%. At level L people get hungry faster, work slower, die of sickness
  with chance L in 400 every 40 ticks, and children cost (1 + L) times the
  food. Crowding is also what pushes a tribe to settle new land, so the
  modifier and tribe autonomy together keep growth in check without a cap.
  Tuned with `headless --regions --tribes`.

### Future ideas (Cozmic, Dec 2026)

The game sits somewhere between a sandbox god game, a creature-and-miracle
god game and a dynasty grand strategy game. Ideas to plan for, not yet
scheduled:

- **Claiming regions by war or negotiation.** Regions (0.3) are the unit of
  territory, as provinces are in grand strategy games: tribes, communities
  and nations gain them by conquest (war, 0.13) or by treaty, purchase or
  tribute (relations, 0.12). The sim decides every transfer; ownership is
  per region and records its owner.
- **From pixel tiles to a province map.** The tile texture is a placeholder.
  The target look is a political map with smooth province borders and
  colours, drawn in Unity from the sim's region map, which becomes the flat
  2D view of the paper-to-3D zoom (`docs/DESIGN.md`): zoomed out, a 2D
  political map; zoomed in, 3D terrain. Best done once world generation
  (0.8) settles the map shape, or whenever real art arrives. The sim never
  knows the zoom level.
- **Visions that shape cities.** Cities are built by the NPCs, not placed by
  the player. A god sends a vision or omen ("a city of gold", a great
  temple, streets in rings) as a `Command`. A seer records it, the tribe
  shares it, and it becomes a long-term tribe goal that the builders
  interpret in their own way and work toward over generations. The result
  resembles the vision without matching it exactly. The vision is an input
  and the interpretation runs in the sim on the world `Rng`, so it stays
  deterministic and replayable. Simple visions (build here, build this kind
  of building) can arrive with city building (0.10); rich architectural
  visions are a long-term goal.
- **Continents above islands.** The world is made of continents, and a
  continent can hold several islands (a mainland and its nearby isles).
  Everything on one continent shares a geographic character, as in real
  life: one may be cold and forested, another dry and hilly, so its islands
  resemble each other more than they resemble another continent's. In the
  sim this is a `ContinentId` per island with a climate and terrain profile
  that generation reads. Planned for world generation (0.8), when climate
  and biomes exist; 0.3's islands and regions stay as the layers beneath.
- **Personalities, faith and conversion (Cozmic, Dec 17; built in
  0.5.2 to 0.5.4).** Every villager has a personality as integer traits (loyalty,
  ambition, piety, sociability, boldness; "traitorous" or "opportunist" are
  names for trait mixes) that drift with what they live through. Faith is
  per person, toward their tribe's god, rising when the god helps and
  falling when it stays silent through hard times. Villagers of different
  tribes or species who meet (gathering on a shared border, later trade)
  exchange beliefs; a discontented, disloyal person can come to follow a
  rival god. When enough of a settlement has turned, it breaks away: it
  joins a tribe of that god or becomes a new tribe taking its region along.
  So one species can split between gods. All in the sim on the world `Rng`;
  gods only shift the odds (the autonomy pillar), and tribes may later
  carry no god at all.
- **God diplomacy and the gods-met panel (Cozmic, Dec 17; with AI rival
  gods in 0.7, pantheons later).** Rival gods can talk and exchange ideas,
  but never trade anything directly. They can "ally" by agreeing on common
  enemies or agreeing not to interfere with each other's people, and those
  agreements have no direct effect on the world; tribes still choose for
  themselves. A panel, like the leader screens of turn-based 4X games,
  lists the gods you have met so far, with what you know about them from
  what your believers have seen or heard. Since 0.4.4 the sim records who
  has met whom: `Player::known_gods`, set when a god's tribe comes to
  border another god's tribe (knowledge comes through believers only).
  What each god knows *about* the others (their tribes, powers used,
  reputation) is per-god game state too, added with the panel.
- **The opening: a domain of creatures, then a first believer (Cozmic,
  Dec 17; faith built in 0.5, domains planned for 0.6).** A new god does
  not start with a people. It starts with a **domain** it chooses: a kind of small creature,
  such as insects, worms, fish, birds or a non-humanoid beast. Through its
  creatures it works **minor miracles** that cost very little faith: a
  swarm or a single bright creature that leads someone to water, safe food
  or shelter, or away from danger. A desperate person helped this way may
  become the god's **first believer**, and belief then spreads by word of
  mouth: the believer tells others what happened, and each telling can win
  (or fail to win) another. Faith (0.4.5) comes from believers, so the god
  grows from one follower to a tribe. Creature miracles stay useful all
  game: in a long war a god whose believers are starving can lead them to a
  patch of food that isn't poisonous. In the sim: `DomainId` per god (a
  creature-kind table, like species), creature miracles as `Command`s, a
  per-person faith value (the personalities idea above), and spreading
  belief between people on the world `Rng`. Who believes is decided by the
  people, never ordered (the autonomy pillar). This is our own mechanic; it
  is not taken from any book's plot or characters. Order: per-person faith
  and word-of-mouth spread with 0.5; domains, creature miracles and the
  start-without-a-people opening in 0.6, before the AI gods of 0.7 (which
  choose domains too). Until then each god starts with a founded tribe.
- **Dream omens (Cozmic, Dec 18; built in 0.5.6, the picker UI in
  0.5.7).** The richer form of today's Omen. A god sends a dream to one
  sleeping person, built from three choices: a **symbol** (a creature from
  the god's domain, such as a wolf), a **real target** on the map that the
  god can see and the person can't (a herd of injured mammoths below a
  cliff, safe food, water, a threat) and a **meaning** (hunt there, gather
  there, flee, settle). The person wakes, tells others, and some of them
  go to check. If the dream proves true, the god gains faith, the believers
  credit it, and the symbol becomes that tribe's image of the god, so each
  tribe grows its own mythology (one sees a wolf, another a heron). A false
  or unchecked dream costs trust instead. It is recorded as a structured
  `Command` (symbol id, target, meaning), so replays and multiplayer stay
  exact, and the sim decides who believes, who checks and what they find.
  The UI is a simple picker. An optional extra for later: the player writes
  the dream in their own words and a language model turns it into the same
  structured command when it is sent, with the words kept only as flavour
  text. The sim never reads free text.
- **Many views at once (Cozmic, Dec 18; Unity only, any time after the
  province map).** A god watches the whole world, not one spot: saved
  views to jump between with a key, and split-screen or picture-in-picture
  panes that show several places side by side, like monitors on a desk
  (a raid on one border while a new settlement grows on another). Purely
  presentation: the sim never depends on the camera, so any number of views
  changes nothing in the game and needs no sim work. Panes might later
  follow a tribe or a person (with the Hero Card).
- **The godly realm (Cozmic, Dec 18; 2.0 or later).** A shared space above
  the world where gods meet as avatars of their choosing and walk over to
  each other, away from the personal view they watch the world from. It is
  where god diplomacy and pantheons (see above) would happen in person:
  talking, agreeing on enemies or non-interference. A social space only:
  nothing done there changes the world directly, in keeping with the rule
  that gods can't trade or act on each other's people. Avatars are
  cosmetic, chosen per player and kept out of the sim's rules.
- **The Old World (Cozmic, Dec 18; with world generation in 0.8).** All
  player gods, human and AI, start together on one shared "new" continent
  that holds a mix of species. Beyond it lie other continents settled long
  before the match began: AI-only **Old World gods** whose peoples start
  with a head start (more people, several settlements, a later era once
  0.11 exists) and with species found nowhere on the new continent. No
  player god starts there. Old World gods are ordinary AI players (a
  `PlayerId`, the same `Command`s), so nothing about them breaks the
  32-god model; generation gives them their head start from the seed, so
  it stays deterministic. Their lands become what exploration, contact and
  later conversion and war reach for. Open: whether they count toward the
  32 seats, and how fast the new gods can reach them (travel and vehicles,
  below).
- **Hero Card (after 1.0).** Clicking a notable NPC opens a card with their
  name, traits, history and deeds. Needs named characters with their own
  state in the sim first; Unity only displays it.

### Future pillars (Cozmic, Dec 18)

Five larger pillars the game grows into. Parts already have a version above;
the rest get rows when their turn comes.

- **Divine progression.** Gods gain experience from what they do (miracles
  that land, believers won, dreams that come true) and spend it on levels,
  new powers, more domains and skill trees. Progress is per-god game state,
  earned through `Command`s and their outcomes, so AI gods level the same
  way. Natural home: the versus game loop (0.14), with small steps earlier
  (a second domain, cheaper miracles).
- **Religion and mythology.** Prophets (people who record and spread a
  god's dreams and visions), scriptures (a tribe's remembered set of true
  dreams and miracles, growing out of today's `Tribe::image`), rituals and
  worship (festivals, shrines, sacrifice), and heresies (a settlement's
  belief drifting from its tribe's, which can lead to a breakaway). All of
  it decided by people in the sim. Starts with the prophet and visions in
  city building (0.10); heresy and scripture likely get their own minor
  after communities and nations.
- **Civilization development.** From stone-age tribes to governments,
  cities, technology, economics, exploration, travel, vehicles and science.
  City building (0.10), scientific advancement (0.11) and communities and
  nations (0.12) carry most of it; economics (trade between peoples, never
  between gods), exploration and vehicles (boats first, since the world is
  continents and islands) are likely their own rows once eras exist.
- **Divine competition.** Rival gods (AI in 0.7), war between their peoples
  (0.13) and victory conditions (0.14, still an open question below).
  **Pantheons**: gods allied in the heavenly realm. Unlike a plain
  agreement between gods, which has no direct effect, a pantheon does
  benefit its members, but only through people: believers who follow
  polytheism worship several gods of one pantheon together, and each of
  those gods gains faith from them. The benefit flows through belief, never
  through gods acting on each other's people. Planned after 2.0 launch (see
  Pantheons below); single-player could get AI pantheons earlier.
- **World generation.** Continents, climates, ecosystems and natural
  disasters (floods, droughts, eruptions, plagues) in 0.8. Disasters are
  rolled on the world `Rng` from game state, never scheduled by the camera,
  and are moments when gods can help or be blamed.

### Species (humanoid races)

The world will hold several humanoid species, for example lizardfolk,
beast-folk and green-skinned peoples, each with its own models. Because models
take far longer than rules, species are **sim data first, art later**:

- Every villager carries a `SpeciesId` (from 0.2.1), and a village or tribe
  records the species born there. What makes species differ (lifespan today;
  later size, diet, fertility, preferred terrain, strengths and weaknesses)
  lives in the `SPECIES` trait table in `core/sim/src/species.rs`, as
  integers. Adding a species is a new table row plus a `SIM_VERSION` bump.
- Unity only maps a species id to a model. Until a species has art, it uses a
  placeholder (a tinted capsule or the human model), so a species can be
  played and balanced in headless and in Unity long before its models exist.
- Species names and looks are our own designs, not taken from any book or
  game.

Suggested order: the second species arrives with tribes (0.4), so different
tribes can be different species; species traits that matter for AI and war
arrive with 0.5, 0.13 and 0.14; real models come whenever art is ready, at any point.

The full species design (seven starting species, no Humans, a trait matrix, what
fits now and what waits for climate, balance, and a version plan) is in
[`docs/SPECIES.md`](SPECIES.md), proposed Dec 2026.

After 1.0: 1.x updates fix bugs and add content (each rules change bumps
`SIM_VERSION`), while 2.0 work (Phase 2 below) starts on a branch. Public
multiplayer betas can ship as 1.x versions before 2.0 if wanted.

## Phase 0: multiplayer foundations (do before Milestone 1)

Status: built in 0.2.1 to 0.2.5; the Unity check is 0.2.6.

Small, mostly plumbing, and it touches every later milestone, so it goes first.

1. **Players as data.** Add `PlayerId(u8)` and a `players: Vec<Player>` in
   `World`. Move per-god state (faith/power budget later, home, stockpile
   ownership as it appears) under the player. Single-player 1.0 runs with one
   human player plus optional AI gods. Size everything for up to 32 gods.
   Also add a `pantheon: Option<PantheonId>` per player now (always `None`
   in 1.0), so alliances later are a rules change, not a data-model rewrite.
2. **Stamped, scheduled commands.** Wrap input as
   `Input { tick, player, seq, command }`. `World` applies inputs whose
   `tick` equals the current tick, sorted by `(player, seq)`. Single-player
   schedules for the next tick; multiplayer schedules a few ticks ahead
   (input delay) so commands can reach every peer in time.
3. **Split the session from the world.** `World` holds only deterministic game
   state. A `Session` (or driver) holds the `Clock`, the input queue and the
   replay log. Pause and speed become session-level inputs: local in
   single-player, decided by the server (host or vote) in multiplayer.
4. **Validation in the sim.** `apply` checks each command against game rules
   and ignores invalid ones deterministically, recording why for the UI.
5. **Replays.** A replay file is `SIM_VERSION`, seed, map size and the ordered
   input log, plus a state hash every N ticks. `theomachy-headless --replay`
   plays one back and reports the first tick where hashes differ.
6. **Cross-platform determinism in CI.** Check in a golden replay. CI plays it
   on Windows, macOS (both architectures) and Linux and fails if any final
   hash differs from the golden one.
7. **One overflow behaviour.** Turn on `overflow-checks = true` for release,
   or make all sim arithmetic explicit (`saturating_*`, `wrapping_*`). Pick
   one; release and debug must agree.
8. **`SIM_VERSION`.** One constant (or a hash of rules + content) that saves,
   replays and the future network handshake all check. Bump it whenever
   behaviour changes, not just when struct shapes do.

Exit check: a single-player game played in Unity can be saved as a replay,
and that replay reproduces the exact same final hash in headless on all
three desktop OSes.

## Phase 1: content milestones toward 1.0

The order: **islands + region map → tribes → AI NPCs → species and
domains → AI rival gods → full world generation → visual pass → city building → scientific advancement →
communities and nations → war.** Each milestone keeps these multiplayer
rules:

- **NPC autonomy (design pillar, `docs/DESIGN.md`).** Tribes and people
  make their own choices from their own state; the world keeps living away
  from the player. A god only influences (powers, omens, visions) and is
  never a character in the world. No command ever orders a tribe directly.
- Anything a god does is a `Command` from a `PlayerId`, including AI gods.
  An AI god is "a player whose commands come from code inside the sim", so
  in 2.0 swapping an AI god for a human changes nothing in the rules.
- Anything owned (regions, tribes, followers, shrines) records an owner
  `PlayerId`, even if 1.0 only ever has one human.
- AI decisions run inside the sim, on the world `Rng`, at tick boundaries.
- Sim tiers, chunks and LOD are chosen from game state, never the camera
  (already a hard rule). Two players looking at different places must never
  change what happens.
- Per-player knowledge (what a god has discovered or can see) is game state,
  stored per player in the sim. Unity only draws it.
- Keep a **performance budget**: at top speed (160 ticks/s) the sim must keep
  up on the minimum-spec machine, because in lockstep the slowest peer sets
  the pace. Track ms/tick in headless for a large late-game world.

## 1.0 release checklist

- Phase 0 done and the cross-platform replay check green in CI.
- Milestones 1 to 8 playable in Unity, with AI rival gods using the same
  command path a human uses.
- Save/load works mid-game; old saves fail with a clear message.
- Every UI action goes through a `Command`; no game rule lives in C#.
- Replays of real 1.0 play sessions kept as regression tests.
- Late-game performance within budget at speed 5.

## Phase 2: multiplayer (2.0)

Recommended model: **deterministic lockstep, relayed by a dedicated server**
(the headless build).

- Each client runs the full sim. The server collects every player's inputs
  for tick N, orders them, and broadcasts the set. Clients advance only when
  they have tick N's inputs.
- Bandwidth stays tiny however many villagers exist, which is why lockstep
  suits a god sim better than sending world state.
- The server also runs the sim, so it can verify hashes and hand out
  snapshots.

Work items:

1. Transport and lobby in headless (UDP or WebSocket; choose then).
2. Handshake: clients and server must match `SIM_VERSION`, seed and settings.
3. Input delay and a turn/tick buffer to hide latency.
4. Desync detection: clients send `state_hash` every N ticks. On mismatch,
   both sides dump a save and the replay for diagnosis.
5. Pause and speed decided by the server (host control or vote).
6. Join in progress and reconnect: server sends a save snapshot plus the
   inputs since, and the client fast-forwards.
7. Unity: a lobby UI and a networked `Session` driver. No Unity netcode
   package is needed, because Unity never decides game state.

### Scaling to 32 gods

Lockstep moves at the pace of the slowest peer, and with up to 32 players one
bad connection or slow PC would stall everyone. So the server must:

- give each client a deadline per tick batch; late inputs roll to a later
  tick instead of stalling the match;
- drop or hand to an AI god a player who stays behind, and let them rejoin
  from a snapshot (item 6 above);
- let input delay adapt to the worst current ping.

The per-tick performance budget is measured on the **largest 32-god world**,
since every client simulates all of it.

### Pantheons (alliances, after 2.0 launch)

Versus first; alliances later as **pantheons**: a group of gods of the same
mythology who share goals. Because Phase 0 already stores a `PantheonId` per
player, adding them later means:

- `Command`s to propose, accept and leave a pantheon, decided in the sim;
- rules that read the pantheon (shared victory, no friendly fire, shared
  vision, shared or combined divine powers, and faith from polytheist
  believers who worship several of its gods together);
- a `SIM_VERSION` bump, like any rules change.

### Hidden information

Known trade-off: in lockstep every client has the whole world, so a modified
client could reveal hidden information (map hack). That matters more in
versus with 32 gods than in co-op. It is acceptable for launch with friends
and community lobbies. Ranked play would later need the server to send each
client only what that god can see, which the per-player knowledge rule above
keeps possible.

## Compatibility between 1.0 and 2.0

- 2.0 is an update to the same game, so every player is on the same
  `SIM_VERSION` and there is no separate "1.0 client" to play against.
- 1.0 saves should load in 2.0 for single-player. Keep save migrations
  (`SAVE_FORMAT_VERSION` N → N+1) rather than breaking old saves.
- Any 1.x rules change that would alter outcomes bumps `SIM_VERSION`, so
  mismatched players are refused at the handshake instead of desyncing.

## Decided

- 2.0 is **versus**: rival gods. Alliances come later as **pantheons**.
- Up to **32 players** per match, for now.
- Versions are **major.minor.micro** (for example 0.2.1); each minor version
  ships as several micro versions.
- **Species are sim data** (a `SpeciesId` plus a trait table), so art can lag
  behind with placeholders.
- **No hard population cap**; an "overpopulated" modifier penalises
  crowding instead (see the design notes for 0.3 and 0.4; built in 0.4.3).
- **0.6 to 0.9 split** (Cozmic, Dec 18 2026): 0.6 species and creature
  domains, 0.7 AI rival gods, 0.8 world generation with the Old World,
  0.9 the visual pass (2.5D start). Later milestones moved up: city
  building 0.10 to war 0.13, release candidate 0.16.
- **Species are biology only** (Cozmic, Dec 18 2026): no species is
  inherently aggressive, devout, smart or advanced; culture, faith and
  technology emerge per tribe (`docs/SPECIES.md`).
- **NPC autonomy** (Cozmic, Dec 17 2026): like Kenshi's world, NPCs and
  tribes act on their own and things happen away from the player, but the
  player is a god rather than a character, and only influences.

## Open questions

- Is ranked competitive play planned? If so, plan the per-player visibility
  work (server sends each client only what it can see) earlier.
- Win conditions for 32-god versus, and for a pantheon.
