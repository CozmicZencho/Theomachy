// Owns the native simulation for single-player and drives it every frame.
//
// Unity never decides *what* happens in the world; it only tells the Rust core
// how much real time has passed and forwards player commands. Pause and speed
// live in the core's session clock, outside the world state, so later a server
// can own them. Every command is stamped with the local god's player id.

using System;
using System.IO;
using Theomachy.Native;
using UnityEngine;

namespace Theomachy.Simulation
{
    public sealed class SimulationHost : MonoBehaviour
    {
        [Tooltip("Same seed, same world. Change it for a different map.")]
        public ulong seed = 12345;

        [Range(16, 256)] public int mapWidth = 96;
        [Range(16, 256)] public int mapHeight = 96;

        [Tooltip("AI rival gods (players 1 and up), each with its own tribe. They issue no commands yet, " +
                 "but their tribes live and expand on their own.")]
        [Range(0, 31)] public int aiGods = 1;

        [Tooltip("Start with only a creature domain: every tribe believes in no god until gods win believers.")]
        public bool domainOpening;

        /// <summary>
        /// A world already loaded from a save. When set before Awake, the host
        /// runs it instead of generating a new one from the fields above.
        /// </summary>
        [NonSerialized] public NativeSim preloaded;

        /// <summary>Set while a menu is open, so keys and clicks do not reach the world.</summary>
        [NonSerialized] public bool InputBlocked;

        /// <summary>
        /// Where the HUD panel is on screen (GUI coordinates, y down), set by
        /// the HUD each frame. Clicks there go to the panel, not the map.
        /// </summary>
        [NonSerialized] public Rect UiRect;

        /// <summary>Where the person window is (empty when it is closed). Clicks there skip the map too.</summary>
        [NonSerialized] public Rect PersonWindowRect;

        bool MouseOverUi()
        {
            var m = Input.mousePosition;
            var p = new Vector2(m.x, Screen.height - m.y);
            return UiRect.Contains(p) || PersonWindowRect.Contains(p);
        }

        public NativeSim Sim { get; private set; }

        /// <summary>Latest stats, refreshed every frame.</summary>
        public TheoStats Stats { get; private set; }

        /// <summary>Set when the native plugin could not be loaded.</summary>
        public string Error { get; private set; }

        /// <summary>
        /// Sub-tick progress (0..1) toward the next tick, for smooth movement.
        /// </summary>
        public float TickAlpha => Stats.TickAlphaPermille / 1000f;

        void Awake()
        {
            try
            {
                Sim = preloaded ?? new NativeSim(seed, mapWidth, mapHeight, aiGods, domainOpening);
                preloaded = null;
                Stats = Sim.GetStats();
            }
            catch (DllNotFoundException)
            {
                Error = "Native plugin not found. Run scripts/build-native.sh (macOS/Linux) or " +
                        "scripts/build-native.ps1 (Windows), then restart Unity.";
                Debug.LogError(Error);
            }
            catch (Exception e)
            {
                Error = e.Message;
                Debug.LogException(e);
            }
        }

        void Update()
        {
            if (Sim == null) return;
            if (!InputBlocked) HandleInput();
            // Unscaled time: the simulation has its own speed control, so it
            // must not also be affected by Time.timeScale.
            Sim.Advance(Time.unscaledDeltaTime);
            var previous = Stats;
            Stats = Sim.GetStats();
            RefreshRegions();
            RefreshTribes();
            RefreshPerson();
            UpdateHoveredTile();
            if (Stats.RejectedCommands != previous.RejectedCommands && Sim.TryGetLastRejection(out var r))
            {
                LastRejection = $"{r.Command} refused: {r.Describe()}";
                Debug.Log($"Tick {r.Tick}: {LastRejection}");
            }
        }

        /// <summary>
        /// Region id of every tile, row by row, or <see cref="TheomachyNative.NoRegion"/>
        /// for water. Copied once per world: regions are fixed at generation.
        /// </summary>
        public uint[] TileRegions { get; private set; }

        /// <summary>Every region in id order; the first <see cref="RegionCount"/> entries are valid.</summary>
        public TheoRegion[] Regions => _regions;
        public int RegionCount { get; private set; }

        /// <summary>The world whose regions <see cref="TileRegions"/> holds; changes on quickload.</summary>
        public NativeSim RegionsSource { get; private set; }

        /// <summary>The tile under the mouse, if the mouse is over the map.</summary>
        public bool HasHoveredTile { get; private set; }
        public int HoveredX { get; private set; }
        public int HoveredY { get; private set; }

        TheoRegion[] _regions;
        uint[] _shownOwners;

        /// <summary>Bumped whenever any region changes owner, so the map knows to redraw.</summary>
        public int OwnershipVersion { get; private set; }

        /// <summary>Every tribe in id order; the first <see cref="TribeCount"/> entries are valid.</summary>
        public TheoTribe[] Tribes => _tribes;
        public int TribeCount { get; private set; }

        /// <summary>Every settlement (hearth); the first <see cref="SettlementCount"/> entries are valid.</summary>
        public TheoSettlement[] Settlements => _settlements;
        public int SettlementCount { get; private set; }

        TheoTribe[] _tribes;
        TheoSettlement[] _settlements;

        void RefreshTribes()
        {
            TribeCount = Sim.CopyTribes(ref _tribes);
            SettlementCount = Sim.CopySettlements(ref _settlements);
        }

        /// <summary>The tribe at <paramref name="id"/>, if there is one.</summary>
        public bool TryGetTribe(uint id, out TheoTribe tribe)
        {
            tribe = default;
            if (_tribes == null || id >= TribeCount) return false;
            tribe = _tribes[id];
            return true;
        }

        void RefreshRegions()
        {
            if (RegionsSource != Sim)
            {
                TileRegions = new uint[Sim.Width * Sim.Height];
                Sim.CopyTileRegions(TileRegions);
                RegionsSource = Sim;
            }
            // Populations change every tick; the rest is fixed. A few hundred
            // small structs, so copying every frame is cheap.
            RegionCount = Sim.CopyRegions(ref _regions);

            // Ownership changes when a tribe settles new land or dies out.
            bool changed = _shownOwners == null || _shownOwners.Length != RegionCount;
            if (changed) _shownOwners = new uint[RegionCount];
            for (int i = 0; i < RegionCount; i++)
            {
                if (_shownOwners[i] == _regions[i].Owner) continue;
                _shownOwners[i] = _regions[i].Owner;
                changed = true;
            }
            if (changed) OwnershipVersion++;
        }

        void UpdateHoveredTile()
        {
            var cam = Camera.main;
            HasHoveredTile = false;
            if (cam == null) return;
            Vector3 world = cam.ScreenToWorldPoint(Input.mousePosition);
            int x = Mathf.FloorToInt(world.x);
            int y = Mathf.FloorToInt(world.y);
            if (x < 0 || y < 0 || x >= Sim.Width || y >= Sim.Height) return;
            HasHoveredTile = true;
            HoveredX = x;
            HoveredY = y;
        }

        /// <summary>The region under the mouse, if the mouse is over land.</summary>
        public bool TryGetHoveredRegion(out TheoRegion region)
        {
            region = default;
            if (!HasHoveredTile || TileRegions == null || _regions == null) return false;
            uint id = TileRegions[HoveredY * Sim.Width + HoveredX];
            if (id == TheomachyNative.NoRegion || id >= RegionCount) return false;
            region = _regions[id];
            return true;
        }

        /// <summary>Why the sim last refused one of the player's commands, for the HUD.</summary>
        public string LastRejection { get; private set; }

        /// <summary>The person picked with Shift+click (0 for none), and their card, refreshed every frame.</summary>
        public uint SelectedPerson { get; private set; }
        public bool HasPerson { get; private set; }
        public TheoPerson Person { get; private set; }

        /// <summary>The dream the person window's picker is set to.</summary>
        [NonSerialized] public DreamSymbol PickedSymbol = DreamSymbol.Wolf;
        [NonSerialized] public DreamMeaning PickedMeaning = DreamMeaning.Food;

        /// <summary>
        /// While true, the next left click on the map picks the dream's place
        /// instead of blessing. Set by the person window's "Choose place" button.
        /// </summary>
        [NonSerialized] public bool ChoosingDreamPlace;

        /// <summary>The place the dream points to, once chosen.</summary>
        public bool HasDreamPlace { get; private set; }
        public int DreamX { get; private set; }
        public int DreamY { get; private set; }

        void RefreshPerson()
        {
            HasPerson = false;
            if (SelectedPerson == 0) return;
            if (Sim.TryGetPerson(SelectedPerson, out var person))
            {
                Person = person;
                HasPerson = true;
            }
        }

        /// <summary>Picks the person nearest a tile (within one tile), or clears the pick.</summary>
        public void SelectPersonAt(int x, int y)
        {
            uint picked = Sim.PersonNear(x, y, 1);
            // Shift+click on empty ground keeps the window on whoever it shows.
            if (picked == 0) return;
            SelectedPerson = picked;
            RefreshPerson();
        }

        public void ClearPerson()
        {
            SelectedPerson = 0;
            HasPerson = false;
            ChoosingDreamPlace = false;
            HasDreamPlace = false;
        }

        /// <summary>
        /// Sends the picked person the picked dream about the chosen place.
        /// The sim decides whether it is allowed, and the person whether to believe it.
        /// </summary>
        public void SendDream()
        {
            if (Sim == null || SelectedPerson == 0 || !HasDreamPlace) return;
            Sim.Dream(SelectedPerson, DreamX, DreamY, PickedSymbol, PickedMeaning);
            HasDreamPlace = false;
        }

        /// <summary>
        /// Sends a creature of the god's domain to lead the picked person to the
        /// chosen place. The sim checks reach and cost; the person decides whether to follow.
        /// </summary>
        public void SendGuide()
        {
            if (Sim == null || SelectedPerson == 0 || !HasDreamPlace) return;
            Sim.Guide(SelectedPerson, DreamX, DreamY);
            HasDreamPlace = false;
        }

        void HandleInput()
        {
            if (Input.GetKeyDown(KeyCode.Space)) TogglePause();
            for (int speed = 1; speed <= 5; speed++)
                if (Input.GetKeyDown(KeyCode.Alpha0 + speed)) SetSpeed(speed);
            if (Input.GetKeyDown(KeyCode.Equals) || Input.GetKeyDown(KeyCode.KeypadPlus)) SetSpeed(Stats.Speed + 1);
            if (Input.GetKeyDown(KeyCode.Minus) || Input.GetKeyDown(KeyCode.KeypadMinus)) SetSpeed(Stats.Speed - 1);
            if (Input.GetKeyDown(KeyCode.F5)) QuickSave();
            if (Input.GetKeyDown(KeyCode.F9)) QuickLoad();
            if (Input.GetKeyDown(KeyCode.F6)) SaveReplay();
            // An omen over the region under the mouse. Your tribes decide whether to heed it.
            if (Input.GetKeyDown(KeyCode.O) && HasHoveredTile) Sim.Omen(HoveredX, HoveredY);

            // Divine powers. Left click blesses the land, right click creates a villager.
            // Shift + left click picks the person there instead (for their card and dreams),
            // and while choosing a dream's place, left click picks that place.
            var cam = Camera.main;
            if (cam == null || GUIUtility.hotControl != 0 || MouseOverUi()) return;
            bool left = Input.GetMouseButtonDown(0);
            bool create = Input.GetMouseButtonDown(1);
            if (!left && !create) return;
            Vector3 world = cam.ScreenToWorldPoint(Input.mousePosition);
            int x = Mathf.FloorToInt(world.x);
            int y = Mathf.FloorToInt(world.y);
            if (x < 0 || y < 0 || x >= Sim.Width || y >= Sim.Height) return;
            bool shift = Input.GetKey(KeyCode.LeftShift) || Input.GetKey(KeyCode.RightShift);
            if (left && shift) SelectPersonAt(x, y);
            else if (left && ChoosingDreamPlace)
            {
                DreamX = x;
                DreamY = y;
                HasDreamPlace = true;
                ChoosingDreamPlace = false;
            }
            else if (left) Sim.Bless(x, y);
            if (create) Sim.SpawnVillager(x, y);
        }

        public void TogglePause()
        {
            Sim?.SetPaused(!Stats.IsPaused);
            if (Sim != null) Stats = Sim.GetStats();
        }

        public void SetPaused(bool paused)
        {
            Sim?.SetPaused(paused);
            if (Sim != null) Stats = Sim.GetStats();
        }

        public void SetSpeed(int speed)
        {
            Sim?.SetSpeed(Mathf.Clamp(speed, 1, 5));
            if (Sim != null) Stats = Sim.GetStats();
        }

        static string QuickSavePath => GameFlow.QuickSavePath;

        public void QuickSave()
        {
            if (Sim == null) return;
            File.WriteAllBytes(QuickSavePath, Sim.Save());
            Debug.Log($"Saved tick {Stats.Tick} to {QuickSavePath}");
        }

        public void QuickLoad()
        {
            if (Sim == null || !File.Exists(QuickSavePath)) return;
            var loaded = NativeSim.Load(File.ReadAllBytes(QuickSavePath));
            if (loaded == null)
            {
                Debug.LogWarning($"Quicksave is from another version (this build is sim version {NativeSim.SimVersion}) or damaged.");
                return;
            }
            // Pause and speed are not part of a save; keep the current pace.
            var pace = Stats;
            Sim.Dispose();
            Sim = loaded;
            ClearPerson();
            Sim.SetSpeed(pace.Speed);
            Sim.SetPaused(pace.IsPaused);
            Stats = Sim.GetStats();
        }

        string ReplayFolder => Path.Combine(Application.persistentDataPath, "replays");

        /// <summary>
        /// Writes the game so far as a replay. Check it with
        /// <c>cargo run --release -p theomachy-headless -- --replay FILE</c>.
        /// </summary>
        public string SaveReplay(string name = null)
        {
            if (Sim == null) return null;
            Directory.CreateDirectory(ReplayFolder);
            name ??= $"replay-{DateTime.Now:yyyyMMdd-HHmmss}";
            string path = Path.Combine(ReplayFolder, name + ".threplay");
            File.WriteAllBytes(path, Sim.SaveReplay());
            Debug.Log($"Saved replay of ticks 0-{Stats.Tick} (state hash {Sim.StateHash:x16}) to {path}");
            return path;
        }

        void OnDestroy()
        {
            // Keep the last session as a replay, so a desync or bug can be reproduced.
            if (Sim != null && Stats.Tick > 0) SaveReplay("last");
            Sim?.Dispose();
            Sim = null;
        }
    }
}
