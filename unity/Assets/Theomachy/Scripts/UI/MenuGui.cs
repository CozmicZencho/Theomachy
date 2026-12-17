// Shared look for the IMGUI menus: a 1280x720 virtual canvas scaled to the
// screen, a dark backdrop and larger text. Placeholder until the game moves to
// UI Toolkit with real art.

using UnityEngine;

namespace Theomachy.UI
{
    static class MenuGui
    {
        public const float CanvasHeight = 720f;
        public const float ButtonWidth = 320f;
        public const float ButtonHeight = 44f;

        static GUIStyle _title, _subtitle, _button, _label, _field;

        /// <summary>Width of the virtual canvas, which keeps the screen's aspect ratio.</summary>
        public static float CanvasWidth => CanvasHeight * Screen.width / Mathf.Max(1, Screen.height);

        /// <summary>Call first in OnGUI. Scales everything so 720 units fill the screen height.</summary>
        public static void Begin()
        {
            float scale = Screen.height / CanvasHeight;
            GUI.matrix = Matrix4x4.TRS(Vector3.zero, Quaternion.identity, new Vector3(scale, scale, 1f));
        }

        public static void Backdrop(float alpha)
        {
            var previous = GUI.color;
            GUI.color = new Color(0.05f, 0.06f, 0.1f, alpha);
            GUI.DrawTexture(new Rect(0, 0, CanvasWidth, CanvasHeight), Texture2D.whiteTexture);
            GUI.color = previous;
        }

        /// <summary>A centred column of the given size.</summary>
        public static Rect Column(float width, float height) =>
            new Rect((CanvasWidth - width) / 2f, (CanvasHeight - height) / 2f, width, height);

        public static GUIStyle Title => _title ??= new GUIStyle(GUI.skin.label)
        {
            fontSize = TitleFontSize, fontStyle = FontStyle.Bold, alignment = TextAnchor.MiddleCenter,
            wordWrap = false, clipping = TextClipping.Overflow,
            normal = { textColor = new Color(0.95f, 0.85f, 0.55f) },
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
            GUI.Label(rect, text, style);
        }

        public static GUIStyle Subtitle => _subtitle ??= new GUIStyle(GUI.skin.label)
        {
            fontSize = 26, fontStyle = FontStyle.Bold, alignment = TextAnchor.MiddleCenter,
            wordWrap = false,
            normal = { textColor = new Color(0.9f, 0.9f, 0.95f) },
        };

        public static GUIStyle Button => _button ??= new GUIStyle(GUI.skin.button) { fontSize = 20 };

        public static GUIStyle Label => _label ??= new GUIStyle(GUI.skin.label)
        {
            fontSize = 17, wordWrap = true, normal = { textColor = new Color(0.85f, 0.87f, 0.92f) },
        };

        public static GUIStyle Field => _field ??= new GUIStyle(GUI.skin.textField)
        {
            fontSize = 18, alignment = TextAnchor.MiddleLeft,
        };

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
