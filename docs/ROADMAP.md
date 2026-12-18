# Roadmap: 1.0 single-player, 2.0 multiplayer

Theomachy ships as a single-player **1.0**, then gains multiplayer in **2.0**.
The goal is that 2.0 is the same game with a network layer added, not a
rewrite: the rules, saves and balance players learned in 1.0 carry over
exactly, and a 2.0 match plays the same way a 1.0 game does.

That only works if 1.0 is built as a multiplayer game with one human in it.
Most of the hard part (a deterministic, fixed-tick Rust core with commands and
a state hash) is already in place. This document lists what is still missing,
in the order to build it, and the rules each milestone must keep.

Finished versions (the 0.2 to 0.5 micro tables, Phase 0 and the early
benchmark and crowding notes) are in [`HISTORY.md`](HISTORY.md). This file
is the forward plan.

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
| **0.9** | Visual pass, the start of full 3D (see "The look" in Future ideas): 3D terrain from world generation's elevation, a campaign camera that zooms from a strategic map with markers (groups, notable people, settlements, species emblems) down to the real place, people and creatures as placeholder 3D models per species walking smoothly between tiles. Unity only, plus an elevation export in the ABI; the sim never knows the camera. | A seed's world shows hills and valleys; far out it reads as a map of markers, close in its people visibly walk about, with no change to any state hash. |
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

### 0.6 in micro versions

0.6.1 to 0.6.4 are merged (PRs 20 to 23, Dec 18 2026). Only the Unity
check is left.

| Micro | Scope | State |
| --- | --- | --- |
| **0.6.1** | Species biology v1 on Human and Sauran (`species.rs`): the table grouped into life, body, work and senses; per-species adult age (parents only), fertility, fixed-point metabolism (`Villager::hunger` in hundredths), starve-at, fatigue, carry, people per house, a walking-progress accumulator (`STEP_COST`), crowding-sickness resistance, sight (explore radius) and gathering speed per resource. Pareto and table-fingerprint tests. `headless --species-trial`. Save format 15, ABI unchanged. | Done |
| **0.6.2** | The seven starting species, no Humans (Cozmic, Dec 18): Gorathi, Sauran, Grivven, Varkathi, Ursari, Aelvari, Mirethi. Twins above 100% fertility, coarse land affinity when settling, species per seat in `GameSetup`, `theo_species_info` in the ABI (7), species tints with a tribe rim in Unity, balance pass with `--species-trial`. | Done |
| **0.6.3** | Creature domains (`domain.rs`): five domains (Swarm, Shoal, Flock, Pack, Burrow), each with a guide cost (2 to 6 faith), reach, lure and where its creatures find food (berry bushes, the water's edge, grubs on open land). `Command::ChooseDomain` (once per god, free) and `Command::Guide { person, x, y }`: a creature tries to lead one person to food; they decide whether to follow (hunger, curiosity, faith). Found: they eat, believe more (twice as much if hungry), the god gains 8 faith, and a tribe with no image of its god takes the creature's; another god's creature can win a convert. Nothing there: they trust the god less. A god with a domain dreams only as its creatures. ABI 8 (`theo_domain_info`, `theo_sim_domain`, the two commands, guide counts in stats); Unity: domain choice in Faith and gods, and a guide button in the person window. | Done |
| **0.6.4** | The first-believer opening: `GameSetup::opening` (`Opening::Tribes` as before, or `Opening::Domains`). In the domain opening the tribes are founded as usual but believe in no god (`PlayerId::NONE`, faith 0, patron none); each god has only its starting faith and a domain to choose. A person who believes in nothing and is fed by a god's creature comes to believe (15%, plus a quarter of piety and curiosity, plus 30 if hungry), at faith 50. From there belief spreads by word of mouth (believers sway unbelievers in conversation; unbelievers sway no one), and once 60% of a settlement follows one god the tribe takes that god (the 0.5.4 breakaway rule). Unbelievers don't pray to anyone, keep no faith and pay no god. `headless --domain-opening`; Unity new-game toggle "Start with only a domain" (ABI 9, `theo_sim_create_match_opening`). | Done |
| **0.6.5** | Check in the Unity 6.7 editor: all seven species visible, a domain-only start winning a first believer through guides, and a replay saved in Unity matching in headless. That meets the 0.6 "done when". Then set `version` in `Cargo.toml` (still 0.5.7) and update "Current state" in CLAUDE.md. | Next |

### 0.7 in micro versions (sketch, to agree before 0.7 starts)

A first split so the next thread starts from something concrete. Agree or
change it with Cozmic before 0.7.1 begins (see CLAUDE.md).

| Micro | Scope | State |
| --- | --- | --- |
| **0.7.1** | AI god core (`ai_god.rs`): each AI god thinks on its own staggered slot, from its own state, on the world `Rng`, and acts only through `Command`s with its `PlayerId` and the same validation as a human. A small per-god temperament (patient, zealous, opportunist). Uses what exists: choose a domain, guide hungry unbelievers to a first believer, bless, create, omen. `headless` runs matches of AI gods only. | Not started |
| **0.7.2** | AI gods dream and compete: dreams with their domain's creature, help their believers in famine and after raids, court a rival's doubters. Faith spending tuned so an AI god neither hoards nor goes broke. | Not started |
| **0.7.3** | Gods-met panel: per-god knowledge (who each god has met, and what its believers have seen of the other: tribes, species, the god's image, powers seen), stored in the sim; ABI and a Unity panel. | Not started |
| **0.7.4** | Simple diplomacy: commands to propose, accept and end an agreement (common enemy, non-interference). No direct effect on the world; AI gods answer and weigh agreements in their own choices. | Not started |
| **0.7.5** | Finishing a match: a first, simple end (to decide: for example the last god with believers, or the most believers at a tick limit), and an in-process lockstep test where two `Session`s fed the same inputs stay hash-identical. | Not started |
| **0.7.6** | Check in the Unity 6.7 editor: play and finish a match against 3 or more AI gods. That meets the 0.7 "done when". | Not started |

### Future ideas (Cozmic, Dec 2026)

The game sits somewhere between a sandbox god game, a creature-and-miracle
The game sits somewhere between a sandbox god game, a creature-and-miracle
god game and a dynasty grand strategy game. Ideas to plan for; the ones
already built point to where they live.

- **Built, kept for reference.** Personalities, per-person faith,
  conversion and breakaways (0.5.2 to 0.5.4), dream omens (0.5.6), creature
  domains and the first-believer opening (0.6.3, 0.6.4). Details in
  `docs/DESIGN.md`. Still to come for dreams: an optional free-text dream
  turned into the same structured `Command` by a language model; the sim
  never reads free text.
- **The look: full 3D with a campaign camera (Cozmic, Dec 18; replaces the
  2.5D sprite plan).** The camera looks down on the world the way a god
  would, as in the campaign map of a big-battalion strategy game such as
  Total War: Warhammer III. Zoomed out, the world is a strategic map:
  terrain and region borders with markers for groups, notable people and
  settlements. Zoomed in, it is the real place in 3D: a settlement with its
  people walking about (a band of Gorathi crossing from one camp to
  another), and distinct terrain. The zoom level decides what is drawn
  (markers far, models close), which is how zoom-level orchestration and
  LOD work. Unity only: the sim never knows the camera, and every person
  and settlement is drawn from state the sim already exports. Needs
  elevation and world shape (0.8) first; built from the 0.9 visual pass on,
  with real models whenever art is ready.
- **Species emblems (Cozmic, Dec 18).** On the far-zoom map and in the UI,
  each species (or body family) has a small emblem: a tuft of fur for
  beastkin, a scale for lizard-kin, and so on, in the parchment style. Map
  markers and the tribe and person panels use them. Unity only, drawn from
  the species id; any time from 0.9, earlier if the HUD wants them.
- **Divine Quirks (Cozmic, Dec 18; working name).** Cards a god collects
  for its believers, shown like the upgrade cards of a roguelite though the
  game stays real-time. A quirk is earned from long, repeated experience,
  not bought: living in forest for generations gives easier forest travel;
  using boats often gives faster water travel; a people that grows skilled
  with magic stops having its faith worn down by using it. Each quirk gives
  small progressive bonuses up to a cap of 5%. In the sim: per-god (or per
  tribe, to decide) experience counters and quirk levels in integers,
  earned from what people actually do, so AI gods collect them the same
  way; Unity pops up the card when one is earned. Fits divine progression
  (below); first quirks need travel kinds and biomes (0.8), magic later.
- **Claiming regions by war or negotiation.** Regions are the unit of
  territory: tribes, communities and nations gain them by conquest (0.13)
  or by treaty, purchase or tribute (0.12). The sim decides every transfer.
- **A province map.** The tile texture is a placeholder. The far-zoom map
  becomes a political map with smooth province borders drawn in Unity from
  the sim's region map, under the markers of the campaign camera above.
- **Visions that shape cities.** Cities are built by the NPCs, never placed
  by the player. A god sends a vision ("a city of gold", a great temple) as
  a `Command`; a seer records it, the tribe takes it as a long-term goal and
  builders interpret it their own way on the world `Rng`. Simple visions
  with city building (0.10), rich ones later.
- **Continents above islands.** A continent is a mainland plus nearby
  islands sharing a climate and terrain profile (`ContinentId` per island).
  World generation (0.8).
- **God diplomacy and the gods-met panel (0.7).** Gods talk and agree on
  common enemies or non-interference, with no direct effect on the world;
  they never trade. The panel shows what your believers have seen or heard
  of other gods (`Player::known_gods` since 0.4.4).
- **The Old World (0.8).** All player gods start on one shared "new"
  continent of mixed species. Other continents belong to AI-only Old World
  gods whose peoples start ahead (more people, later eras) and include
  species found nowhere on the new continent. Ordinary AI players with a
  `PlayerId`; head start generated from the seed. Open: whether they count
  toward the 32 seats, and how soon new gods can reach them.
- **Many views at once (Unity only).** Saved views to jump between, and
  split-screen or picture-in-picture panes watching several places, like
  monitors on a desk. The sim never depends on the camera.
- **The godly realm (2.0 or later).** A social space where gods meet as
  avatars and talk; nothing done there changes the world.
- **Hero Card (after 1.0).** Clicking a notable NPC opens a card with their
  name, traits, history and deeds.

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

### Species

Species are sim data first, art later: a `SpeciesId` and an integer trait
table (`core/sim/src/species.rs`), biology only, placeholder tints until
models exist. The seven starting species, the trait matrix, suitability and
the plan by version are in [`docs/SPECIES.md`](SPECIES.md).

After 1.0: 1.x updates fix bugs and add content (each rules change bumps
`SIM_VERSION`), while 2.0 work (Phase 2 below) starts on a branch. Public
multiplayer betas can ship as 1.x versions before 2.0 if wanted.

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
  crowding instead (built in 0.4.3; notes in `HISTORY.md`).
- **0.6 to 0.9 split** (Cozmic, Dec 18 2026): 0.6 species and creature
  domains, 0.7 AI rival gods, 0.8 world generation with the Old World,
  0.9 the visual pass.
- **Full 3D, not 2D or 2.5D** (Cozmic, Dec 18 2026): a campaign camera
  from a strategic map of markers down to real 3D places; the 0.9 visual
  pass starts it. Later milestones moved up: city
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
- Win conditions for 32-god versus, and for a pantheon. 0.7 needs a first,
  simple one to finish a match.
- Divine Quirks: per god or per tribe, and the final name.
