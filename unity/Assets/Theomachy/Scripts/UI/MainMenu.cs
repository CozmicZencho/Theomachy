// The title screen: Single Player, Load Game, Multiplayer (not yet), Settings
// and Exit. Single Player opens a new-game screen for the world seed and map
// size. The menu only collects choices; the sim builds the world from them.

using System;
using UnityEngine;

namespace Theomachy.UI
{
    public sealed class MainMenu : MonoBehaviour
    {
        enum Page { Main, NewGame, Settings }

        /// <summary>Map sizes offered on the new-game screen (square, in tiles).</summary>
        static readonly (string Name, int Tiles)[] MapSizes =
        {
            ("Small", 64), ("Medium", 96), ("Large", 128), ("Huge", 256),
        };
        const int DefaultMapSize = 1; // Medium: room for several islands (0.3)

        Page _screen = Page.Main;
        string _seedText = "12345";
        int _mapSize = DefaultMapSize;

        /// <summary>Rival gods offered on the new-game screen. Each god gets a tribe (0.4).</summary>
        static readonly string[] RivalChoices = { "0", "1", "2", "3", "5", "7" };
        static readonly int[] RivalCounts = { 0, 1, 2, 3, 5, 7 };
        int _rivals = 1; // one rival: two tribes, each following its own god
        int _opening; // 0 every god starts with a tribe, 1 only a creature domain
        static readonly string[] OpeningChoices = { "Start with a tribe", "Start with only a domain" };
        string _message;

        void Update()
        {
            if (Input.GetKeyDown(KeyCode.Escape) && _screen != Page.Main) Back();
        }

        void Back()
        {
            if (_screen == Page.Settings) GameOptions.Save();
            _screen = Page.Main;
            _message = null;
        }

        void OnGUI()
        {
            MenuGui.Begin();
            MenuGui.Backdrop(1f);
            switch (_screen)
            {
                case Page.Main: DrawMain(); break;
                case Page.NewGame: DrawNewGame(); break;
                case Page.Settings: DrawSettings(); break;
            }
        }

        void DrawMain()
        {
            var column = MenuGui.Column(MenuGui.ButtonWidth, 520);
            // The title gets the full screen width, not the button column's,
            // so it never wraps.
            MenuGui.TitleLabel("THEOMACHY", new Rect(0, column.y, MenuGui.CanvasWidth, 90));
            GUI.Label(new Rect(0, column.y + 78, MenuGui.CanvasWidth, 30), "War of the Gods", MenuGui.Tagline);

            GUILayout.BeginArea(new Rect(column.x, column.y + 120, column.width, column.height - 120));

            if (MenuGui.BigButton("Single Player")) { _screen = Page.NewGame; _message = null; }
            GUILayout.Space(8);
            if (MenuGui.BigButton("Load Game", GameFlow.HasQuickSave))
                _message = GameFlow.LoadQuickSave();
            GUILayout.Space(8);
            MenuGui.BigButton("Multiplayer (coming in 2.0)", enabled: false);
            GUILayout.Space(8);
            if (MenuGui.BigButton("Settings")) { _screen = Page.Settings; _message = null; }
            GUILayout.Space(8);
            if (MenuGui.BigButton("Exit Game")) GameFlow.ExitGame();

            GUILayout.Space(16);
            if (!string.IsNullOrEmpty(_message)) GUILayout.Label(_message, MenuGui.Label);
            GUILayout.EndArea();
        }

        void DrawNewGame()
        {
            GUILayout.BeginArea(MenuGui.Column(440, 740));
            GUILayout.Label("New World", MenuGui.Subtitle, GUILayout.Height(50));
            GUILayout.Space(16);

            GUILayout.Label("World seed: the same seed always makes the same world. Type a number or any word.", MenuGui.Label);
            GUILayout.BeginHorizontal();
            _seedText = GUILayout.TextField(_seedText, 40, MenuGui.Field, GUILayout.Height(36));
            if (GUILayout.Button("Random", MenuGui.Button, GUILayout.Width(110), GUILayout.Height(36)))
                _seedText = RandomSeed().ToString();
            GUILayout.EndHorizontal();
            ulong seed = GameFlow.ParseSeed(_seedText);
            if (!ulong.TryParse(_seedText.Trim(), out _))
                GUILayout.Label($"Seed number: {seed}", MenuGui.Label);

            GUILayout.Space(16);
            GUILayout.Label("Map size", MenuGui.Label);
            var labels = new string[MapSizes.Length];
            for (int i = 0; i < MapSizes.Length; i++)
                labels[i] = $"{MapSizes[i].Name}\n{MapSizes[i].Tiles}x{MapSizes[i].Tiles}";
            _mapSize = GUILayout.Toolbar(_mapSize, labels, MenuGui.Button, GUILayout.Height(60));

            GUILayout.Space(16);
            GUILayout.Label("Rival gods: each god, you included, starts with a tribe that follows it.", MenuGui.Label);
            _rivals = GUILayout.Toolbar(_rivals, RivalChoices, MenuGui.Button, GUILayout.Height(40));

            GUILayout.Space(16);
            GUILayout.Label("Opening: with only a domain, nobody believes in you yet. Choose your creatures " +
                            "(Faith and gods) and lead people to food to win a first believer.", MenuGui.Label);
            _opening = GUILayout.Toolbar(_opening, OpeningChoices, MenuGui.Button, GUILayout.Height(40));

            GUILayout.Space(28);
            if (MenuGui.BigButton("Create World"))
            {
                int tiles = MapSizes[_mapSize].Tiles;
                GameFlow.StartNewGame(new NewGameSetup
                {
                    Seed = seed, MapWidth = tiles, MapHeight = tiles, AiGods = RivalCounts[_rivals],
                    DomainOpening = _opening == 1,
                });
            }
            GUILayout.Space(8);
            if (MenuGui.BigButton("Back")) Back();
            GUILayout.EndArea();
        }

        void DrawSettings()
        {
            GUILayout.BeginArea(MenuGui.Column(440, 420));
            GUILayout.Label("Settings", MenuGui.Subtitle, GUILayout.Height(50));
            GUILayout.Space(16);

            bool fullscreen = GUILayout.Toggle(GameOptions.Fullscreen, " Fullscreen (in a built game)", MenuGui.Label);
            if (fullscreen != GameOptions.Fullscreen) GameOptions.Fullscreen = fullscreen;
            GUILayout.Space(8);
            bool vsync = GUILayout.Toggle(GameOptions.VSync, " VSync", MenuGui.Label);
            if (vsync != GameOptions.VSync) GameOptions.VSync = vsync;
            GUILayout.Space(16);

            float volume = GameOptions.Volume;
            GUILayout.Label($"Master volume: {Mathf.RoundToInt(volume * 100)}%", MenuGui.Label);
            float newVolume = GUILayout.HorizontalSlider(volume, 0f, 1f);
            if (!Mathf.Approximately(newVolume, volume)) GameOptions.Volume = newVolume;

            GUILayout.Space(40);
            if (MenuGui.BigButton("Back")) Back();
            GUILayout.EndArea();
        }

        /// <summary>
        /// Picks a seed for the player. This is a menu choice, not sim
        /// randomness: the chosen seed goes into the world setup and replay.
        /// </summary>
        static ulong RandomSeed()
        {
            var bytes = Guid.NewGuid().ToByteArray();
            return BitConverter.ToUInt64(bytes, 0) % 10_000_000_000UL;
        }
    }
}
