# Unity project

- Editor: **Unity 6.7 LTS, 6000.7.1f1**. Open this `unity/` folder, not the
  repository root.
- Render pipeline: **Built-In**. Unity deprecated it in 6.5, and it stays
  supported through the 6.7 LTS. Move to URP before upgrading past 6.7, or
  whenever real art arrives. `View/ShaderLookup.cs` already falls back to URP
  shaders.
- Input: the legacy **Input Manager** (`activeInputHandler: 0` in
  `ProjectSettings/ProjectSettings.asset`). The scripts use `UnityEngine.Input`.
  If you switch to the Input System package, port the input code in
  `SimulationHost` and `CameraController` at the same time, or it will throw.
- UI: IMGUI (`SimHud.cs`, `MainMenu.cs`, `PauseMenu.cs`, styled by
  `MenuGui.cs`) for now, as a placeholder until there is a real interface.
- Visual theme (see `docs/DESIGN.md`): menus and loading screens are
  **celestial** (`CelestialBackdrop.cs`: generated starfield, nebula, a
  world's rim below, gold on night blue); the in-game map and HUD are
  **history** (parchment, ink, manuscript). Follow it for new UI.
- Future look (Dec 18 2026, from 0.9): full 3D with a campaign camera, a
  strategic map of markers when zoomed out and real 3D places when zoomed
  in (`docs/DESIGN.md`). Camera and zoom never feed the sim.

## How it runs

- `Bootstrap.cs` uses `[RuntimeInitializeOnLoadMethod]` to open the main menu
  at Play time, in any scene, when no `SimulationHost` exists yet. A scene
  that already has a `SimulationHost` skips the menu and plays directly.
- `GameFlow.cs` moves between the menu and a world, all in code: New Game
  builds the world object with the chosen seed and map size, Load Game opens
  `quicksave.theo`, and Quit to Main Menu destroys the world (saving
  `last.threplay`). When real scenes arrive, swap its internals for
  `SceneManager.LoadScene`.
- The menu only collects choices. The seed and map size go to the sim through
  `theo_sim_create_match`; text seeds are hashed with FNV-1a in C#, so the
  same word gives the same world everywhere. Settings (fullscreen, VSync,
  volume) live in `PlayerPrefs` via `GameOptions`, never in saves.
- Esc in a game opens the pause menu, which pauses the sim clock and blocks
  game input (`SimulationHost.InputBlocked`) until it closes.
- `SimulationHost` owns the native world. Each frame it passes
  `Time.unscaledDeltaTime` to the Rust clock and forwards input as commands
  from the local god (`NativeSim.LocalPlayer`, player 0). It never uses
  `Time.timeScale`, because speed belongs to the sim. Unity never checks
  whether a command is allowed: the sim refuses it, and the HUD shows
  `LastRejection`.
- F6 saves a replay to `<persistentDataPath>/replays/`, and quitting saves
  `last.threplay` there. `theomachy-headless --replay FILE` checks it.
- Pause and speed are not in saves: quickload keeps the current pace.
- `TheoVillager.Species` says which species a villager is. Renderers pick a
  model by it and fall back to a placeholder when a species has no art yet.
  Species traits live in the sim, never in C#.
- The renderers read state through copy functions. `MapRenderer` rebuilds the
  texture only when `MapRevision`, the world or the map view changes.
- Regions (provinces) come from the sim: `SimulationHost` copies the per-tile
  region ids once per world (they are fixed at generation) and the region
  table (with live populations) every frame. `MapRenderer` draws 4 texture
  pixels per tile so borders are thin lines, and R cycles the map views. Region colours are presentation only. The HUD shows the
  region under the mouse. `VillagerRenderer` interpolates
  between tiles using `StepPermille` and the clock's tick alpha.
- Tribes (0.4) come from the sim: `SimulationHost` copies tribes and
  settlements every frame, and each region's owner and crowding level come
  with the region table. `OwnershipVersion` bumps when any owner changes so
  `MapRenderer` redraws. The default map view is Tribes (R cycles tribes,
  regions, islands, terrain). Tribe colours live in `View/TribeColours.cs`
  and are presentation only. Villagers are drawn in their species'
  placeholder tint with a rim in their tribe's colour (0.6.2, ABI 7);
  species names and tints come from `theo_species_info` via `SpeciesTable`,
  never hard-coded. O sends an omen over
  the region under the mouse; whether a tribe heeds it is decided in the sim.
- People (0.5.7, ABI 6): Shift+click picks the nearest person
  (`theo_sim_person_near`) and opens their card in its own window
  (`SimHud.DrawPersonWindow`, `GUILayout.Window`): draggable, closed with
  its X, and reused for the next Shift+click. `SimulationHost` re-reads
  their `TheoPerson` every frame and reports the window to
  `PersonWindowRect` so clicks on it skip the map. `TheoPerson` stores its
  16 trait bytes as plain fields (`allowUnsafeCode` is off, so no fixed
  arrays); read them with `Trait(i)` / `NatureOf(i)`. Dreams have no key
  (D pans the camera): pick a symbol and meaning in the window, press
  "Choose place on map", left click a tile (that click doesn't bless),
  then "Send dream". The sim decides whether it is allowed and believed.
- Creature domains (0.6.3, ABI 8): Faith and gods lists the domains from
  `DomainTable` (`theo_domain_info`) as buttons until the god has chosen
  one (once). The person window then offers "Send a creature to lead them
  there", which uses the same chosen place as dreams
  (`SimulationHost.SendGuide`). The person decides whether to follow.
- Domain opening (0.6.4, ABI 9): the new-game screen's "Start with only a
  domain" passes opening 1 to `theo_sim_create_match_opening`. Tribes and
  people then show "no god" (`TheomachyNative.NoGod`, 255) until a god
  wins them; `NativeSim.GodName` formats it.
- The HUD side panel (`SimHud.cs`) collapses to one bar with its ▲/▼
  button or Tab, and each section (World, Faith and gods, Tribes, Region, Controls) folds on its own; the open state is a `PlayerPrefs` display
  preference. It reports its screen rect to `SimulationHost.UiRect`, so
  clicks on the panel never bless or create on the map behind it.
- Tile (x, y) covers world `[x, x+1) × [y, y+1)`, with y pointing up and the
  camera looking down +z.

## Native plugin

- Built by `scripts/build-native.*` into `Assets/Plugins/x86_64/` (Windows and
  Linux) or `Assets/Plugins/macOS/` (macOS). These binaries are git-ignored.
- Unity keeps native plugins loaded until the editor quits, so restart Unity
  after rebuilding. On Windows, close it first, because the DLL is locked.
- `TheomachyNative.cs` mirrors `core/ffi/src/lib.rs` exactly. Change both
  together and bump the ABI version on both sides.

## Rules for Unity code

- Never put game rules in C#. If the UI needs to know something, add it to
  the sim and expose it through the ABI.
- Floats are fine here, but they are for presentation only and must never
  flow back into the sim.
- Camera, zoom, LOD and culling must never affect simulation results.
- Commit `.meta` files, `ProjectSettings/` and `Packages/packages-lock.json`.
  Never commit `Library/`, `Temp/`, `Logs/` or `UserSettings/`.
