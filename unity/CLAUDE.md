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
- UI: IMGUI (`SimHud.cs`) for now, as a placeholder until there is a real
  interface.

## How it runs

- `Bootstrap.cs` uses `[RuntimeInitializeOnLoadMethod]` to build everything at
  Play time, in any scene, when no `SimulationHost` exists yet. Once real
  scenes exist, place the components in them and Bootstrap steps aside.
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
  pixels per tile so borders are thin lines, and R cycles terrain, regions
  and islands views. Region colours are presentation only. The HUD shows the
  region under the mouse. `VillagerRenderer` interpolates
  between tiles using `StepPermille` and the clock's tick alpha.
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
