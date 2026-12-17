// Player preferences that are not game state: display and sound. Stored in
// PlayerPrefs on this machine, never in saves or replays.

using UnityEngine;

namespace Theomachy.UI
{
    public static class GameOptions
    {
        const string FullscreenKey = "options.fullscreen";
        const string VSyncKey = "options.vsync";
        const string VolumeKey = "options.volume";

        public static bool Fullscreen
        {
            get => PlayerPrefs.GetInt(FullscreenKey, Screen.fullScreen ? 1 : 0) != 0;
            set { PlayerPrefs.SetInt(FullscreenKey, value ? 1 : 0); Apply(); }
        }

        public static bool VSync
        {
            get => PlayerPrefs.GetInt(VSyncKey, 1) != 0;
            set { PlayerPrefs.SetInt(VSyncKey, value ? 1 : 0); Apply(); }
        }

        /// <summary>Master volume, 0 to 1.</summary>
        public static float Volume
        {
            get => Mathf.Clamp01(PlayerPrefs.GetFloat(VolumeKey, 1f));
            set { PlayerPrefs.SetFloat(VolumeKey, Mathf.Clamp01(value)); Apply(); }
        }

        public static void Apply()
        {
            // The editor's Game view ignores fullscreen; it takes effect in a build.
            if (!Application.isEditor) Screen.fullScreen = Fullscreen;
            QualitySettings.vSyncCount = VSync ? 1 : 0;
            AudioListener.volume = Volume;
        }

        public static void Save() => PlayerPrefs.Save();
    }
}
