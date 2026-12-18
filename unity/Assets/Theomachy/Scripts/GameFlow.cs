// Moves the game between the main menu and a running world.
//
// The flow is built in code, like Bootstrap, so it works from any scene with
// no manual setup. When the project gets real scenes, this is the one place
// that would switch to SceneManager.LoadScene.

using System;
using System.IO;
using System.Text;
using Theomachy.Native;
using Theomachy.Simulation;
using Theomachy.UI;
using Theomachy.View;
using UnityEngine;

namespace Theomachy
{
    /// <summary>What the new-game screen asks for.</summary>
    public struct NewGameSetup
    {
        public ulong Seed;
        public int MapWidth;
        public int MapHeight;
        /// <summary>Rival gods (players 1 and up), each with its own tribe.</summary>
        public int AiGods;
        /// <summary>Gods start with only a creature domain and no people (0.6.4).</summary>
        public bool DomainOpening;
    }

    public static class GameFlow
    {
        const string WorldRootName = "Theomachy";
        const string MenuRootName = "Theomachy Main Menu";

        /// <summary>Where F5, the pause menu and Load Game keep the one save slot.</summary>
        public static string QuickSavePath => Path.Combine(Application.persistentDataPath, "quicksave.theo");

        public static bool HasQuickSave => File.Exists(QuickSavePath);

        public static void ShowMainMenu()
        {
            var world = UnityEngine.Object.FindFirstObjectByType<SimulationHost>();
            if (world != null) UnityEngine.Object.Destroy(world.gameObject);

            var cam = EnsureCamera();
            var controller = cam.GetComponent<CameraController>();
            if (controller != null) UnityEngine.Object.Destroy(controller);

            if (UnityEngine.Object.FindFirstObjectByType<MainMenu>() == null)
                new GameObject(MenuRootName).AddComponent<MainMenu>();
        }

        public static void StartNewGame(NewGameSetup setup)
        {
            BuildWorld(host =>
            {
                host.seed = setup.Seed;
                host.mapWidth = setup.MapWidth;
                host.mapHeight = setup.MapHeight;
                host.aiGods = setup.AiGods;
                host.domainOpening = setup.DomainOpening;
            });
        }

        /// <summary>
        /// Opens the quicksave. Returns null on success, or why it could not be
        /// opened, for the menu to show.
        /// </summary>
        public static string LoadQuickSave()
        {
            if (!HasQuickSave) return "There is no saved game yet. Press F5 in a game to save.";
            NativeSim loaded;
            try
            {
                loaded = NativeSim.Load(File.ReadAllBytes(QuickSavePath));
            }
            catch (DllNotFoundException)
            {
                return "Native plugin not found. Run scripts/build-native, then restart Unity.";
            }
            catch (Exception e)
            {
                return e.Message;
            }
            if (loaded == null)
                return $"The save is from another version (this build is sim version {NativeSim.SimVersion}) or is damaged.";

            BuildWorld(host => host.preloaded = loaded);
            return null;
        }

        public static void ExitGame()
        {
#if UNITY_EDITOR
            UnityEditor.EditorApplication.isPlaying = false;
#else
            Application.Quit();
#endif
        }

        /// <summary>
        /// Turns what the player typed into a seed. A plain number is used as
        /// is; any other text is hashed (FNV-1a over UTF-8), so "Atlantis"
        /// gives the same world on every machine.
        /// </summary>
        public static ulong ParseSeed(string text)
        {
            text = (text ?? "").Trim();
            if (ulong.TryParse(text, out ulong number)) return number;
            ulong hash = 14695981039346656037UL;
            foreach (byte b in Encoding.UTF8.GetBytes(text))
                hash = unchecked((hash ^ b) * 1099511628211UL);
            return hash;
        }

        static void BuildWorld(Action<SimulationHost> configure)
        {
            var menu = UnityEngine.Object.FindFirstObjectByType<MainMenu>();
            if (menu != null) UnityEngine.Object.Destroy(menu.gameObject);

            // Built inactive so the host is configured before its Awake runs.
            var root = new GameObject(WorldRootName);
            root.SetActive(false);
            var host = root.AddComponent<SimulationHost>();
            root.AddComponent<MapRenderer>();
            root.AddComponent<VillagerRenderer>();
            root.AddComponent<SimHud>();
            root.AddComponent<PauseMenu>();
            configure(host);
            root.SetActive(true);

            var cam = EnsureCamera();
            var old = cam.GetComponent<CameraController>();
            if (old != null) UnityEngine.Object.DestroyImmediate(old);
            cam.gameObject.AddComponent<CameraController>().host = host;
        }

        static Camera EnsureCamera()
        {
            var cam = Camera.main;
            if (cam != null) return cam;
            cam = new GameObject("Main Camera").AddComponent<Camera>();
            cam.tag = "MainCamera";
            return cam;
        }
    }
}
