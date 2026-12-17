// Shared look for the IMGUI menus: a 1280x720 virtual canvas scaled to the
// screen, the celestial backdrop, and starlit buttons with gold edges.
// Placeholder until the game moves to UI Toolkit with real art.

using UnityEngine;

namespace Theomachy.UI
{
    static class MenuGui
    {
        public const float CanvasHeight = 720f;
        public const float ButtonWidth = 320f;
        public const float ButtonHeight = 44f;

        static GUIStyle _title, _subtitle, _tagline, _button, _label, _field;

        /// <summary>Width of the virtual canvas, which keeps the screen's aspect ratio.</summary>
        public static float CanvasWidth => CanvasHeight * Screen.width / Mathf.Max(1, Screen.height);

        /// <summary>Call first in OnGUI. Scales everything so 720 units fill the screen height.</summary>
        public static void Begin()
        {
            float scale = Screen.height / CanvasHeight;
            GUI.matrix = Matrix4x4.TRS(Vector3.zero, Quaternion.identity, new Vector3(scale, scale, 1f));
        }

        /// <summary>
        /// The celestial sky behind a menu. Full opacity shows the world's rim
        /// below; lower opacity lets the game show through, without the world.
        /// </summary>
        public static void Backdrop(float opacity) => CelestialBackdrop.Draw(opacity, withWorld: opacity >= 1f);

        /// <summary>A centred column of the given size.</summary>
        public static Rect Column(float width, float height) =>
            new Rect((CanvasWidth - width) / 2f, (CanvasHeight - height) / 2f, width, height);

        public static GUIStyle Title => _title ??= new GUIStyle(GUI.skin.label)
        {
            fontSize = TitleFontSize, fontStyle = FontStyle.Bold, alignment = TextAnchor.MiddleCenter,
            wordWrap = false, clipping = TextClipping.Overflow,
            normal = { textColor = CelestialBackdrop.Gold },
        };

        const int TitleFontSize = 56;

        /// <summary>
        /// Draws one line of title text centred in <paramref name="rect"/>,
        /// shrinking the font if the window is too narrow for it.
        /// </summary>
        public static void TitleLabel(string text, Rect rect)
        {
            var style = Title;
            style.fontSize = TitleFontSize;
            float width = style.CalcSize(new GUIContent(text)).x;
            float room = rect.width * 0.9f;
            if (width > room)
                style.fontSize = Mathf.Max(12, Mathf.FloorToInt(TitleFontSize * room / width));
            // A soft violet shadow behind gold letters.
            var shadow = new Rect(rect.x + 2, rect.y + 3, rect.width, rect.height);
            var gold = style.normal.textColor;
            style.normal.textColor = new Color(0.3f, 0.15f, 0.5f, 0.8f);
            GUI.Label(shadow, text, style);
            style.normal.textColor = gold;
            GUI.Label(rect, text, style);
        }

        public static GUIStyle Tagline => _tagline ??= new GUIStyle(GUI.skin.label)
        {
            fontSize = 18, fontStyle = FontStyle.Italic, alignment = TextAnchor.MiddleCenter, wordWrap = false,
            clipping = TextClipping.Overflow,
            normal = { textColor = new Color(0.75f, 0.78f, 0.95f, 0.85f) },
        };

        public static GUIStyle Subtitle => _subtitle ??= new GUIStyle(GUI.skin.label)
        {
            fontSize = 26, fontStyle = FontStyle.Bold, alignment = TextAnchor.MiddleCenter,
            wordWrap = false,
            normal = { textColor = CelestialBackdrop.PaleGold },
        };

        public static GUIStyle Button => _button ??= MakeButton();

        static GUIStyle MakeButton()
        {
            // Night-blue glass with a gold edge; brighter on hover, gold-lit when pressed or selected.
            var normal = Panel(new Color(0.06f, 0.07f, 0.18f, 0.7f), new Color(0.96f, 0.84f, 0.52f, 0.45f));
            var hover = Panel(new Color(0.12f, 0.12f, 0.3f, 0.85f), new Color(0.96f, 0.84f, 0.52f, 0.95f));
            var active = Panel(new Color(0.32f, 0.26f, 0.16f, 0.9f), new Color(1f, 0.9f, 0.6f, 1f));
            var style = new GUIStyle(GUI.skin.button)
            {
                fontSize = 20,
                border = new RectOffset(3, 3, 3, 3),
                normal = { background = normal, textColor = new Color(0.9f, 0.9f, 0.96f) },
                hover = { background = hover, textColor = CelestialBackdrop.PaleGold },
                active = { background = active, textColor = Color.white },
                focused = { background = normal, textColor = new Color(0.9f, 0.9f, 0.96f) },
                onNormal = { background = active, textColor = Color.white },
                onHover = { background = active, textColor = Color.white },
                onActive = { background = active, textColor = Color.white },
            };
            return style;
        }

        /// <summary>A small 9-slice texture: a fill with a 1-pixel border.</summary>
        static Texture2D Panel(Color fill, Color edge)
        {
            const int n = 8;
            var tex = new Texture2D(n, n, TextureFormat.RGBA32, false)
            {
                filterMode = FilterMode.Point,
                hideFlags = HideFlags.HideAndDontSave,
            };
            var pixels = new Color32[n * n];
            for (int y = 0; y < n; y++)
            for (int x = 0; x < n; x++)
                pixels[y * n + x] = x == 0 || y == 0 || x == n - 1 || y == n - 1 ? edge : fill;
            tex.SetPixels32(pixels);
            tex.Apply(false);
            return tex;
        }

        public static GUIStyle Label => _label ??= new GUIStyle(GUI.skin.label)
        {
            fontSize = 17, wordWrap = true, normal = { textColor = new Color(0.85f, 0.87f, 0.92f) },
        };

        public static GUIStyle Field => _field ??= MakeField();

        static GUIStyle MakeField()
        {
            var normal = Panel(new Color(0.02f, 0.02f, 0.08f, 0.85f), new Color(0.96f, 0.84f, 0.52f, 0.4f));
            var focus = Panel(new Color(0.03f, 0.03f, 0.12f, 0.95f), new Color(0.96f, 0.84f, 0.52f, 0.9f));
            var text = new Color(0.95f, 0.95f, 1f);
            return new GUIStyle(GUI.skin.textField)
            {
                fontSize = 18, alignment = TextAnchor.MiddleLeft,
                border = new RectOffset(3, 3, 3, 3), padding = new RectOffset(10, 10, 4, 4),
                normal = { background = normal, textColor = text },
                hover = { background = focus, textColor = text },
                focused = { background = focus, textColor = text },
                active = { background = focus, textColor = text },
            };
        }

        public static bool BigButton(string text, bool enabled = true)
        {
            bool was = GUI.enabled;
            GUI.enabled = was && enabled;
            bool clicked = GUILayout.Button(text, Button, GUILayout.Height(ButtonHeight));
            GUI.enabled = was;
            return clicked;
        }
    }
}
