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
        /// <summary>People who turned to another god since the game began.</summary>
        public uint Conversions;
        /// <summary>Settlements that broke away to follow another god.</summary>
        public uint Breakaways;
        public uint Festivals;
        public uint Raids;
        /// <summary>Deaths in raids, on both sides.</summary>
        public uint RaidDeaths;
        /// <summary>Dreams people checked and found true, or false.</summary>
        public uint DreamsTrue;
        public uint DreamsFalse;
        /// <summary>Creature guidances that led someone to food, or to nothing.</summary>
        public uint GuidesFound;
        public uint GuidesFailed;
        /// <summary>People who believe in the local god, wherever they live.</summary>
        public uint LocalBelievers;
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
        NoSuchPerson = 9,
        UnknownDream = 10,
        NoDomain = 11,
        DomainNotAllowed = 12,
        TooFar = 13,
        NotYourCreature = 14,
    }

    public enum CommandKind : byte { SpawnVillager = 1, Bless = 2, Omen = 3, Dream = 4, ChooseDomain = 5, Guide = 6 }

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
                case RejectReason.NoSuchPerson: return "that person is gone";
                case RejectReason.UnknownDream: return "no such dream";
                case RejectReason.NoDomain: return "choose a creature domain first";
                case RejectReason.DomainNotAllowed: return "a god chooses its domain once";
                case RejectReason.TooFar: return "too far for your creatures";
                case RejectReason.NotYourCreature: return "that creature is not of your domain";
                default: return "refused";
            }
        }
    }

    public enum Activity : byte { Idle = 0, Walking = 1, Gathering = 2, Returning = 3, Resting = 4, Praying = 5, Talking = 6 }

    /// <summary>Why a person is walking, or what they will do when they arrive.</summary>
    public enum PersonTask : byte { Gather = 0, Rest = 1, Pray = 2, Talk = 3, Visit = 4, Explore = 5, CheckDream = 6, FollowCreature = 7 }

    /// <summary>The creature a god appears as in a dream.</summary>
    public enum DreamSymbol : byte { Wolf = 0, Heron = 1, Serpent = 2, Stag = 3, Owl = 4, Bear = 5, Salmon = 6, Beetle = 7 }

    /// <summary>What a dream says about its place.</summary>
    public enum DreamMeaning : byte { Food = 0, Settle = 1, Danger = 2 }

    public enum DreamState : byte { None = 0, BeingChecked = 1, True = 2, False = 3, NeverChecked = 4 }

    public enum RaidState : byte { None = 0, Won = 1, Lost = 2 }

    /// <summary>The named character a person's traits read as. Labels only; the sim reads the traits.</summary>
    public enum Archetype : byte
    {
        Ordinary = 0, Traitorous = 1, Opportunist = 2, Zealot = 3, Firebrand = 4, Mystic = 5, Gossip = 6,
        Loner = 7, Toiler = 8, Timid = 9, Steadfast = 10, Seeker = 11, Skeptic = 12,
    }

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
        /// <summary>Species id; see <see cref="SpeciesTable"/> for its name and placeholder tint.</summary>
        public byte Species;
        /// <summary>Why they are walking or what they are doing.</summary>
        public PersonTask Task;
        /// <summary>The tribe this villager belongs to.</summary>
        public uint Tribe;
    }

    /// <summary>One creature domain, for display (theo_domain_info).</summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct TheoDomain
    {
        /// <summary>UTF-8 name, padded with zero bytes.</summary>
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 16)]
        public byte[] Name;
        /// <summary>Faith a guidance costs.</summary>
        public uint GuideCost;
        /// <summary>Farthest place from the person, in tiles each way.</summary>
        public uint Reach;
        /// <summary>Base percent chance that a person follows.</summary>
        public uint Lure;
        /// <summary>0 berry bushes, 1 the water's edge, 2 any grass or forest.</summary>
        public uint Finds;
        /// <summary>Dream symbols it may use, one bit per <see cref="DreamSymbol"/>.</summary>
        public uint Symbols;

        public string NameText
        {
            get
            {
                int len = Array.IndexOf(Name, (byte)0);
                return System.Text.Encoding.UTF8.GetString(Name, 0, len < 0 ? Name.Length : len);
            }
        }

        public bool HasSymbol(DreamSymbol s) => (Symbols & (1u << (int)s)) != 0;
    }

    /// <summary>The creature domains, read once from the plugin.</summary>
    public static class DomainTable
    {
        static TheoDomain[] _domains;

        public static TheoDomain[] All
        {
            get
            {
                if (_domains != null) return _domains;
                uint count = TheomachyNative.theo_domain_count();
                _domains = new TheoDomain[count];
                for (uint i = 0; i < count; i++) TheomachyNative.theo_domain_info(i, out _domains[i]);
                return _domains;
            }
        }

        public static string FindsText(uint finds) =>
            finds == 1 ? "food at the water's edge" : finds == 2 ? "grubs on any open land" : "berry bushes";
    }

    /// <summary>One species, for display (theo_species_info).</summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct TheoSpecies
    {
        /// <summary>UTF-8 name, padded with zero bytes.</summary>
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 16)]
        public byte[] Name;
        /// <summary>Placeholder colour, 0xRRGGBB, until the species has art.</summary>
        public uint Tint;
        public uint MinLifespan;
        public uint LifespanSpread;
        public uint AdultAge;
        public uint PerHouse;
        public uint Speed;
        public uint CrowdTolerance;
    }

    /// <summary>
    /// Species names and tints, read once from the plugin so the UI never
    /// hard-codes species.
    /// </summary>
    public static class SpeciesTable
    {
        static string[] _names;
        static uint[] _tints;

        static void Load()
        {
            if (_names != null) return;
            uint count = TheomachyNative.theo_species_count();
            _names = new string[count];
            _tints = new uint[count];
            for (uint i = 0; i < count; i++)
            {
                if (TheomachyNative.theo_species_info(i, out var info) == 0) continue;
                int len = Array.IndexOf(info.Name, (byte)0);
                if (len < 0) len = info.Name.Length;
                _names[i] = System.Text.Encoding.UTF8.GetString(info.Name, 0, len);
                _tints[i] = info.Tint;
            }
        }

        public static string Name(uint id)
        {
            Load();
            return id < _names.Length && _names[id] != null ? _names[id] : $"species {id}";
        }

        /// <summary>0xRRGGBB; grey for an unknown id.</summary>
        public static uint Tint(uint id)
        {
            Load();
            return id < _tints.Length ? _tints[id] : 0x808080;
        }
    }

    /// <summary>Everything about one person, for the person card.</summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct TheoPerson
    {
        public uint Id;
        public uint Tribe;
        /// <summary>The god they believe in (not always their tribe's).</summary>
        public byte God;
        /// <summary>How strongly, 0..100.</summary>
        public byte Faith;
        public byte Species;
        public Archetype Archetype;
        // Current traits, 0..100, in PersonText.TraitNames order (read with Trait(i)),
        // then the traits they were born with (NatureOf(i)), which their children inherit.
        // Plain fields rather than a fixed buffer, so no unsafe code is needed.
        byte _t0, _t1, _t2, _t3, _t4, _t5, _t6, _t7;
        byte _n0, _n1, _n2, _n3, _n4, _n5, _n6, _n7;
        /// <summary>One bit per quirk, in <see cref="PersonText.QuirkNames"/> order.</summary>
        public uint Quirks;
        public uint Age;
        public uint Lifespan;
        public uint ParentA;
        public uint ParentB;
        /// <summary>Eats at 150, starves at 600.</summary>
        public ushort Hunger;
        /// <summary>Needs, 0..1000.</summary>
        public ushort Fatigue;
        public ushort Loneliness;
        public ushort PrayUrge;
        public Activity Activity;
        public PersonTask Task;
        byte _r0, _r1;
        public int X;
        public int Y;

        /// <summary>Current trait <paramref name="i"/>, 0..100, in <see cref="PersonText.TraitNames"/> order.</summary>
        public int Trait(int i)
        {
            switch (i)
            {
                case 0: return _t0;
                case 1: return _t1;
                case 2: return _t2;
                case 3: return _t3;
                case 4: return _t4;
                case 5: return _t5;
                case 6: return _t6;
                case 7: return _t7;
                default: return 0;
            }
        }

        /// <summary>Inborn trait <paramref name="i"/>: what they were born with.</summary>
        public int NatureOf(int i)
        {
            switch (i)
            {
                case 0: return _n0;
                case 1: return _n1;
                case 2: return _n2;
                case 3: return _n3;
                case 4: return _n4;
                case 5: return _n5;
                case 6: return _n6;
                case 7: return _n7;
                default: return 0;
            }
        }
        public bool HasQuirk(int bit) => (Quirks & (1u << bit)) != 0;
    }

    /// <summary>Names for what the sim sends as numbers. Display only.</summary>
    public static class PersonText
    {
        public static readonly string[] TraitNames =
            { "Loyalty", "Ambition", "Piety", "Sociability", "Boldness", "Diligence", "Curiosity", "Temper" };

        public static readonly string[] QuirkNames =
        {
            "Tireless", "Long-lived", "Silver-tongued", "Iron-willed", "Visionary", "Godmade", "Famine-scarred",
            "Miracle-touched", "Plague survivor", "Bereaved", "Wanderer", "Convert", "Veteran", "Raided",
            "Dream witness",
        };

        /// <summary>The first five quirks are inborn (rare, can be inherited); the rest are learned from life.</summary>
        public const int InnateQuirks = 5;

        public static string Task(PersonTask task, Activity activity)
        {
            switch (activity)
            {
                case Activity.Gathering: return "gathering";
                case Activity.Returning: return "carrying a load home";
                case Activity.Resting: return "resting at the hearth";
                case Activity.Praying: return "praying";
                case Activity.Talking: return task == PersonTask.Visit ? "talking with strangers" : "talking at the hearth";
            }
            switch (task)
            {
                case PersonTask.Gather: return activity == Activity.Walking ? "going to work" : "idle";
                case PersonTask.Rest: return "going home to rest";
                case PersonTask.Pray: return "going to pray";
                case PersonTask.Talk: return "going to talk";
                case PersonTask.Visit: return "visiting a neighbouring tribe";
                case PersonTask.Explore: return activity == Activity.Walking ? "exploring" : "idle";
                case PersonTask.CheckDream: return "going to see if a dream was true";
                case PersonTask.FollowCreature: return "following a creature";
                default: return "idle";
            }
        }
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
        /// <summary>Mean faith of its people in its patron (unbelievers count 0).</summary>
        public byte MeanFaith;
        /// <summary>Percent of its people who still follow its patron.</summary>
        public byte LoyalPercent;
        /// <summary>How it pictures its god: 0 not yet, else (byte)DreamSymbol + 1.</summary>
        public byte Image;
        public DreamState Dream;
        public DreamSymbol DreamSymbol;
        public DreamMeaning DreamMeaning;
        public RaidState Raid;
        /// <summary>Food per person it wants banked.</summary>
        public byte Stores;
        /// <summary>The tribe it last raided, or <see cref="TheomachyNative.NoTribe"/>.</summary>
        public uint RaidTarget;
        public uint RaidTick;
        public uint RaidLoot;
        public ushort RaidRaiders;
        public ushort RaidDefenders;
        public ushort RaidRaidersLost;
        public ushort RaidDefendersLost;

        public bool HasImage => Image != 0;
        public DreamSymbol ImageSymbol => (DreamSymbol)(Image - 1);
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
        public const uint AbiVersion = 9;

        /// <summary>The god id of a person or tribe that believes in no god yet (the domain opening).</summary>
        public const uint NoGod = 255;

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

        /// <summary>What theo_sim_domain gives for a god with no domain yet.</summary>
        public const uint NoDomain = 0xFFFFFFFF;

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_domain_count();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_domain_info(uint id, out TheoDomain info);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_domain(IntPtr sim, byte player);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void theo_sim_cmd_choose_domain(IntPtr sim, byte player, byte domain);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void theo_sim_cmd_guide(IntPtr sim, byte player, uint person, int x, int y);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_species_count();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_species_info(uint id, out TheoSpecies info);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr theo_sim_create(ulong seed, uint width, uint height);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr theo_sim_create_match(ulong seed, uint width, uint height, uint aiGods);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr theo_sim_create_match_opening(ulong seed, uint width, uint height, uint aiGods, byte opening);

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
        public static extern void theo_sim_cmd_dream(IntPtr sim, byte player, uint person, int x, int y, byte symbol, byte meaning);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_believers(IntPtr sim, byte player);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint theo_sim_person_near(IntPtr sim, int x, int y, int radius);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern byte theo_sim_person(IntPtr sim, uint id, out TheoPerson person);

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
        public NativeSim(ulong seed, int width, int height, int aiGods = 0, bool domainOpening = false)
            : this(CheckAbi(() => TheomachyNative.theo_sim_create_match_opening(
                seed, (uint)width, (uint)height, (uint)Math.Max(0, aiGods), domainOpening ? (byte)1 : (byte)0)))
        {
        }

        /// <summary>"you", "no god" or "god N", for the HUD.</summary>
        public static string GodName(uint god) =>
            god == LocalPlayer ? "you" : god == TheomachyNative.NoGod ? "no god" : $"god {god}";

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

        /// <summary>
        /// Sends <paramref name="person"/> a dream of <paramref name="symbol"/> about
        /// (x, y). They may not believe it; if they do, some go to see. Costs 20 faith.
        /// </summary>
        public void Dream(uint person, int x, int y, DreamSymbol symbol, DreamMeaning meaning, byte player = LocalPlayer) =>
            TheomachyNative.theo_sim_cmd_dream(_handle, player, person, x, y, (byte)symbol, (byte)meaning);

        /// <summary>A god's creature domain, or <see cref="TheomachyNative.NoDomain"/> before it chooses.</summary>
        public uint Domain(byte player = LocalPlayer) => TheomachyNative.theo_sim_domain(_handle, player);

        /// <summary>Chooses the god's creature domain, once. The sim may refuse it.</summary>
        public void ChooseDomain(uint domain, byte player = LocalPlayer) =>
            TheomachyNative.theo_sim_cmd_choose_domain(_handle, player, (byte)domain);

        /// <summary>Sends a creature to lead a person to food at a place. They decide whether to follow.</summary>
        public void Guide(uint person, int x, int y, byte player = LocalPlayer) =>
            TheomachyNative.theo_sim_cmd_guide(_handle, player, person, x, y);

        /// <summary>People who believe in a god, wherever they live.</summary>
        public uint Believers(byte player = LocalPlayer) => TheomachyNative.theo_sim_believers(_handle, player);

        /// <summary>The id of the person nearest (x, y) within <paramref name="radius"/> tiles, or 0.</summary>
        public uint PersonNear(int x, int y, int radius = 1) =>
            TheomachyNative.theo_sim_person_near(_handle, x, y, radius);

        /// <summary>Everything about person <paramref name="id"/>; false once they have died.</summary>
        public bool TryGetPerson(uint id, out TheoPerson person) =>
            TheomachyNative.theo_sim_person(_handle, id, out person) != 0;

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
