// In-game menu on Esc: Resume, Save Game, Quit to Main Menu, Exit Game.
// Opening it pauses the sim's clock and closing it restores the old pace.
// While it is open the host ignores game input.

using Theomachy.Simulation;
using UnityEngine;

namespace Theomachy.UI
{
    [RequireComponent(typeof(SimulationHost))]
    public sealed class PauseMenu : MonoBehaviour
    {
        SimulationHost _host;
        bool _open;
        bool _wasPaused;
        string _message;

        public bool IsOpen => _open;

        void Awake() => _host = GetComponent<SimulationHost>();

        void Update()
        {
            if (Input.GetKeyDown(KeyCode.Escape))
            {
                if (_open) Close();
                else Open();
            }
        }

        void Open()
        {
            _open = true;
            _message = null;
            _wasPaused = _host.Stats.IsPaused;
            _host.SetPaused(true);
            _host.InputBlocked = true;
        }

        void Close()
        {
            _open = false;
            _host.SetPaused(_wasPaused);
            _host.InputBlocked = false;
        }

        void OnGUI()
        {
            if (!_open) return;
            // Draw above the HUD.
            GUI.depth = -10;
            MenuGui.Begin();
            MenuGui.Backdrop(0.85f);

            GUILayout.BeginArea(MenuGui.Column(MenuGui.ButtonWidth, 420));
            GUILayout.Label("Paused", MenuGui.Subtitle, GUILayout.Height(50));
            GUILayout.Space(20);
            if (MenuGui.BigButton("Resume")) Close();
            GUILayout.Space(8);
            if (MenuGui.BigButton("Save Game", _host.Sim != null))
            {
                _host.QuickSave();
                _message = $"Saved at tick {_host.Stats.Tick}.";
            }
            GUILayout.Space(8);
            if (MenuGui.BigButton("Quit to Main Menu")) GameFlow.ShowMainMenu();
            GUILayout.Space(8);
            if (MenuGui.BigButton("Exit Game")) GameFlow.ExitGame();
            GUILayout.Space(12);
            if (!string.IsNullOrEmpty(_message)) GUILayout.Label(_message, MenuGui.Label);
            GUILayout.EndArea();
        }
    }
}
