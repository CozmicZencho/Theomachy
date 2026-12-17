// Minimal on-screen readout and controls, using IMGUI so it needs no scene
// setup. Replace with UI Toolkit or uGUI once the game has a real interface.

using Theomachy.Simulation;
using UnityEngine;

namespace Theomachy.UI
{
    [RequireComponent(typeof(SimulationHost))]
    public sealed class SimHud : MonoBehaviour
    {
        SimulationHost _host;

        void Awake() => _host = GetComponent<SimulationHost>();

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
            GUILayout.BeginArea(new Rect(10, 10, 320, 320), GUI.skin.box);
            GUILayout.Label($"Tick {s.Tick}   ({s.TicksPerSecond} ticks/s)");
            GUILayout.Label($"Population {s.Population} / {s.Housing}   Houses {s.Houses}");
            GUILayout.Label($"Food {s.Food}   Wood {s.Wood}   Stone {s.Stone}");
            GUILayout.Label($"Births {s.Births}   Deaths {s.Deaths}   Gods {s.PlayerCount}");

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
            GUILayout.Label("F5 quicksave · F9 quickload · F6 save replay · Esc menu");
            if (!string.IsNullOrEmpty(_host.LastRejection)) GUILayout.Label(_host.LastRejection);
            GUILayout.EndArea();
        }
    }
}
