# History: finished versions

What was built in each finished minor version, and the reasoning that drove
the early multiplayer groundwork. Kept for reference; the forward plan is in
[`ROADMAP.md`](ROADMAP.md) and the design reasoning in [`DESIGN.md`](DESIGN.md).
Read this only when you need the detail of an old step.

## Where the code stood after 0.1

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

## Phase 0: multiplayer foundations (built in 0.2)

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


## Finished micro versions

The 0.6 table stays in `ROADMAP.md` until 0.6.5 closes it; then move it here.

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

