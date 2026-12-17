// Finds an unlit, tintable shader that exists in the active render pipeline.
// The project uses the Built-In Render Pipeline today, which Unity deprecated
// in 6.5 (supported through the 6.7 LTS). This keeps the prototype rendering
// if the project moves to URP.

using UnityEngine;

namespace Theomachy.View
{
    static class ShaderLookup
    {
        static readonly string[] Candidates =
        {
            "Sprites/Default",
            "Universal Render Pipeline/2D/Sprite-Unlit-Default",
            "Universal Render Pipeline/Unlit",
        };

        public static Shader UnlitTinted()
        {
            foreach (var name in Candidates)
            {
                var shader = Shader.Find(name);
                if (shader != null) return shader;
            }
            Debug.LogError("Theomachy: no unlit shader found; the map and villagers will not render.");
            return null;
        }
    }
}
