// Draws each villager as a small square in its species' placeholder tint,
// gliding between tiles, with a thin rim in its tribe's colour (a slightly
// larger square behind it), and each settlement's hearth as a larger square.
// A villager carrying a load is tinted toward what it carries. Deliberately simple: swap in sprites or animated
// models later without touching the simulation.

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
        readonly List<Renderer> _rims = new List<Renderer>();
        MaterialPropertyBlock _props;
        Material _material;
        readonly List<Transform> _hearths = new List<Transform>();
        readonly List<Renderer> _hearthRenderers = new List<Renderer>();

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
        }

        void OnDestroy()
        {
            if (_material != null) Destroy(_material);
        }

        void LateUpdate()
        {
            var sim = _host.Sim;
            if (sim == null) return;

            DrawHearths();
            int count = sim.CopyVillagers(ref _buffer, _host.Stats.Population);
            while (_pool.Count < count)
            {
                var q = MakeQuad("Villager", EmptyHanded, size);
                _pool.Add(q);
                _renderers.Add(q.GetComponent<Renderer>());
                // The tribe rim: a larger quad behind, as a child so it follows.
                var rim = MakeQuad("Rim", Color.white, 1f);
                rim.SetParent(q, false);
                rim.localScale = Vector3.one * 1.35f;
                rim.localPosition = new Vector3(0f, 0f, 0.1f);
                _rims.Add(rim.GetComponent<Renderer>());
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

                // Species placeholder: the body in the species' tint, the rim in the tribe's colour.
                Color body = SpeciesColour(v.Species);
                Color tint = v.Carrying == Carrying.Nothing
                    ? body
                    : Color.Lerp(body, CarryColors[(int)v.Carrying & 3], 0.5f);
                SetTint(_props, tint);
                _renderers[i].SetPropertyBlock(_props);
                SetTint(_props, TribeColours.For(v.Tribe));
                _rims[i].SetPropertyBlock(_props);
            }
        }

        /// <summary>One square per settlement hearth, in its tribe's colour, darker edged by size.</summary>
        void DrawHearths()
        {
            int count = _host.SettlementCount;
            var settlements = _host.Settlements;
            while (_hearths.Count < count)
            {
                var q = MakeQuad("Hearth", Color.white, 1.3f);
                _hearths.Add(q);
                _hearthRenderers.Add(q.GetComponent<Renderer>());
            }
            for (int i = 0; i < _hearths.Count; i++)
            {
                bool active = i < count;
                _hearths[i].gameObject.SetActive(active);
                if (!active) continue;
                var s = settlements[i];
                _hearths[i].localPosition = new Vector3(s.HearthX + 0.5f, s.HearthY + 0.5f, 0.5f);
                SetTint(_props, Color.Lerp(TribeColours.For(s.Tribe), Color.black, 0.25f));
                _hearthRenderers[i].SetPropertyBlock(_props);
            }
        }

        static Color SpeciesColour(byte species)
        {
            uint rgb = SpeciesTable.Tint(species);
            return new Color32((byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb, 255);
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
