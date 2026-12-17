// Builds the prototype at play time, so it runs from any scene (even an empty
// one) with no manual setup. Once the project has a real scene, add the
// components there by hand and this steps aside.

using Theomachy.Simulation;
using Theomachy.UI;
using Theomachy.View;
using UnityEngine;

namespace Theomachy
{
    static class Bootstrap
    {
        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void CreateWorldIfMissing()
        {
            if (Object.FindFirstObjectByType<SimulationHost>() != null) return;

            var root = new GameObject("Theomachy");
            var host = root.AddComponent<SimulationHost>();
            root.AddComponent<MapRenderer>();
            root.AddComponent<VillagerRenderer>();
            root.AddComponent<SimHud>();

            var cam = Camera.main;
            if (cam == null)
            {
                cam = new GameObject("Main Camera").AddComponent<Camera>();
                cam.tag = "MainCamera";
            }
            cam.gameObject.AddComponent<CameraController>().host = host;
        }
    }
}
