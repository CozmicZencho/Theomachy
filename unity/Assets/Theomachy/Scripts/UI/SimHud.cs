// The in-game side panel, using IMGUI so it needs no scene setup. Replace
// with UI Toolkit or uGUI once the game has a real interface.
//
// The panel collapses to a one-line bar (the button at its top right, or
// Tab), and each section (World, Faith and gods, Tribes, Region, Controls)
// folds open or shut on its own. What is open is a display preference kept
// in PlayerPrefs, never in saves. Shift+click on a person opens their card
// in a separate window (traits, quirks, faith, needs, and the dream picker);
// it can be dragged and closed, and shows whoever was Shift+clicked last.
// Everything shown comes from the sim.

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

        const float PersonWidth = 440f;
        const int PersonWindowId = 7101;
        Rect _personWindow = new Rect(0, 0, PersonWidth, 10);
        bool _personWindowPlaced;

        Vector2 _scroll;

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
                // Many tribes and a person card can outgrow the screen: scroll.
                _scroll = GUILayout.BeginScrollView(_scroll, GUILayout.MaxHeight(Screen.height - 4 * Margin - 60));
                if (Foldout(Section.World)) DrawWorld();
                if (Foldout(Section.Faith)) DrawFaith();
                if (Foldout(Section.Tribes)) DrawTribes();
                if (Foldout(Section.Region)) DrawRegion();
                if (Foldout(Section.Controls)) DrawControls();
                GUILayout.EndScrollView();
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
            DrawPersonWindow();
        }

        /// <summary>
        /// The picked person's card in its own window, top right at first,
        /// draggable by its title, closed with its X. Shift+clicking someone
        /// else shows them in the same window.
        /// </summary>
        void DrawPersonWindow()
        {
            if (_host.SelectedPerson == 0)
            {
                _host.PersonWindowRect = Rect.zero;
                return;
            }
            if (!_personWindowPlaced)
            {
                _personWindow = new Rect(Screen.width - PersonWidth - Margin, Margin, PersonWidth, 10);
                _personWindowPlaced = true;
            }
            // Height 10 + ExpandHeight(false): the window fits its content each frame.
            _personWindow.height = 10;
            _personWindow = GUILayout.Window(PersonWindowId, _personWindow, DrawPersonContents,
                $"Person #{_host.SelectedPerson}", GUILayout.Width(PersonWidth), GUILayout.ExpandHeight(false));
            // Keep it on screen.
            _personWindow.x = Mathf.Clamp(_personWindow.x, 0, Mathf.Max(0, Screen.width - _personWindow.width));
            _personWindow.y = Mathf.Clamp(_personWindow.y, 0, Mathf.Max(0, Screen.height - 40));
            _host.PersonWindowRect = _personWindow;
        }

        void DrawPersonContents(int id)
        {
            // The close button sits in the title bar's right corner.
            if (GUI.Button(new Rect(_personWindow.width - 26, 2, 22, 16), "X"))
            {
                _host.ClearPerson();
                return;
            }
            DrawPerson();
            GUI.DragWindow(new Rect(0, 0, _personWindow.width - 30, 20));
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
            GUILayout.Label($"Conversions {s.Conversions} · breakaways {s.Breakaways} · festivals {s.Festivals}\n" +
                            $"Raids {s.Raids} ({s.RaidDeaths} dead) · dreams true {s.DreamsTrue}, false {s.DreamsFalse}\n" +
                            $"Creatures led people to food {s.GuidesFound} times, to nothing {s.GuidesFailed}", _rich);
        }

        void DrawFaith()
        {
            GUILayout.Label($"Your faith: {_host.Sim.Faith()} · believers: {_host.Stats.LocalBelievers}", _rich);
            GUILayout.Label("Bless 10 · create 25 · omen 15 · dream 20. Paid by how strongly your believers " +
                            "believe, wherever they live, and by their prayers and festivals.", _rich);
            DrawDomain();
            uint met = _host.Sim.KnownGods();
            var gods = new System.Text.StringBuilder();
            for (int g = 0; g < 32; g++)
                if ((met & (1u << g)) != 0) gods.Append(gods.Length == 0 ? "" : ", ").Append($"god {g}");
            GUILayout.Label($"Gods met through your believers: {(gods.Length == 0 ? "none yet" : gods.ToString())}" +
                            $" (of {_host.Stats.PlayerCount - 1} rivals)", _rich);
        }

        /// <summary>Your creature domain, or buttons to choose one (once).</summary>
        void DrawDomain()
        {
            var domains = DomainTable.All;
            uint mine = _host.Sim.Domain();
            if (mine < domains.Length)
            {
                var d = domains[mine];
                GUILayout.Label($"Your domain: <b>{d.NameText}</b> · guiding a person costs {d.GuideCost} faith, " +
                                $"reaches {d.Reach} tiles, finds {DomainTable.FindsText(d.Finds)}", _rich);
                return;
            }
            GUILayout.Label("<b>Choose your creature domain</b> (once). Its creatures lead people to food, " +
                            "and you appear as them in dreams.", _rich);
            for (uint i = 0; i < domains.Length; i++)
            {
                var d = domains[i];
                string label = $"{d.NameText}: {d.GuideCost} faith, reach {d.Reach}, finds {DomainTable.FindsText(d.Finds)}";
                if (GUILayout.Button(label)) _host.Sim.ChooseDomain(i);
            }
        }

        /// <summary>Every tribe, yours marked, with what the sim says about it.</summary>
        void DrawTribes()
        {
            for (int i = 0; i < _host.TribeCount; i++)
            {
                var t = _host.Tribes[i];
                string who = t.Patron == NativeSim.LocalPlayer ? "yours" : $"god {t.Patron}";
                string species = SpeciesTable.Name(t.Species);
                string swatch = $"<color=#{TribeColours.Hex(t.Id)}>■</color>";
                if (t.Settlements == 0)
                {
                    GUILayout.Label($"{swatch} Tribe {t.Id} ({who}, {species}): gone", _rich);
                    continue;
                }
                string omen = t.Omen == OmenState.Heeded ? $" · heeding omen (region {t.OmenRegion})"
                            : t.Omen == OmenState.Ignored ? " · ignored the omen" : "";
                string image = t.HasImage ? $" · sees its god as a {t.ImageSymbol}" : "";
                string raid = t.Raid == RaidState.None ? ""
                    : $"\nlast raid (tick {t.RaidTick}) on tribe {t.RaidTarget}: {(t.Raid == RaidState.Won ? "won" : "lost")}, " +
                      $"{t.RaidRaiders} vs {t.RaidDefenders}, loot {t.RaidLoot}, lost {t.RaidRaidersLost}/{t.RaidDefendersLost}";
                string dream = t.Dream == DreamState.None ? ""
                    : $"\ndream of a {t.DreamSymbol} ({t.DreamMeaning}): {DreamStateName(t.Dream)}";
                GUILayout.Label(
                    $"{swatch} <b>Tribe {t.Id}</b> ({who}, {species}): {t.Population} people, {t.Settlements} regions\n" +
                    $"food {t.Food} · wood {t.Wood} · stone {t.Stone} · bold {t.Boldness} · devout {t.Devotion}{omen}\n" +
                    $"faith {t.MeanFaith} · {t.LoyalPercent}% follow their god{image}{raid}{dream}",
                    _rich);
            }
        }

        /// <summary>The picked person's card, and the dream picker.</summary>
        void DrawPerson()
        {
            if (!_host.HasPerson)
            {
                GUILayout.Label("They have died.", _rich);
                return;
            }
            var p = _host.Person;
            string species = SpeciesTable.Name(p.Species);
            string god = p.God == NativeSim.LocalPlayer ? "you" : $"god {p.God}";
            bool ownTribeGod = _host.TryGetTribe(p.Tribe, out var tribe) && tribe.Patron == p.God;
            string parents = p.ParentA == 0 ? "no parents (a founder, or made by a god)" : $"child of #{p.ParentA} and #{p.ParentB}";
            GUILayout.Label($"<b>#{p.Id}, {p.Archetype}</b> · {species} of tribe {p.Tribe} · age {p.Age} of {p.Lifespan}\n" +
                            $"Believes in {god} (faith {p.Faith}){(ownTribeGod ? "" : " <i>(not their tribe's god)</i>")}\n" +
                            $"{PersonText.Task(p.Task, p.Activity)} · {parents}", _rich);

            // Traits now, with what they were born with where life has changed them.
            var traits = new System.Text.StringBuilder();
            for (int i = 0; i < PersonText.TraitNames.Length; i++)
            {
                int now = p.Trait(i), born = p.NatureOf(i);
                traits.Append(i % 2 == 0 ? "" : "    ").Append($"{PersonText.TraitNames[i]} {Bar(now)} {now}");
                if (now != born) traits.Append($" <i>(born {born})</i>");
                if (i % 2 == 1) traits.Append('\n');
            }
            GUILayout.Label(traits.ToString().TrimEnd(), _rich);

            var innate = new System.Text.StringBuilder();
            var learned = new System.Text.StringBuilder();
            for (int q = 0; q < PersonText.QuirkNames.Length; q++)
            {
                if (!p.HasQuirk(q)) continue;
                var into = q < PersonText.InnateQuirks ? innate : learned;
                into.Append(into.Length == 0 ? "" : ", ").Append(PersonText.QuirkNames[q]);
            }
            GUILayout.Label($"Born: {(innate.Length == 0 ? "-" : innate.ToString())}\n" +
                            $"Life: {(learned.Length == 0 ? "-" : learned.ToString())}", _rich);
            GUILayout.Label($"Hunger {p.Hunger} · tired {p.Fatigue / 10}% · lonely {p.Loneliness / 10}% · " +
                            $"wants to pray {p.PrayUrge / 10}%", _rich);

            // The dream picker: a symbol, a meaning and a place, then Send.
            GUILayout.Label("<b>Send a dream</b> (20 faith): pick a symbol and a meaning, choose the place on the map, then send.", _rich);
            var symbols = System.Enum.GetNames(typeof(DreamSymbol));
            _host.PickedSymbol = (DreamSymbol)GUILayout.SelectionGrid((int)_host.PickedSymbol, symbols, 4);
            var meanings = new[] { "Food is there", "Settle there", "Danger there" };
            _host.PickedMeaning = (DreamMeaning)GUILayout.SelectionGrid((int)_host.PickedMeaning, meanings, 3);
            GUILayout.BeginHorizontal();
            string place = _host.ChoosingDreamPlace ? "Click the map..."
                : _host.HasDreamPlace ? $"Place: tile {_host.DreamX}, {_host.DreamY} (change)"
                : "Choose place on map";
            if (GUILayout.Button(place)) _host.ChoosingDreamPlace = !_host.ChoosingDreamPlace;
            GUI.enabled = _host.HasDreamPlace && !_host.ChoosingDreamPlace;
            if (GUILayout.Button("Send dream", GUILayout.Width(110))) _host.SendDream();
            GUI.enabled = true;
            GUILayout.EndHorizontal();

            // A creature of your domain leads them to the same chosen place.
            var domains = DomainTable.All;
            uint mine = _host.Sim.Domain();
            if (mine < domains.Length)
            {
                var d = domains[mine];
                GUI.enabled = _host.HasDreamPlace && !_host.ChoosingDreamPlace;
                if (GUILayout.Button($"Send a creature to lead them there ({d.GuideCost} faith, within {d.Reach} tiles)"))
                    _host.SendGuide();
                GUI.enabled = true;
            }
            else
            {
                GUILayout.Label("<i>Choose a creature domain (Faith and gods) to guide people to food.</i>", _rich);
            }
        }

        static string Bar(int value)
        {
            int filled = Mathf.Clamp((value + 5) / 10, 0, 10);
            return "<color=#c9a227>" + new string('|', filled) + "</color><color=#555555>" + new string('|', 10 - filled) + "</color>";
        }

        static string DreamStateName(DreamState state)
        {
            switch (state)
            {
                case DreamState.BeingChecked: return "people went to see";
                case DreamState.True: return "it came true";
                case DreamState.False: return "it was false";
                case DreamState.NeverChecked: return "nobody checked in time";
                default: return "";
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
            GUILayout.Label("Shift + left click: open a person's card (and send them a dream from it)", _rich);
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
