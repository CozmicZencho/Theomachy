//! Species as data: biology only (`docs/SPECIES.md`).
//!
//! Every villager belongs to a species, and what makes species different
//! lives in a trait table here, never in Unity. Unity only maps a species id
//! to a model, and can use a placeholder until real art exists, so new
//! species can be added and balanced long before they have models.
//!
//! A row describes a body, never a culture: how long its people live, how
//! fast they grow up and breed, how much they eat, how far they walk and see,
//! how much they carry. Temperament, faith and skill belong to tribes and
//! people. Percent fields are against a middling reference body (100), and
//! every one is an integer, like all sim data. There are no Humans: every
//! species is our own fantasy people.

use serde::{Deserialize, Serialize};

/// Which species a creature is. Values are part of the C ABI and saves, so
/// never renumber one once 1.0 ships; add new species at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SpeciesId(pub u8);

impl SpeciesId {
    /// Big and strong: carry and quarry well, shrug off sickness, eat the
    /// most and fit fewer to a house.
    pub const GORATHI: SpeciesId = SpeciesId(0);
    /// Cold-blooded: eat little and outlast hunger, long-lived, but slow to
    /// breed and grow up, and they want more room.
    pub const SAURAN: SpeciesId = SpeciesId(1);
    /// Small, green and short-lived: grow up fast, breed fast and cheaply,
    /// pack in tight, but frail and weak.
    pub const GRIVVEN: SpeciesId = SpeciesId(2);
    /// The Grivven's taller, orange kin from the same family tree: sturdier,
    /// longer-lived and slower to breed.
    pub const VARKATHI: SpeciesId = SpeciesId(3);
    /// Bearfolk: huge appetite but long hunger endurance, strong foragers
    /// and carriers, slow to breed, and they want room.
    pub const URSARI: SpeciesId = SpeciesId(4);
    /// Sylvan and very long-lived, skilled foragers, but very slow to grow
    /// up and breed.
    pub const AELVARI: SpeciesId = SpeciesId(5);
    /// Amphibious: fast breeders and the best foragers, but frail, slow on
    /// land and poor at stone.
    pub const MIRETHI: SpeciesId = SpeciesId(6);

    /// This species' traits. Unknown ids fall back to the first species.
    pub fn traits(self) -> &'static SpeciesTraits {
        SPECIES.get(self.0 as usize).unwrap_or(&SPECIES[0])
    }
}

/// What sets a species apart, grouped by kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeciesTraits {
    pub name: &'static str,
    /// Placeholder colour (0xRRGGBB) for Unity until the species has art.
    /// Presentation only: the sim never reads it.
    pub tint: u32,
    pub life: Life,
    pub body: Body,
    pub work: Work,
    pub senses: Senses,
    pub land: Land,
}

/// Life and reproduction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Life {
    /// Shortest natural lifespan in ticks; each creature gets a random extra
    /// of up to `lifespan_spread`.
    pub min_lifespan: u32,
    pub lifespan_spread: u32,
    /// Age in ticks from which a person can be a parent.
    pub adult_age: u32,
    /// Food a tribe spends to raise one child of this species.
    pub birth_food_cost: u32,
    /// Percent chance that a growth check with food and room to spare
    /// brings a birth. Above 100, the rest is the chance of twins.
    pub fertility: u32,
}

/// The body: appetite, endurance, size and speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Body {
    /// Hunger gained per tick, percent. Lower is better.
    pub metabolism: u32,
    /// How much hunger a person survives before starving, percent of
    /// [`crate::STARVE_AT_HUNGER`].
    pub starve_at: u32,
    /// Fatigue gained from work and walking, percent. Lower is better.
    pub fatigue: u32,
    /// Load carried per trip, percent of [`crate::CARRY_CAPACITY`].
    pub carry: u32,
    /// People a house adds room for.
    pub per_house: u32,
    /// Walking speed, percent: a step takes [`crate::STEP_COST`] progress.
    pub speed: u32,
    /// Resistance to crowding sickness, percent: the odds against falling
    /// sick are this percent of [`crate::SICKNESS_ODDS`].
    pub sickness_resist: u32,
    /// People per 100 land tiles a region holds before this species counts
    /// it as crowded (the overpopulated modifier, 0.4.3).
    pub crowd_tolerance: u32,
}

/// Work: how quickly hands gather each resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    /// Gathering speed for food, wood and stone (indexed by
    /// [`crate::Resource`]), percent.
    pub gather: [u32; 3],
}

/// The senses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Senses {
    /// How far (in tiles) a person wanders and looks when exploring.
    pub sight: u32,
}

/// Land: what a tribe looks for when it picks a region to settle. A coarse
/// stand-in until climate and biomes (0.8); a preference, never a ban.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Land {
    /// Weight, percent, of each kind of land tile when a tribe scores a
    /// region: open land (any land tile), forest, hills and berry bushes.
    pub affinity: [u32; 4],
}

/// Indexes into [`Land::affinity`].
pub const OPEN_LAND: usize = 0;
pub const FOREST: usize = 1;
pub const HILLS: usize = 2;
pub const BERRIES: usize = 3;

impl SpeciesTraits {
    /// Every number in the row that is better or worse, each oriented so
    /// that higher is better for the species, in a fixed order. The Pareto
    /// test compares rows with it. Land affinity is a taste, not an
    /// advantage, so it is left out here (the fingerprint hashes it too).
    pub fn columns(&self) -> [i64; 17] {
        let (l, b, w, s) = (&self.life, &self.body, &self.work, &self.senses);
        [
            l.min_lifespan as i64,
            l.lifespan_spread as i64,
            -(l.adult_age as i64),
            -(l.birth_food_cost as i64),
            l.fertility as i64,
            -(b.metabolism as i64),
            b.starve_at as i64,
            -(b.fatigue as i64),
            b.carry as i64,
            b.per_house as i64,
            b.speed as i64,
            b.sickness_resist as i64,
            b.crowd_tolerance as i64,
            s.sight as i64,
            w.gather[0] as i64,
            w.gather[1] as i64,
            w.gather[2] as i64,
        ]
    }
}

/// The trait table, indexed by [`SpeciesId`]. Changing a row changes the
/// rules: bump `SIM_VERSION`, re-record the golden replay and update
/// [`SPECIES_FINGERPRINT`]. Percents are against a middling reference body
/// (100); no species is the reference.
pub const SPECIES: &[SpeciesTraits] = &[
    SpeciesTraits {
        name: "Gorathi",
        tint: 0x5E7A3A,
        life: Life {
            min_lifespan: 5_000,
            lifespan_spread: 2_500,
            adult_age: 750,
            birth_food_cost: 18,
            fertility: 110,
        },
        body: Body {
            metabolism: 125,
            starve_at: 100,
            fatigue: 95,
            carry: 150,
            per_house: 3,
            speed: 100,
            sickness_resist: 120,
            crowd_tolerance: 22,
        },
        work: Work { gather: [95, 115, 120] },
        senses: Senses { sight: 7 },
        land: Land { affinity: [120, 90, 120, 90] },
    },
    SpeciesTraits {
        name: "Sauran",
        tint: 0x3FA58C,
        life: Life {
            min_lifespan: 7_500,
            lifespan_spread: 4_000,
            adult_age: 1_100,
            birth_food_cost: 20,
            fertility: 90,
        },
        body: Body {
            metabolism: 75,
            starve_at: 140,
            fatigue: 105,
            carry: 110,
            per_house: 4,
            speed: 90,
            sickness_resist: 110,
            crowd_tolerance: 15,
        },
        work: Work { gather: [110, 90, 100] },
        senses: Senses { sight: 8 },
        land: Land { affinity: [100, 100, 80, 120] },
    },
    SpeciesTraits {
        name: "Grivven",
        tint: 0x8BC34A,
        life: Life {
            min_lifespan: 3_500,
            lifespan_spread: 1_500,
            adult_age: 450,
            birth_food_cost: 8,
            fertility: 140,
        },
        body: Body {
            metabolism: 80,
            starve_at: 75,
            fatigue: 110,
            carry: 70,
            per_house: 6,
            speed: 105,
            sickness_resist: 80,
            crowd_tolerance: 30,
        },
        work: Work { gather: [100, 85, 90] },
        senses: Senses { sight: 9 },
        land: Land { affinity: [100, 120, 100, 100] },
    },
    SpeciesTraits {
        name: "Varkathi",
        tint: 0xE07B28,
        life: Life {
            min_lifespan: 5_500,
            lifespan_spread: 2_500,
            adult_age: 800,
            birth_food_cost: 16,
            fertility: 100,
        },
        body: Body {
            metabolism: 110,
            starve_at: 100,
            fatigue: 90,
            carry: 120,
            per_house: 4,
            speed: 100,
            sickness_resist: 105,
            crowd_tolerance: 20,
        },
        work: Work { gather: [100, 105, 110] },
        senses: Senses { sight: 8 },
        land: Land { affinity: [110, 100, 110, 90] },
    },
    SpeciesTraits {
        name: "Ursari",
        tint: 0x8B5A2B,
        life: Life {
            min_lifespan: 7_000,
            lifespan_spread: 3_000,
            adult_age: 1_200,
            birth_food_cost: 22,
            fertility: 80,
        },
        body: Body {
            metabolism: 130,
            starve_at: 150,
            fatigue: 90,
            carry: 140,
            per_house: 3,
            speed: 95,
            sickness_resist: 115,
            crowd_tolerance: 14,
        },
        work: Work { gather: [125, 110, 90] },
        senses: Senses { sight: 8 },
        land: Land { affinity: [80, 130, 100, 120] },
    },
    SpeciesTraits {
        name: "Aelvari",
        tint: 0xC9D8E8,
        life: Life {
            min_lifespan: 14_000,
            lifespan_spread: 6_000,
            adult_age: 2_400,
            birth_food_cost: 30,
            fertility: 60,
        },
        body: Body {
            metabolism: 85,
            starve_at: 110,
            fatigue: 100,
            carry: 85,
            per_house: 4,
            speed: 110,
            sickness_resist: 90,
            crowd_tolerance: 12,
        },
        work: Work { gather: [120, 110, 75] },
        senses: Senses { sight: 10 },
        land: Land { affinity: [90, 140, 70, 110] },
    },
    SpeciesTraits {
        name: "Mirethi",
        tint: 0x4AA3D9,
        life: Life {
            min_lifespan: 5_000,
            lifespan_spread: 2_500,
            adult_age: 750,
            birth_food_cost: 12,
            fertility: 125,
        },
        body: Body {
            metabolism: 100,
            starve_at: 90,
            fatigue: 110,
            carry: 90,
            per_house: 4,
            speed: 85,
            sickness_resist: 85,
            crowd_tolerance: 20,
        },
        work: Work { gather: [130, 85, 70] },
        senses: Senses { sight: 8 },
        land: Land { affinity: [110, 90, 60, 130] },
    },
];

/// A hash of every row of [`SPECIES`]. The fingerprint test fails when a row
/// changes, as a reminder to bump `SIM_VERSION` and re-record the golden
/// replay; then set this to the value the test prints.
pub const SPECIES_FINGERPRINT: u64 = 0x93c0_1c34_8031_61d0;

/// FNV-1a over the name and [`SpeciesTraits::columns`] of every row.
pub fn table_fingerprint() -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: u8| {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for row in SPECIES {
        row.name.bytes().for_each(&mut eat);
        eat(0);
        for c in row.columns() {
            c.to_le_bytes().into_iter().for_each(&mut eat);
        }
        for a in row.land.affinity {
            a.to_le_bytes().into_iter().for_each(&mut eat);
        }
    }
    h
}

/// `amount` scaled by `percent`, multiplied in `u64` and truncated once.
pub fn pct(amount: u32, percent: u32) -> u32 {
    (amount as u64 * percent as u64 / 100) as u32
}

/// Whole units of something gained at `percent` per beat, spread exactly
/// over consecutive beats with no stored remainder: over any 100 beats in a
/// row the total is exactly `percent`.
pub fn per_beat(percent: u32, beat: u64) -> u32 {
    let p = percent as u64;
    let b = beat % 100;
    (p * (b + 1) / 100 - p * b / 100) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_species_dominates_another() {
        // The Pareto test: for every pair, each is strictly worse than the
        // other in at least one column.
        for (i, a) in SPECIES.iter().enumerate() {
            for (j, b) in SPECIES.iter().enumerate() {
                if i == j {
                    continue;
                }
                let worse = a.columns().iter().zip(b.columns()).any(|(x, y)| *x < y);
                assert!(worse, "{} is nowhere worse than {}", a.name, b.name);
            }
        }
    }

    #[test]
    fn table_fingerprint_matches() {
        assert_eq!(
            table_fingerprint(),
            SPECIES_FINGERPRINT,
            "the species table changed: bump SIM_VERSION, re-record the golden replay, \
             and set SPECIES_FINGERPRINT to {:#x}",
            table_fingerprint()
        );
    }

    #[test]
    fn per_beat_is_exact_over_a_hundred_beats() {
        for percent in [0, 1, 75, 90, 100, 105, 135, 250] {
            for start in [0u64, 37, 99, 12_345] {
                let sum: u32 = (start..start + 100).map(|b| per_beat(percent, b)).sum();
                assert_eq!(sum, percent);
            }
        }
    }

    #[test]
    fn names_are_unique_and_values_sane() {
        for (i, a) in SPECIES.iter().enumerate() {
            assert!(SPECIES[..i].iter().all(|b| b.name != a.name));
            assert!(a.life.adult_age < a.life.min_lifespan);
            assert!(a.body.speed > 0 && a.body.per_house > 0 && a.senses.sight > 0);
            assert!(a.work.gather.iter().all(|&g| g > 0));
        }
    }
}
