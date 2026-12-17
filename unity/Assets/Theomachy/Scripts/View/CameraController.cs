// Orthographic top-down camera. WASD or arrow keys pan, mouse wheel zooms.

using Theomachy.Simulation;
using UnityEngine;

namespace Theomachy.View
{
    [RequireComponent(typeof(Camera))]
    public sealed class CameraController : MonoBehaviour
    {
        public SimulationHost host;
        public float panSpeed = 30f;
        public float minZoom = 4f;
        public float maxZoom = 80f;

        Camera _camera;

        void Start()
        {
            _camera = GetComponent<Camera>();
            _camera.orthographic = true;
            transform.rotation = Quaternion.identity;
            _camera.clearFlags = CameraClearFlags.SolidColor;
            _camera.backgroundColor = new Color(0.08f, 0.1f, 0.16f);
            if (host != null && host.Sim != null)
            {
                transform.position = new Vector3(host.Sim.Width / 2f, host.Sim.Height / 2f, -10f);
                _camera.orthographicSize = host.Sim.Height / 2f + 2f;
            }
        }

        void Update()
        {
            // Unscaled: the camera must keep working while the game is paused.
            float dt = Time.unscaledDeltaTime;
            var move = new Vector3(Input.GetAxisRaw("Horizontal"), Input.GetAxisRaw("Vertical"), 0f);
            transform.position += move * panSpeed * dt * (_camera.orthographicSize / 20f);

            float scroll = Input.mouseScrollDelta.y;
            if (scroll != 0f)
                _camera.orthographicSize = Mathf.Clamp(_camera.orthographicSize * (1f - scroll * 0.1f), minZoom, maxZoom);
        }
    }
}
