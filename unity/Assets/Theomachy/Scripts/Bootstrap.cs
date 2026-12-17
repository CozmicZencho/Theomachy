// Starts the game at play time, so it runs from any scene (even an empty one)
// with no manual setup: it opens the main menu, and the menu builds the world.
// If a scene already has a SimulationHost, this steps aside and that scene
// plays directly, skipping the menu.

using Theomachy.Simulation;
using Theomachy.UI;
using UnityEngine;

namespace Theomachy
{
    static class Bootstrap
    {
        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Start()
        {
            GameOptions.Apply();
            if (Object.FindFirstObjectByType<SimulationHost>() != null) return;
            GameFlow.ShowMainMenu();
        }
    }
}
