// The in-game side panel, using IMGUI so it needs no scene setup. Replace
// with UI Toolkit or uGUI once the game has a real interface.
//
// The panel collapses to a one-line bar (the button at its top right, or
// Tab), and each section (World, Faith and gods, Tribes, Region, Controls)
// folds open or shut on its own. What is open is a display preference kept
// in PlayerPrefs, never in saves. Everything shown comes from the sim.

using Theomachy.Native;
using Theomachy.Simulation;
using Theomachy.View;
using UnityEngine;

namespace Theomachy.UI
{
    [RequireComponent(typeof(SimulationHost))]
    public sealed class SimHud : MonoBehaviour
    {
        const float Width = 420f;
        const float Margin = 10f;
        const string PrefsPrefix = "hud.";

        enum Section { World, Faith, Tribes, Region, Controls }

        static readonly string[] SectionNames = { "World", "Faith and gods", "Tribes", "Region", "Controls" };

        // Open by default: everything but the key help.
        static readonly bool[] OpenByDefault = { true, true, true, true, false };

        SimulationHost _host;
        MapRenderer _map;
        bool _collapsed;
        readonly bool[] _open = new bool[SectionNames.Length];
        GUIStyle _rich, _header;

        void Awake()
        {
            _host = GetComponent<SimulationHost>();
            _map = GetComponent<MapRenderer>();
            _collapsed = PlayerPrefs.GetInt(PrefsPrefix + "collapsed", 0) != 0;
            for (int i = 0; i < _open.Length; i++)
                _open[i] = PlayerPrefs.GetInt(PrefsPrefix + SectionNames[i], OpenByDefault[i] ? 1 : 0) != 0;
        }

        void Update()
        {
            if (!_host.InputBlocked && Input.GetKeyDown(KeyCode.Tab)) SetCollapsed(!_collapsed);
        }

        void SetCollapsed(bool collapsed)
        {
            _collapsed = collapsed;
            PlayerPrefs.SetInt(PrefsPrefix + "collapsed", collapsed ? 1 : 0);
        }

        void OnGUI()
        {
            if (!string.IsNullOrEmpty(_host.Error))
            {
                GUI.color = Color.red;
                GUI.Label(new Rect(Margin, Margin, 700, 60), _host.Error);
                return;
            }
            if (_host.Sim == null) return;
            _rich ??= new GUIStyle(GUI.skin.label) { richText = true, wordWrap = true };
            _header ??= new GUIStyle(GUI.skin.button) { alignment = TextAnchor.MiddleLeft, fontStyle = FontStyle.Bold };

            // The area is as tall as the screen allows; the box inside it is
            // only as tall as what is open.
            GUILayout.BeginArea(new Rect(Margin, Margin, Width, Screen.height - 2 * Margin));
            GUILayout.BeginVertical(GUI.skin.box);
            DrawTopBar();
            if (!_collapsed)
            {
                if (Foldout(Section.World)) DrawWorld();
                if (Foldout(Section.Faith)) DrawFaith();
                if (Foldout(Section.Tribes)) DrawTribes();
                if (Foldout(Section.Region)) DrawRegion();
                if (Foldout(Section.Controls)) DrawControls();
            }
            if (!string.IsNullOrEmpty(_host.LastRejection)) GUILayout.Label(_host.LastRejection, _rich);
            GUILayout.EndVertical();
            // Tell the host where the panel is, so clicks on it don't reach the map.
            if (Event.current.type == EventType.Repaint)
            {
                Rect box = GUILayoutUtility.GetLastRect();
                _host.UiRect = new Rect(box.x + Margin, box.y + Margin, box.width, box.height);
            }
            GUILayout.EndArea();
        }

        /// <summary>Always shown: tick, pause and speed, and the collapse button.</summary>
        void DrawTopBar()
        {
            var s = _host.Stats;
            GUILayout.BeginHorizontal();
            if (GUILayout.Button(s.IsPaused ? "Play" : "Pause", GUILayout.Width(60))) _host.TogglePause();
            for (int speed = 1; speed <= 5; speed++)
            {
                GUI.enabled = speed != s.Speed;
                if (GUILayout.Button(speed.ToString(), GUILayout.Width(26))) _host.SetSpeed(speed);
            }
            GUI.enabled = true;
            GUILayout.Label($"Tick {s.Tick}", GUILayout.ExpandWidth(true));
            if (GUILayout.Button(_collapsed ? "▼" : "▲", GUILayout.Width(28))) SetCollapsed(!_collapsed);
            GUILayout.EndHorizontal();
            if (_collapsed)
                GUILayout.Label($"Faith {_host.Sim.Faith()} · population {s.Population} · Tab to open");
        }

        /// <summary>A section's header button; returns whether the section is open.</summary>
        bool Foldout(Section section)
        {
            int i = (int)section;
            string arrow = _open[i] ? "▾" : "▸";
            if (GUILayout.Button($"{arrow} {SectionNames[i]}", _header))
            {
                _open[i] = !_open[i];
                PlayerPrefs.SetInt(PrefsPrefix + SectionNames[i], _open[i] ? 1 : 0);
            }
            return _open[i];
        }

        void DrawWorld()
        {
            var s = _host.Stats;
            GUILayout.Label($"{s.TicksPerSecond} ticks/s · Population {s.Population} / {s.Housing} · Houses {s.Houses}");
            GUILayout.Label($"Food {s.Food}   Wood {s.Wood}   Stone {s.Stone}");
            GUILayout.Label($"Births {s.Births}   Deaths {s.Deaths} ({s.CrowdingDeaths} from crowding)");
            GUILayout.Label($"Islands {_host.Sim.IslandCount}   Regions {_host.RegionCount}" +
                            (_map != null ? $"   Map view: {_map.View} (R)" : ""));
        }

        void DrawFaith()
        {
            GUILayout.Label($"Your faith: {_host.Sim.Faith()}", _rich);
            GUILayout.Label("Bless 10 · create 25 · omen 15. Your believers' prayers refill it.", _rich);
            uint met = _host.Sim.KnownGods();
            var gods = new System.Text.StringBuilder();
            for (int g = 0; g < 32; g++)
                if ((met & (1u << g)) != 0) gods.Append(gods.Length == 0 ? "" : ", ").Append($"god {g}");
            GUILayout.Label($"Gods met through your believers: {(gods.Length == 0 ? "none yet" : gods.ToString())}" +
                            $" (of {_host.Stats.PlayerCount - 1} rivals)", _rich);
        }

        /// <summary>Every tribe, yours marked, with what the sim says about it.</summary>
        void DrawTribes()
        {
            for (int i = 0; i < _host.TribeCount; i++)
            {
                var t = _host.Tribes[i];
                string who = t.Patron == NativeSim.LocalPlayer ? "yours" : $"god {t.Patron}";
                string species = t.Species == 1 ? "Sauran" : "Human";
                string swatch = $"<color=#{TribeColours.Hex(t.Id)}>■</color>";
                if (t.Settlements == 0)
                {
                    GUILayout.Label($"{swatch} Tribe {t.Id} ({who}, {species}): gone", _rich);
                    continue;
                }
                string omen = t.Omen == OmenState.Heeded ? $" · heeding omen (region {t.OmenRegion})"
                            : t.Omen == OmenState.Ignored ? " · ignored the omen" : "";
                GUILayout.Label(
                    $"{swatch} <b>Tribe {t.Id}</b> ({who}, {species}): {t.Population} people, {t.Settlements} regions\n" +
                    $"food {t.Food} · wood {t.Wood} · stone {t.Stone} · bold {t.Boldness} · devout {t.Devotion}{omen}",
                    _rich);
            }
        }

        void DrawRegion()
        {
            if (_host.TryGetHoveredRegion(out var region))
            {
                // Residents per 100 land tiles, and the overpopulation level the
                // sim computed from them. Display only; the sim decides.
                uint per100 = region.LandTiles == 0 ? 0 : region.Population * 100 / region.LandTiles;
                string owner = region.Owner == TheomachyNative.NoTribe ? "unclaimed" : $"tribe {region.Owner}";
                GUILayout.Label($"Region {region.Id} on island {region.Island}, {owner}: {region.LandTiles} tiles, " +
                                $"{region.Population} people ({per100} per 100 tiles)" +
                                (region.Crowding > 0 ? $", {CrowdingName(region.Crowding)}" : ""), _rich);
            }
            else
            {
                GUILayout.Label(_host.HasHoveredTile ? "Open sea" : "Point at the map to see a region.");
            }
        }

        void DrawControls()
        {
            GUILayout.Label("Space pause · 1-5 speed · WASD pan · wheel zoom · Tab hide this panel", _rich);
            GUILayout.Label("Left click: bless land · Right click: create villager on your land", _rich);
            GUILayout.Label("O: send your tribes an omen over the region under the mouse", _rich);
            GUILayout.Label("F5 quicksave · F9 quickload · F6 save replay · R map view · Esc menu", _rich);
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
