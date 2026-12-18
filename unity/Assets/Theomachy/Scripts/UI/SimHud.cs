// Minimal on-screen readout and controls, using IMGUI so it needs no scene
// setup. Replace with UI Toolkit or uGUI once the game has a real interface.

using Theomachy.Native;
using Theomachy.Simulation;
using Theomachy.View;
using UnityEngine;

namespace Theomachy.UI
{
    [RequireComponent(typeof(SimulationHost))]
    public sealed class SimHud : MonoBehaviour
    {
        SimulationHost _host;
        MapRenderer _map;

        void Awake()
        {
            _host = GetComponent<SimulationHost>();
            _map = GetComponent<MapRenderer>();
        }

        void OnGUI()
        {
            if (!string.IsNullOrEmpty(_host.Error))
            {
                GUI.color = Color.red;
                GUI.Label(new Rect(10, 10, 700, 60), _host.Error);
                return;
            }
            if (_host.Sim == null) return;

            var s = _host.Stats;
            GUILayout.BeginArea(new Rect(10, 10, 420, 560), GUI.skin.box);
            GUILayout.Label($"Tick {s.Tick}   ({s.TicksPerSecond} ticks/s)");
            GUILayout.Label($"Population {s.Population} / {s.Housing}   Houses {s.Houses}");
            GUILayout.Label($"Food {s.Food}   Wood {s.Wood}   Stone {s.Stone}");
            GUILayout.Label($"Births {s.Births}   Deaths {s.Deaths} ({s.CrowdingDeaths} from crowding)   Gods {s.PlayerCount}");
            GUILayout.Label($"Islands {_host.Sim.IslandCount}   Regions {_host.RegionCount}" +
                            (_map != null ? $"   Map view: {_map.View} (R)" : ""));
            if (_host.TryGetHoveredRegion(out var region))
            {
                // Residents per 100 land tiles, and the overpopulation level the
                // sim computed from them. Display only; the sim decides.
                uint per100 = region.LandTiles == 0 ? 0 : region.Population * 100 / region.LandTiles;
                string owner = region.Owner == TheomachyNative.NoTribe ? "unclaimed" : $"tribe {region.Owner}";
                GUILayout.Label($"Region {region.Id} on island {region.Island}, {owner}: {region.LandTiles} tiles, " +
                                $"{region.Population} people ({per100} per 100 tiles)" +
                                (region.Crowding > 0 ? $", {CrowdingName(region.Crowding)}" : ""));
            }
            else if (_host.HasHoveredTile)
            {
                GUILayout.Label("Open sea");
            }

            GUILayout.BeginHorizontal();
            if (GUILayout.Button(s.IsPaused ? "Play" : "Pause", GUILayout.Width(70))) _host.TogglePause();
            for (int speed = 1; speed <= 5; speed++)
            {
                GUI.enabled = speed != s.Speed;
                if (GUILayout.Button(speed.ToString(), GUILayout.Width(30))) _host.SetSpeed(speed);
            }
            GUI.enabled = true;
            GUILayout.EndHorizontal();

            DrawTribes();

            GUILayout.Label("Space pause · 1-5 speed · WASD pan · wheel zoom");
            GUILayout.Label("Left click: bless land · Right click: create villager on your land");
            GUILayout.Label("O: send your tribes an omen over the region under the mouse");
            GUILayout.Label("F5 quicksave · F9 quickload · F6 save replay · R map view · Esc menu");
            if (!string.IsNullOrEmpty(_host.LastRejection)) GUILayout.Label(_host.LastRejection);
            GUILayout.EndArea();
        }

        /// <summary>Every tribe, yours first marked, with what the sim says about it.</summary>
        void DrawTribes()
        {
            var rich = new GUIStyle(GUI.skin.label) { richText = true };
            uint met = _host.Sim.KnownGods();
            var gods = new System.Text.StringBuilder();
            for (int g = 0; g < 32; g++)
                if ((met & (1u << g)) != 0) gods.Append(gods.Length == 0 ? "" : ", ").Append($"god {g}");
            GUILayout.Label($"Your faith: {_host.Sim.Faith()}   (bless 10 · create 25 · omen 15; believers' prayers refill it)");
            GUILayout.Label($"Gods met through your believers: {(gods.Length == 0 ? "none yet" : gods.ToString())}");
            for (int i = 0; i < _host.TribeCount; i++)
            {
                var t = _host.Tribes[i];
                string who = t.Patron == NativeSim.LocalPlayer ? "yours" : $"god {t.Patron}";
                string species = t.Species == 1 ? "Sauran" : "Human";
                if (t.Settlements == 0)
                {
                    GUILayout.Label($"<color=#{TribeColours.Hex(t.Id)}>■</color> Tribe {t.Id} ({who}, {species}): gone", rich);
                    continue;
                }
                string omen = t.Omen == OmenState.Heeded ? $" · heeding omen (region {t.OmenRegion})"
                            : t.Omen == OmenState.Ignored ? " · ignored the omen" : "";
                GUILayout.Label(
                    $"<color=#{TribeColours.Hex(t.Id)}>■</color> Tribe {t.Id} ({who}, {species}): " +
                    $"{t.Population} people, {t.Settlements} regions · food {t.Food} wood {t.Wood} stone {t.Stone} · " +
                    $"bold {t.Boldness} devout {t.Devotion}{omen}", rich);
            }
        }

        static string CrowdingName(uint level)
        {
            switch (level)
            {
                case 1: return "crowded";
                case 2: return "overcrowded";
                default: return "packed (sickness spreading)";
            }
        }
    }
}
