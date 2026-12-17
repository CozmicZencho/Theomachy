// Draws each villager as a small coloured square, gliding between tiles.
// Deliberately simple: swap in sprites or animated models later without
// touching the simulation.

using System.Collections.Generic;
using Theomachy.Native;
using Theomachy.Simulation;
using UnityEngine;

namespace Theomachy.View
{
    [RequireComponent(typeof(SimulationHost))]
    public sealed class VillagerRenderer : MonoBehaviour
    {
        [Range(0.2f, 1f)] public float size = 0.6f;

        SimulationHost _host;
        TheoVillager[] _buffer;
        readonly List<Transform> _pool = new List<Transform>();
        readonly List<Renderer> _renderers = new List<Renderer>();
        MaterialPropertyBlock _props;
        Material _material;
        Transform _home;

        static readonly Color EmptyHanded = new Color(1f, 0.92f, 0.75f);
        static readonly Color[] CarryColors =
        {
            EmptyHanded,
            new Color(0.95f, 0.3f, 0.5f), // Food
            new Color(0.6f, 0.4f, 0.2f),  // Wood
            new Color(0.75f, 0.75f, 0.8f) // Stone
        };

        void Start()
        {
            _host = GetComponent<SimulationHost>();
            _props = new MaterialPropertyBlock();
            _material = new Material(ShaderLookup.UnlitTinted());
            if (_host.Sim == null) return;

            _home = MakeQuad("Home", new Color(0.9f, 0.75f, 0.2f), 1.2f);
            _home.localPosition = new Vector3(_host.Sim.HomeX + 0.5f, _host.Sim.HomeY + 0.5f, 0.5f);
        }

        void OnDestroy()
        {
            if (_material != null) Destroy(_material);
        }

        void LateUpdate()
        {
            var sim = _host.Sim;
            if (sim == null) return;

            _home.localPosition = new Vector3(sim.HomeX + 0.5f, sim.HomeY + 0.5f, 0.5f);
            int count = sim.CopyVillagers(ref _buffer, _host.Stats.Population);
            while (_pool.Count < count)
            {
                var q = MakeQuad("Villager", EmptyHanded, size);
                _pool.Add(q);
                _renderers.Add(q.GetComponent<Renderer>());
            }

            // Ticks between steps, from the core (MOVE_TICKS). Spreading the
            // sub-tick alpha over it keeps motion smooth at every speed.
            const float moveTicks = 3f;
            float alpha = _host.Stats.IsPaused ? 0f : _host.TickAlpha;
            for (int i = 0; i < _pool.Count; i++)
            {
                bool active = i < count;
                _pool[i].gameObject.SetActive(active);
                if (!active) continue;

                var v = _buffer[i];
                float t = Mathf.Clamp01(v.StepPermille / 1000f + alpha / moveTicks);
                float x = Mathf.Lerp(v.X, v.NextX, t) + 0.5f;
                float y = Mathf.Lerp(v.Y, v.NextY, t) + 0.5f;
                _pool[i].localPosition = new Vector3(x, y, 0f);

                SetTint(_props, CarryColors[(int)v.Carrying & 3]);
                _renderers[i].SetPropertyBlock(_props);
            }
        }

        // Built-In and sprite shaders tint with _Color; URP Unlit uses _BaseColor.
        static void SetTint(MaterialPropertyBlock props, Color color)
        {
            props.SetColor("_Color", color);
            props.SetColor("_BaseColor", color);
        }

        Transform MakeQuad(string name, Color color, float scale)
        {
            var go = GameObject.CreatePrimitive(PrimitiveType.Quad);
            go.name = name;
            Destroy(go.GetComponent<Collider>());
            go.transform.SetParent(transform, false);
            go.transform.localScale = Vector3.one * scale;
            var r = go.GetComponent<MeshRenderer>();
            r.sharedMaterial = _material;
            var props = new MaterialPropertyBlock();
            SetTint(props, color);
            r.SetPropertyBlock(props);
            return go.transform;
        }
    }
}
