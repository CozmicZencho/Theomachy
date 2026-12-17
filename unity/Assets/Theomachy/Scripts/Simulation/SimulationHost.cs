// Owns the native simulation for single-player and drives it every frame.
//
// Unity never decides *what* happens in the world; it only tells the Rust core
// how much real time has passed and forwards player commands. Pause and speed
// live in the core's clock, so the same rules apply later when a server runs it.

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

        [Range(16, 256)] public int mapWidth = 64;
        [Range(16, 256)] public int mapHeight = 64;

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
                Sim = new NativeSim(seed, mapWidth, mapHeight);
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
            HandleInput();
            // Unscaled time: the simulation has its own speed control, so it
            // must not also be affected by Time.timeScale.
            Sim.Advance(Time.unscaledDeltaTime);
            Stats = Sim.GetStats();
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

            // Divine powers. Left click blesses the land, right click creates a villager.
            var cam = Camera.main;
            if (cam == null || GUIUtility.hotControl != 0) return;
            bool bless = Input.GetMouseButtonDown(0);
            bool create = Input.GetMouseButtonDown(1);
            if (!bless && !create) return;
            Vector3 world = cam.ScreenToWorldPoint(Input.mousePosition);
            int x = Mathf.FloorToInt(world.x);
            int y = Mathf.FloorToInt(world.y);
            if (x < 0 || y < 0 || x >= Sim.Width || y >= Sim.Height) return;
            if (bless) Sim.Bless(x, y);
            if (create) Sim.SpawnVillager(x, y);
        }

        public void TogglePause()
        {
            Sim?.SetPaused(!Stats.IsPaused);
            if (Sim != null) Stats = Sim.GetStats();
        }

        public void SetSpeed(int speed)
        {
            Sim?.SetSpeed(Mathf.Clamp(speed, 1, 5));
            if (Sim != null) Stats = Sim.GetStats();
        }

        string QuickSavePath => Path.Combine(Application.persistentDataPath, "quicksave.theo");

        public void QuickSave()
        {
            File.WriteAllBytes(QuickSavePath, Sim.Save());
            Debug.Log($"Saved tick {Stats.Tick} to {QuickSavePath}");
        }

        public void QuickLoad()
        {
            if (!File.Exists(QuickSavePath)) return;
            var loaded = NativeSim.Load(File.ReadAllBytes(QuickSavePath));
            if (loaded == null)
            {
                Debug.LogWarning("Quicksave is from an incompatible version or damaged.");
                return;
            }
            Sim.Dispose();
            Sim = loaded;
            Stats = Sim.GetStats();
        }

        void OnDestroy()
        {
            Sim?.Dispose();
            Sim = null;
        }
    }
}
