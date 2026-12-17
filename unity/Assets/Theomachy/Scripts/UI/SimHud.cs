// Minimal on-screen readout and controls, using IMGUI so it needs no scene
// setup. Replace with UI Toolkit or uGUI once the game has a real interface.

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
            GUILayout.BeginArea(new Rect(10, 10, 360, 400), GUI.skin.box);
            GUILayout.Label($"Tick {s.Tick}   ({s.TicksPerSecond} ticks/s)");
            GUILayout.Label($"Population {s.Population} / {s.Housing}   Houses {s.Houses}");
            GUILayout.Label($"Food {s.Food}   Wood {s.Wood}   Stone {s.Stone}");
            GUILayout.Label($"Births {s.Births}   Deaths {s.Deaths}   Gods {s.PlayerCount}");
            GUILayout.Label($"Islands {_host.Sim.IslandCount}   Regions {_host.RegionCount}" +
                            (_map != null ? $"   Map view: {_map.View} (R)" : ""));
            if (_host.TryGetHoveredRegion(out var region))
            {
                // People per 100 land tiles: the crowding measure the planned
                // overpopulated modifier will use. Display only; the sim decides.
                uint per100 = region.LandTiles == 0 ? 0 : region.Population * 100 / region.LandTiles;
                GUILayout.Label($"Region {region.Id} on island {region.Island}: {region.LandTiles} tiles, " +
                                $"{region.Population} people ({per100} per 100 tiles)");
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

            GUILayout.Label("Space pause · 1-5 speed · WASD pan · wheel zoom");
            GUILayout.Label("Left click: bless land · Right click: create villager");
            GUILayout.Label("F5 quicksave · F9 quickload · F6 save replay · R map view · Esc menu");
            if (!string.IsNullOrEmpty(_host.LastRejection)) GUILayout.Label(_host.LastRejection);
            GUILayout.EndArea();
        }
    }
}
