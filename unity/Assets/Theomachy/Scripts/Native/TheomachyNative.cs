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
        /// <summary>Commands the sim has refused since the game began.</summary>
        public uint RejectedCommands;
        /// <summary>Gods in the match, 1..32. The local human is player 0.</summary>
        public uint PlayerCount;
        /// <summary>Tribes in the match, living or not.</summary>
        public uint TribeCount;
        /// <summary>Deaths from sickness in overcrowded regions.</summary>
        public uint CrowdingDeaths;
        public byte Speed;
        public byte Paused;
        byte _r0, _r1, _r2, _r3, _r4, _r5;

        public bool IsPaused => Paused != 0;
    }

    public enum RejectReason : byte
    {
        UnknownPlayer = 1,
        OutOfBounds = 2,
        NotYourLand = 3,
        NoLandNearby = 4,
        NothingToBless = 5,
        TooLate = 6,
        NoFollowers = 7,
        NotEnoughFaith = 8,
    }

    public enum CommandKind : byte { SpawnVillager = 1, Bless = 2, Omen = 3 }

    /// <summary>A command the sim refused, and why.</summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct TheoRejection
    {
        /// <summary>The tick the command was meant for.</summary>
        public ulong Tick;
        public uint Seq;
        public byte Player;
        public RejectReason Reason;
        public CommandKind Command;
        byte _r0;

        public string Describe()
        {
            switch (Reason)
            {
                case RejectReason.UnknownPlayer: return "no such god";
                case RejectReason.OutOfBounds: return "target is off the map";
                case RejectReason.NotYourLand: return "none of your followers live there";
                case RejectReason.NoLandNearby: return "no land near the target";
                case RejectReason.NothingToBless: return "no grass there to bless";
                case RejectReason.TooLate: return "command arrived too late";
                case RejectReason.NoFollowers: return "no tribe follows you";
                case RejectReason.NotEnoughFaith: return "not enough faith";
                default: return "refused";
            }
        }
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
        /// <summary>Species id (0 human, 1 sauran). Pick a model by it; use a placeholder if none.</summary>
        public byte Species;
        byte _r0;
        /// <summary>The tribe this villager belongs to.</summary>
        public uint Tribe;
    }

    /// <summary>
    /// One region (province). Regions are fixed when the map is generated;
    /// only <see cref="Population"/> changes as the game runs.
    /// </summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct TheoRegion
    {
        public uint Id;
        public uint Island;
        public uint LandTiles;
        /// <summary>Villagers standing in the region right now.</summary>
        public uint Population;
        /// <summary>The tile nearest the region's middle, for labels.</summary>
        public int CenterX;
        public int CenterY;
        /// <summary>Regions sharing a land border with this one.</summary>
        public uint NeighbourCount;
        /// <summary>The tribe that owns it, or <see cref="TheomachyNative.NoTribe"/>.</summary>
        public uint Owner;
        /// <summary>Overpopulation level, 0 (fine) to 3 (packed).</summary>
        public uint Crowding;
    }

    public enum OmenState : byte { None = 0, Heeded = 1, Ignored = 2 }

    /// <summary>One tribe. Everything here can change as the game runs.</summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct TheoTribe
    {
        public uint Id;
        /// <summary>The god it follows.</summary>
        public uint Patron;
        public uint Species;
        public uint Population;
        /// <summary>Regions it owns, one settlement each. 0 once it has died out.</summary>
        public uint Settlements;
        public uint Housing;
        public uint Food;
        public uint Wood;
        public uint Stone;
        public int CapitalX;
        public int CapitalY;
        /// <summary>Temperament, 0..100.</summary>
        public byte Boldness;
        public byte Devotion;
        public OmenState Omen;
        byte _r0;
        /// <summary>The region the omen points at, or <see cref="TheomachyNative.NoRegion"/>.</summary>
        public uint OmenRegion;
    }

    /// <summary>One settlement: a tribe's hearth in a region it owns.</summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct TheoSettlement
    {
        public uint Tribe;
        public uint Region;
        public int HearthX;
        public int HearthY;
    }

    /// <summary>Raw entry points. Prefer the <see cref="NativeSim"/> wrapper.</summary>
    public static class TheomachyNative
    {
        public const uint AbiVersion = 5;

        /// <summary>Region id stored for water tiles, which belong to no region.</summary>
        public const uint NoRegion = 0xFFFFFFFF;

        /// <summary>Owner stored for a region no tribe holds.</summary>
        public const uint NoTribe = 0xFFFFFFFF;

        // Unity resolves this to theomachy_ffi.dll, libtheomachy_ffi.dylib or
        // libtheomachy_ffi.so in Assets/Plugins.
        const string Lib = "theomachy_ffi";

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_abi_version();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_version();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr theo_sim_create(ulong seed, uint width, uint height);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr theo_sim_create_match(ulong seed, uint width, uint height, uint aiGods);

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
        public static extern uint theo_sim_island_count(IntPtr sim);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_region_count(IntPtr sim);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_copy_tile_regions(IntPtr sim, [Out] uint[] regions, uint capacity);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_copy_regions(IntPtr sim, [Out] TheoRegion[] regions, uint capacity);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_known_gods(IntPtr sim, byte player);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_faith(IntPtr sim, byte player);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_tribe_count(IntPtr sim);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_copy_tribes(IntPtr sim, [Out] TheoTribe[] tribes, uint capacity);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_settlement_count(IntPtr sim);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_copy_settlements(IntPtr sim, [Out] TheoSettlement[] settlements, uint capacity);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_copy_villagers(IntPtr sim, [Out] TheoVillager[] villagers, uint capacity);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void theo_sim_cmd_spawn_villager(IntPtr sim, byte player, int x, int y);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void theo_sim_cmd_bless(IntPtr sim, byte player, int x, int y);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void theo_sim_cmd_omen(IntPtr sim, byte player, int x, int y);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern byte theo_sim_last_rejection(IntPtr sim, out TheoRejection rejection);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_save_replay(IntPtr sim, [Out] byte[] buffer, uint capacity);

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

        /// <summary>The local human's seat. Single-player is always player 0.</summary>
        public const byte LocalPlayer = 0;

        /// <summary>
        /// A new match: the local human plus <paramref name="aiGods"/> AI gods
        /// (at most 32 gods in all).
        /// </summary>
        public NativeSim(ulong seed, int width, int height, int aiGods = 0)
            : this(CheckAbi(() => TheomachyNative.theo_sim_create_match(
                seed, (uint)width, (uint)height, (uint)Math.Max(0, aiGods))))
        {
        }

        NativeSim(IntPtr handle)
        {
            _handle = handle;
            Width = (int)TheomachyNative.theo_sim_map_width(_handle);
            Height = (int)TheomachyNative.theo_sim_map_height(_handle);
            // The local god's capital, for the camera; the map centre if it has no tribe.
            if (TheomachyNative.theo_sim_home(_handle, out int hx, out int hy) == 0)
            {
                hx = Width / 2;
                hy = Height / 2;
            }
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

        /// <summary>
        /// The game so far as a replay file (setup plus every command). Play it
        /// back with <c>theomachy-headless --replay FILE</c>, which checks every hash.
        /// </summary>
        public byte[] SaveReplay()
        {
            uint size = TheomachyNative.theo_sim_save_replay(_handle, null, 0);
            var buffer = new byte[size];
            TheomachyNative.theo_sim_save_replay(_handle, buffer, size);
            return buffer;
        }

        /// <summary>The most recently refused command, if any.</summary>
        public bool TryGetLastRejection(out TheoRejection rejection) =>
            TheomachyNative.theo_sim_last_rejection(_handle, out rejection) != 0;

        /// <summary>The rules version this plugin was built with.</summary>
        public static uint SimVersion => TheomachyNative.theo_sim_version();

        /// <summary>The whole world as bytes, including the RNG, pending commands and replay so far.</summary>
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

        public int IslandCount => (int)TheomachyNative.theo_sim_island_count(_handle);
        public int RegionCount => (int)TheomachyNative.theo_sim_region_count(_handle);

        /// <summary>
        /// Fills <paramref name="buffer"/> (Width * Height values) with each tile's
        /// region id, or <see cref="TheomachyNative.NoRegion"/> for water. Regions
        /// never change after generation, so copy this once per world.
        /// </summary>
        public void CopyTileRegions(uint[] buffer) =>
            TheomachyNative.theo_sim_copy_tile_regions(_handle, buffer, (uint)buffer.Length);

        /// <summary>
        /// Copies every region, in id order, into <paramref name="buffer"/>,
        /// growing it if needed. Returns how many entries are valid.
        /// </summary>
        public int CopyRegions(ref TheoRegion[] buffer)
        {
            int count = RegionCount;
            if (buffer == null || buffer.Length < count) buffer = new TheoRegion[count];
            return (int)TheomachyNative.theo_sim_copy_regions(_handle, buffer, (uint)buffer.Length);
        }

        public int TribeCount => (int)TheomachyNative.theo_sim_tribe_count(_handle);

        /// <summary>
        /// The gods <paramref name="player"/> has met through its believers, one
        /// bit per player id.
        /// </summary>
        public uint KnownGods(byte player = LocalPlayer) => TheomachyNative.theo_sim_known_gods(_handle, player);

        /// <summary>A god's faith, which pays for its powers. Believers' prayers refill it.</summary>
        public uint Faith(byte player = LocalPlayer) => TheomachyNative.theo_sim_faith(_handle, player);

        /// <summary>
        /// Copies every tribe, in id order, into <paramref name="buffer"/>,
        /// growing it if needed. Returns how many entries are valid.
        /// </summary>
        public int CopyTribes(ref TheoTribe[] buffer)
        {
            int count = TribeCount;
            if (buffer == null || buffer.Length < count) buffer = new TheoTribe[Math.Max(4, count)];
            return (int)TheomachyNative.theo_sim_copy_tribes(_handle, buffer, (uint)buffer.Length);
        }

        /// <summary>
        /// Copies every settlement (hearth) into <paramref name="buffer"/>,
        /// growing it if needed. Returns how many entries are valid.
        /// </summary>
        public int CopySettlements(ref TheoSettlement[] buffer)
        {
            int count = (int)TheomachyNative.theo_sim_settlement_count(_handle);
            if (buffer == null || buffer.Length < count) buffer = new TheoSettlement[Math.Max(16, count * 2)];
            return (int)TheomachyNative.theo_sim_copy_settlements(_handle, buffer, (uint)buffer.Length);
        }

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

        public void SpawnVillager(int x, int y, byte player = LocalPlayer) =>
            TheomachyNative.theo_sim_cmd_spawn_villager(_handle, player, x, y);

        public void Bless(int x, int y, byte player = LocalPlayer) =>
            TheomachyNative.theo_sim_cmd_bless(_handle, player, x, y);

        /// <summary>An omen over the region at (x, y). Your tribes may heed it or not.</summary>
        public void Omen(int x, int y, byte player = LocalPlayer) =>
            TheomachyNative.theo_sim_cmd_omen(_handle, player, x, y);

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
