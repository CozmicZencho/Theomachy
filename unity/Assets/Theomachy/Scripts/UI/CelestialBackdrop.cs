// The celestial look for menus and loading screens: a deep night sky with two
// slowly drifting star layers (parallax), a faint nebula, twinkling, and the
// rim of a world glowing below. Everything is generated in code at first use,
// so there are no art assets yet. Presentation only: it uses its own fixed
// System.Random seed and never touches the sim.
//
// Theme rule (see docs/DESIGN.md): menus and loading screens are celestial;
// the in-game map and HUD are history-themed (parchment, ink, manuscript).

using UnityEngine;

namespace Theomachy.UI
{
    static class CelestialBackdrop
    {
        const int StarTexWidth = 1024;
        const int StarTexHeight = 512;

        static Texture2D _sky, _farStars, _nearStars, _world;

        // Palette shared with MenuGui.
        public static readonly Color Gold = new Color(0.96f, 0.84f, 0.52f);
        public static readonly Color PaleGold = new Color(1f, 0.93f, 0.74f);
        public static readonly Color Starlight = new Color(0.86f, 0.89f, 1f);
        public static readonly Color DeepSpace = new Color(0.02f, 0.02f, 0.07f);
        public static readonly Color Indigo = new Color(0.07f, 0.06f, 0.2f);

        /// <summary>
        /// Draws the sky over the whole canvas. <paramref name="opacity"/> below 1
        /// lets the game show through, as the pause menu does.
        /// </summary>
        public static void Draw(float opacity, bool withWorld)
        {
            EnsureTextures();
            float w = MenuGui.CanvasWidth, h = MenuGui.CanvasHeight;
            var full = new Rect(0, 0, w, h);
            float t = Time.unscaledTime;
            var previous = GUI.color;

            GUI.color = new Color(1, 1, 1, opacity);
            GUI.DrawTexture(full, _sky, ScaleMode.StretchToFill, true);

            // The star textures span two canvas heights and repeat sideways.
            float span = w / h * 0.5f;
            GUI.color = new Color(1, 1, 1, opacity * 0.9f);
            GUI.DrawTextureWithTexCoords(full, _farStars, new Rect(t * 0.002f, 0, span, 1), true);
            float twinkle = 0.8f + 0.2f * Mathf.Sin(t * 1.7f);
            GUI.color = new Color(1, 1, 1, opacity * twinkle);
            GUI.DrawTextureWithTexCoords(full, _nearStars, new Rect(t * 0.005f + 0.37f, 0.2f, span, 1), true);

            if (withWorld)
            {
                // A huge world, mostly below the screen: only its glowing rim shows.
                float size = Mathf.Max(w, h) * 1.9f;
                // The body fills 88% of the texture, so its top edge sits 6% below the rect's.
                var rect = new Rect((w - size) / 2f, h * 0.84f - size * 0.06f, size, size);
                GUI.color = new Color(1, 1, 1, opacity);
                GUI.DrawTexture(rect, _world, ScaleMode.StretchToFill, true);
            }
            GUI.color = previous;
        }

        static void EnsureTextures()
        {
            if (_sky != null) return;
            var rng = new System.Random(20261217);
            _sky = MakeSky();
            _farStars = MakeStars(rng, count: 1400, maxRadius: 1.2f, brightness: 0.7f, nebula: true);
            _nearStars = MakeStars(rng, count: 220, maxRadius: 2.4f, brightness: 1f, nebula: false);
            _world = MakeWorld(512);
        }

        static Texture2D NewTexture(int w, int h, TextureWrapMode wrap) => new Texture2D(w, h, TextureFormat.RGBA32, false)
        {
            wrapMode = wrap,
            filterMode = FilterMode.Bilinear,
            hideFlags = HideFlags.HideAndDontSave,
        };

        /// <summary>Vertical gradient: deep space at the top to indigo near the horizon.</summary>
        static Texture2D MakeSky()
        {
            const int h = 256;
            var tex = NewTexture(1, h, TextureWrapMode.Clamp);
            var pixels = new Color32[h];
            for (int y = 0; y < h; y++)
            {
                float k = (float)y / (h - 1); // 0 at the bottom of the screen
                pixels[y] = Color.Lerp(Indigo, DeepSpace, Mathf.SmoothStep(0f, 1f, k));
            }
            tex.SetPixels32(pixels);
            tex.Apply(false);
            return tex;
        }

        static Texture2D MakeStars(System.Random rng, int count, float maxRadius, float brightness, bool nebula)
        {
            int w = StarTexWidth, h = StarTexHeight;
            var col = new Color[w * h];

            if (nebula)
            {
                // A few soft coloured clouds, wrapped sideways so the texture tiles.
                var tints = new[] { new Color(0.45f, 0.25f, 0.7f), new Color(0.2f, 0.45f, 0.7f), new Color(0.7f, 0.3f, 0.5f) };
                for (int i = 0; i < 7; i++)
                {
                    float cx = (float)rng.NextDouble() * w, cy = (float)(0.3 + 0.6 * rng.NextDouble()) * h;
                    float r = (float)(60 + 120 * rng.NextDouble());
                    var tint = tints[i % tints.Length];
                    float strength = (float)(0.08 + 0.1 * rng.NextDouble());
                    Blob(col, w, h, cx, cy, r, tint, strength, additive: true);
                }
            }

            for (int i = 0; i < count; i++)
            {
                float x = (float)rng.NextDouble() * w, y = (float)rng.NextDouble() * h;
                // Most stars are faint; a few are bright.
                float b = brightness * Mathf.Pow((float)rng.NextDouble(), 2.2f) * 0.85f + 0.15f;
                float r = 0.5f + maxRadius * Mathf.Pow((float)rng.NextDouble(), 3f);
                var tint = Color.Lerp(Starlight, PaleGold, (float)rng.NextDouble() * 0.6f);
                Blob(col, w, h, x, y, r, tint, b, additive: false);
            }

            var pixels = new Color32[col.Length];
            for (int i = 0; i < col.Length; i++) pixels[i] = col[i];
            var tex = NewTexture(w, h, TextureWrapMode.Repeat);
            tex.SetPixels32(pixels);
            tex.Apply(false);
            return tex;
        }

        /// <summary>A soft round spot, wrapping horizontally.</summary>
        static void Blob(Color[] col, int w, int h, float cx, float cy, float radius, Color tint, float strength, bool additive)
        {
            int reach = Mathf.CeilToInt(radius * 2f);
            for (int dy = -reach; dy <= reach; dy++)
            {
                int y = Mathf.FloorToInt(cy) + dy;
                if (y < 0 || y >= h) continue;
                for (int dx = -reach; dx <= reach; dx++)
                {
                    int x = ((Mathf.FloorToInt(cx) + dx) % w + w) % w;
                    float d2 = (dx * dx + dy * dy) / (radius * radius);
                    float a = strength * Mathf.Exp(-d2 * 2f);
                    if (a < 0.003f) continue;
                    var c = col[y * w + x];
                    float na = additive ? Mathf.Min(1f, c.a + a) : Mathf.Max(c.a, a);
                    var rgb = additive ? Color.Lerp(c, tint, a / Mathf.Max(na, 1e-4f)) : (a >= c.a ? tint : c);
                    col[y * w + x] = new Color(rgb.r, rgb.g, rgb.b, na);
                }
            }
        }

        /// <summary>A dark world with a thin bright atmosphere and a soft outer glow.</summary>
        static Texture2D MakeWorld(int size)
        {
            var tex = NewTexture(size, size, TextureWrapMode.Clamp);
            var pixels = new Color32[size * size];
            var ocean = new Color(0.03f, 0.06f, 0.14f);
            var air = new Color(0.45f, 0.7f, 1f);
            float c = (size - 1) / 2f;
            float body = size * 0.44f;
            for (int y = 0; y < size; y++)
            for (int x = 0; x < size; x++)
            {
                float d = Mathf.Sqrt((x - c) * (x - c) + (y - c) * (y - c));
                Color p;
                if (d <= body)
                {
                    // Lit from above: brighter towards the top rim.
                    float rim = Mathf.Pow(d / body, 8f);
                    float top = Mathf.Clamp01((y - c) / body);
                    p = Color.Lerp(ocean, air, rim * (0.4f + 0.6f * top));
                    p.a = 1f;
                }
                else
                {
                    float glow = Mathf.Exp(-(d - body) / (size * 0.025f));
                    p = new Color(air.r, air.g, air.b, glow * 0.8f);
                }
                pixels[y * size + x] = p;
            }
            tex.SetPixels32(pixels);
            tex.Apply(false);
            return tex;
        }
    }
}
