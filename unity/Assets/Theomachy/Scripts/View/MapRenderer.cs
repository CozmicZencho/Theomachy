// Draws the terrain as one texture on a quad, one pixel per tile.
// Rebuilds only when the simulation reports a terrain change.

using Theomachy.Native;
using Theomachy.Simulation;
using UnityEngine;

namespace Theomachy.View
{
    [RequireComponent(typeof(SimulationHost))]
    public sealed class MapRenderer : MonoBehaviour
    {
        static readonly Color32[] Palette =
        {
            new Color32(40, 90, 160, 255),   // Water
            new Color32(110, 170, 80, 255),  // Grass
            new Color32(35, 100, 45, 255),   // Forest
            new Color32(140, 125, 105, 255), // Hills
            new Color32(150, 60, 120, 255),  // Berries
        };

        SimulationHost _host;
        Texture2D _texture;
        byte[] _terrain;
        Color32[] _pixels;
        uint _shownRevision;
        NativeSim _shownSim;
        Material _material;

        void Start()
        {
            _host = GetComponent<SimulationHost>();
            var sim = _host.Sim;
            if (sim == null) return;

            _terrain = new byte[sim.Width * sim.Height];
            _pixels = new Color32[_terrain.Length];
            _texture = new Texture2D(sim.Width, sim.Height, TextureFormat.RGBA32, false)
            {
                filterMode = FilterMode.Point,
                wrapMode = TextureWrapMode.Clamp,
            };

            var quad = GameObject.CreatePrimitive(PrimitiveType.Quad);
            quad.name = "Map";
            Destroy(quad.GetComponent<Collider>());
            quad.transform.SetParent(transform, false);
            // Tile (x, y) covers world [x, x+1) x [y, y+1).
            quad.transform.localPosition = new Vector3(sim.Width / 2f, sim.Height / 2f, 1f);
            quad.transform.localScale = new Vector3(sim.Width, sim.Height, 1f);
            _material = new Material(ShaderLookup.UnlitTinted()) { mainTexture = _texture };
            quad.GetComponent<MeshRenderer>().sharedMaterial = _material;
        }

        void OnDestroy()
        {
            // Quitting to the main menu destroys the world; free what Start made.
            if (_texture != null) Destroy(_texture);
            if (_material != null) Destroy(_material);
        }

        void LateUpdate()
        {
            var sim = _host.Sim;
            if (sim == null || _texture == null) return;
            uint revision = sim.MapRevision;
            // A quickload swaps in a new world, whose revision may happen to match.
            if (sim == _shownSim && revision == _shownRevision) return;
            if (sim.Width * sim.Height != _terrain.Length) return; // size changes need a new texture
            _shownSim = sim;
            _shownRevision = revision;

            sim.CopyTerrain(_terrain);
            for (int i = 0; i < _terrain.Length; i++)
                _pixels[i] = _terrain[i] < Palette.Length ? Palette[_terrain[i]] : new Color32(255, 0, 255, 255);
            // Both the simulation and Texture2D store rows from y = 0 upward.
            _texture.SetPixels32(_pixels);
            _texture.Apply(false);
        }
    }
}
