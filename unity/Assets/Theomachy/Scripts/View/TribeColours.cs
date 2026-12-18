// One colour per tribe, shared by the map, the hearths, the villagers and the
// HUD. Presentation only: the sim knows tribes by id and never by colour.

using UnityEngine;

namespace Theomachy.View
{
    public static class TribeColours
    {
        // Strong, distinct colours first (in the spirit of a manuscript map's
        // inks), then golden-ratio hues for tribes past the palette.
        static readonly Color32[] Inks =
        {
            new Color32(200, 60, 50, 255),   // vermilion
            new Color32(40, 90, 170, 255),   // lapis
            new Color32(220, 170, 40, 255),  // gold ochre
            new Color32(60, 140, 80, 255),   // verdigris
            new Color32(130, 60, 150, 255),  // murex purple
            new Color32(230, 120, 40, 255),  // orpiment
            new Color32(60, 160, 170, 255),  // turquoise
            new Color32(150, 90, 60, 255),   // umber
        };

        public static Color32 For(uint tribe)
        {
            if (tribe < Inks.Length) return Inks[tribe];
            float hue = (tribe * 0.618034f) % 1f;
            return Color.HSVToRGB(hue, 0.7f, 0.85f);
        }

        /// <summary>Rich text hex, for IMGUI labels.</summary>
        public static string Hex(uint tribe) => ColorUtility.ToHtmlStringRGB(For(tribe));
    }
}
