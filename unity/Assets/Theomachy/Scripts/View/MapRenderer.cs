// Draws the map as one texture on a quad, PixelsPerTile pixels across each
// tile so region borders can be thin lines inside the edge tiles.
// Four views, cycled with R: tribes (land tinted by the tribe that owns it,
// with borders between owners; unclaimed land untinted), regions (each region
// tinted its own colour, with borders), islands (each island tinted, with
// coasts) and plain terrain. Rebuilds only when the terrain, the world, region
// ownership or the view changes. Colours are presentation only; region ids,
// owners and borders all come from the sim.

using Theomachy.Native;
using Theomachy.Simulation;
using UnityEngine;

namespace Theomachy.View
{
    public enum MapView { Tribes, Regions, Islands, Terrain }

    [RequireComponent(typeof(SimulationHost))]
    public sealed class MapRenderer : MonoBehaviour
    {
        /// <summary>Texture pixels along each side of a tile.</summary>
        const int PixelsPerTile = 4;

        static readonly Color32[] Palette =
        {
            new Color32(40, 90, 160, 255),   // Water
            new Color32(110, 170, 80, 255),  // Grass
            new Color32(35, 100, 45, 255),   // Forest
            new Color32(140, 125, 105, 255), // Hills
            new Color32(150, 60, 120, 255),  // Berries
        };

        static readonly Color32 BorderColour = new Color32(25, 20, 15, 255);

        [Tooltip("How strongly region and island colours tint the terrain, 0..1.")]
        [Range(0f, 1f)] public float tint = 0.5f;

        public MapView View { get; private set; } = MapView.Tribes;

        SimulationHost _host;
        Texture2D _texture;
        byte[] _terrain;
        Color32[] _pixels;
        uint _shownRevision;
        NativeSim _shownSim;
        MapView _shownView;
        int _shownOwnership = -1;
        int _width, _height;
        Material _material;

        void Start()
        {
            _host = GetComponent<SimulationHost>();
            var sim = _host.Sim;
            if (sim == null) return;

            _width = sim.Width;
            _height = sim.Height;
            _terrain = new byte[_width * _height];
            _pixels = new Color32[_terrain.Length * PixelsPerTile * PixelsPerTile];
            _texture = new Texture2D(_width * PixelsPerTile, _height * PixelsPerTile, TextureFormat.RGBA32, false)
            {
                filterMode = FilterMode.Point,
                wrapMode = TextureWrapMode.Clamp,
            };

            var quad = GameObject.CreatePrimitive(PrimitiveType.Quad);
            quad.name = "Map";
            Destroy(quad.GetComponent<Collider>());
            quad.transform.SetParent(transform, false);
            // Tile (x, y) covers world [x, x+1) x [y, y+1).
            quad.transform.localPosition = new Vector3(_width / 2f, _height / 2f, 1f);
            quad.transform.localScale = new Vector3(_width, _height, 1f);
            _material = new Material(ShaderLookup.UnlitTinted()) { mainTexture = _texture };
            quad.GetComponent<MeshRenderer>().sharedMaterial = _material;
        }

        void OnDestroy()
        {
            // Quitting to the main menu destroys the world; free what Start made.
            if (_texture != null) Destroy(_texture);
            if (_material != null) Destroy(_material);
        }

        void Update()
        {
            if (_host != null && !_host.InputBlocked && Input.GetKeyDown(KeyCode.R))
                View = (MapView)(((int)View + 1) % 4);
        }

        void LateUpdate()
        {
            var sim = _host.Sim;
            if (sim == null || _texture == null) return;
            if (sim.Width != _width || sim.Height != _height) return; // size changes need a new texture
            uint revision = sim.MapRevision;
            // A quickload swaps in a new world, whose revision may happen to match.
            int ownership = _host.OwnershipVersion;
            bool ownersMatter = View == MapView.Tribes && ownership != _shownOwnership;
            if (sim == _shownSim && revision == _shownRevision && View == _shownView && !ownersMatter) return;
            uint[] regions = _host.RegionsSource == sim ? _host.TileRegions : null;
            if (View != MapView.Terrain && regions == null) return; // region data arrives next frame
            _shownSim = sim;
            _shownRevision = revision;
            _shownView = View;
            _shownOwnership = ownership;

            sim.CopyTerrain(_terrain);
            Redraw(regions);
        }

        void Redraw(uint[] regions)
        {
            var hostRegions = _host.Regions;
            int texWidth = _width * PixelsPerTile;
            for (int y = 0; y < _height; y++)
            {
                for (int x = 0; x < _width; x++)
                {
                    int i = y * _width + x;
                    byte t = _terrain[i];
                    Color32 colour = t < Palette.Length ? Palette[t] : new Color32(255, 0, 255, 255);

                    // The id whose areas this view outlines: region or island.
                    // In the tribes view that is the owning tribe; unclaimed land has none.
                    uint area = TheomachyNative.NoRegion;
                    if (View != MapView.Terrain && regions[i] != TheomachyNative.NoRegion)
                    {
                        area = AreaOf(regions[i], hostRegions);
                        if (area != TheomachyNative.NoRegion)
                            colour = Color32.Lerp(colour, AreaColour(area, View), tint);
                    }

                    // Which edges of this tile face a different area of land.
                    bool left = area != TheomachyNative.NoRegion && Differs(regions, hostRegions, area, x - 1, y);
                    bool right = area != TheomachyNative.NoRegion && Differs(regions, hostRegions, area, x + 1, y);
                    bool down = area != TheomachyNative.NoRegion && Differs(regions, hostRegions, area, x, y - 1);
                    bool up = area != TheomachyNative.NoRegion && Differs(regions, hostRegions, area, x, y + 1);

                    for (int py = 0; py < PixelsPerTile; py++)
                    {
                        int row = (y * PixelsPerTile + py) * texWidth + x * PixelsPerTile;
                        for (int px = 0; px < PixelsPerTile; px++)
                        {
                            bool border = (left && px == 0) || (right && px == PixelsPerTile - 1) ||
                                          (down && py == 0) || (up && py == PixelsPerTile - 1);
                            _pixels[row + px] = border ? BorderColour : colour;
                        }
                    }
                }
            }
            // Both the simulation and Texture2D store rows from y = 0 upward.
            _texture.SetPixels32(_pixels);
            _texture.Apply(false);
        }

        /// <summary>True if (x, y) is land in a different area than <paramref name="area"/>.</summary>
        bool Differs(uint[] regions, TheoRegion[] hostRegions, uint area, int x, int y)
        {
            if (x < 0 || y < 0 || x >= _width || y >= _height) return false;
            uint other = regions[y * _width + x];
            if (other == TheomachyNative.NoRegion) return false; // coast: the sea shows it already
            return AreaOf(other, hostRegions) != area;
        }

        /// <summary>What a region counts as in this view: itself, its island or its owner.</summary>
        uint AreaOf(uint region, TheoRegion[] hostRegions)
        {
            if (View == MapView.Regions || hostRegions == null || region >= hostRegions.Length) return region;
            if (View == MapView.Islands) return hostRegions[region].Island;
            return hostRegions[region].Owner; // NoTribe (same value as NoRegion) for unclaimed land
        }

        /// <summary>A stable, well-spread colour per id (golden-ratio hues).</summary>
        static Color32 AreaColour(uint id, MapView view)
        {
            if (view == MapView.Tribes) return TribeColours.For(id);
            float hue = (id * 0.618034f + (view == MapView.Islands ? 0.3f : 0f)) % 1f;
            return Color.HSVToRGB(hue, 0.65f, 0.95f);
        }
    }
}
