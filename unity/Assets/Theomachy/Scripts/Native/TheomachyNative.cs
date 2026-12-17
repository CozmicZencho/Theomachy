// P/Invoke bindings for the Rust simulation core (core/ffi/src/lib.rs).
//
// Every signature and struct here mirrors the Rust side exactly. If you change
// one, change the other and bump AbiVersion on both sides.

using System;
using System.Runtime.InteropServices;

namespace Theomachy.Native
{
    [StructLayout(LayoutKind.Sequential)]
    public struct TheoStats
    {
        public ulong Tick;
        public uint Population;
        public uint Housing;
        public uint Food;
        public uint Wood;
        public uint Stone;
        public uint Births;
        public uint Deaths;
        public uint Houses;
        public uint TicksPerSecond;
        /// <summary>Fraction of the way to the next tick, 0..1000.</summary>
        public uint TickAlphaPermille;
        public byte Speed;
        public byte Paused;
        byte _r0, _r1, _r2, _r3, _r4, _r5;

        public bool IsPaused => Paused != 0;
    }

    public enum Activity : byte { Idle = 0, Walking = 1, Gathering = 2, Returning = 3 }

    public enum Carrying : byte { Nothing = 0, Food = 1, Wood = 2, Stone = 3 }

    public enum Terrain : byte { Water = 0, Grass = 1, Forest = 2, Hills = 3, Berries = 4 }

    [StructLayout(LayoutKind.Sequential)]
    public struct TheoVillager
    {
        public uint Id;
        public int X;
        public int Y;
        public int NextX;
        public int NextY;
        /// <summary>Progress from (X, Y) to (NextX, NextY), 0..1000.</summary>
        public uint StepPermille;
        public Activity Activity;
        public Carrying Carrying;
        byte _r0, _r1;
    }

    /// <summary>Raw entry points. Prefer the <see cref="NativeSim"/> wrapper.</summary>
    public static class TheomachyNative
    {
        public const uint AbiVersion = 2;

        // Unity resolves this to theomachy_ffi.dll, libtheomachy_ffi.dylib or
        // libtheomachy_ffi.so in Assets/Plugins.
        const string Lib = "theomachy_ffi";

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_abi_version();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr theo_sim_create(ulong seed, uint width, uint height);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void theo_sim_destroy(IntPtr sim);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_advance(IntPtr sim, ulong elapsedMicros);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void theo_sim_step(IntPtr sim, uint ticks);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void theo_sim_set_paused(IntPtr sim, byte paused);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void theo_sim_set_speed(IntPtr sim, byte speed);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern byte theo_sim_get_stats(IntPtr sim, out TheoStats stats);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_map_width(IntPtr sim);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_map_height(IntPtr sim);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_map_revision(IntPtr sim);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern byte theo_sim_home(IntPtr sim, out int x, out int y);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_copy_terrain(IntPtr sim, [Out] byte[] terrain, uint capacity);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_copy_villagers(IntPtr sim, [Out] TheoVillager[] villagers, uint capacity);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void theo_sim_cmd_spawn_villager(IntPtr sim, int x, int y);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void theo_sim_cmd_bless(IntPtr sim, int x, int y);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern ulong theo_sim_state_hash(IntPtr sim);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_save(IntPtr sim, [Out] byte[] buffer, uint capacity);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr theo_sim_load(byte[] bytes, uint length);
    }

    /// <summary>
    /// Owns one native simulation. Dispose it (or let SimulationHost do so)
    /// to free the Rust memory.
    /// </summary>
    public sealed class NativeSim : IDisposable
    {
        IntPtr _handle;

        public NativeSim(ulong seed, int width, int height)
            : this(CheckAbi(() => TheomachyNative.theo_sim_create(seed, (uint)width, (uint)height)))
        {
        }

        NativeSim(IntPtr handle)
        {
            _handle = handle;
            Width = (int)TheomachyNative.theo_sim_map_width(_handle);
            Height = (int)TheomachyNative.theo_sim_map_height(_handle);
            TheomachyNative.theo_sim_home(_handle, out int hx, out int hy);
            HomeX = hx;
            HomeY = hy;
        }

        /// <summary>
        /// Restores a world from <see cref="Save"/> bytes. Returns null if the
        /// bytes are not a save this build can read.
        /// </summary>
        public static NativeSim Load(byte[] save)
        {
            IntPtr handle = CheckAbi(() => TheomachyNative.theo_sim_load(save, (uint)save.Length));
            return handle == IntPtr.Zero ? null : new NativeSim(handle);
        }

        /// <summary>The whole world as bytes, including the RNG and pending commands.</summary>
        public byte[] Save()
        {
            uint size = TheomachyNative.theo_sim_save(_handle, null, 0);
            var buffer = new byte[size];
            TheomachyNative.theo_sim_save(_handle, buffer, size);
            return buffer;
        }

        static IntPtr CheckAbi(Func<IntPtr> create)
        {
            uint abi = TheomachyNative.theo_abi_version();
            if (abi != TheomachyNative.AbiVersion)
                throw new InvalidOperationException(
                    $"theomachy_ffi plugin speaks ABI {abi} but the C# bindings expect {TheomachyNative.AbiVersion}. " +
                    "Rebuild the plugin with scripts/build-native and restart Unity.");
            return create();
        }

        public int Width { get; }
        public int Height { get; }
        public int HomeX { get; }
        public int HomeY { get; }
        public uint MapRevision => TheomachyNative.theo_sim_map_revision(_handle);
        public ulong StateHash => TheomachyNative.theo_sim_state_hash(_handle);

        /// <summary>Runs the ticks due after <paramref name="seconds"/> of real time.</summary>
        public uint Advance(double seconds) =>
            TheomachyNative.theo_sim_advance(_handle, (ulong)Math.Max(0, seconds * 1_000_000.0));

        public void Step(uint ticks) => TheomachyNative.theo_sim_step(_handle, ticks);
        public void SetPaused(bool paused) => TheomachyNative.theo_sim_set_paused(_handle, paused ? (byte)1 : (byte)0);
        public void SetSpeed(int speed) => TheomachyNative.theo_sim_set_speed(_handle, (byte)Math.Clamp(speed, 1, 5));

        public TheoStats GetStats()
        {
            TheomachyNative.theo_sim_get_stats(_handle, out var stats);
            return stats;
        }

        /// <summary>Fills <paramref name="buffer"/> (Width * Height bytes) with terrain.</summary>
        public void CopyTerrain(byte[] buffer) =>
            TheomachyNative.theo_sim_copy_terrain(_handle, buffer, (uint)buffer.Length);

        /// <summary>
        /// Copies villagers into <paramref name="buffer"/>, growing it if needed.
        /// Returns how many entries are valid.
        /// </summary>
        public int CopyVillagers(ref TheoVillager[] buffer, uint population)
        {
            if (buffer == null || buffer.Length < population)
                buffer = new TheoVillager[Math.Max(16, (int)population * 2)];
            return (int)TheomachyNative.theo_sim_copy_villagers(_handle, buffer, (uint)buffer.Length);
        }

        public void SpawnVillager(int x, int y) => TheomachyNative.theo_sim_cmd_spawn_villager(_handle, x, y);
        public void Bless(int x, int y) => TheomachyNative.theo_sim_cmd_bless(_handle, x, y);

        public void Dispose()
        {
            if (_handle != IntPtr.Zero)
            {
                TheomachyNative.theo_sim_destroy(_handle);
                _handle = IntPtr.Zero;
            }
        }
    }
}
