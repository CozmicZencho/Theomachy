//! Species as data.
//!
//! Every villager belongs to a species, and what makes species different
//! (lifespan today; size, diet, terrain preferences and so on later) lives in
//! a trait table here, never in Unity. Unity only maps a species id to a
//! model, and can use a placeholder until real art exists, so new species can
//! be added and balanced long before they have models.

use crate::personality::Leaning;
use serde::{Deserialize, Serialize};

/// Which species a creature is. Values are part of the C ABI and saves, so
/// never renumber one; add new species at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SpeciesId(pub u8);

impl SpeciesId {
    pub const HUMAN: SpeciesId = SpeciesId(0);
    /// Scaled, long-lived and slow to breed, and they want more room.
    pub const SAURAN: SpeciesId = SpeciesId(1);

    /// This species' traits. Unknown ids fall back to the first species.
    pub fn traits(self) -> &'static SpeciesTraits {
        SPECIES.get(self.0 as usize).unwrap_or(&SPECIES[0])
    }
}

/// What sets a species apart. Integers only, like all sim data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeciesTraits {
    pub name: &'static str,
    /// Shortest natural lifespan in ticks; each creature gets a random extra.
    pub min_lifespan: u32,
    pub lifespan_spread: u32,
    /// Food a tribe spends to raise one child of this species.
    pub birth_food_cost: u32,
    /// People per 100 land tiles a region holds before this species counts
    /// it as crowded (the overpopulated modifier, 0.4.3).
    pub crowd_tolerance: u32,
    /// How this species leans in each personality trait, in
    /// [`Trait`](crate::Trait) order (loyalty, ambition, piety,
    /// sociability, boldness, diligence, curiosity, temper). Spreads are
    /// wide, so species overlap: a leaning is a tendency, not a rule.
    pub personality: [Leaning; 8],
}

const fn lean(mean: u8, spread: u8) -> Leaning {
    Leaning { mean, spread }
}

/// The trait table, indexed by [`SpeciesId`]. Changing a row changes the
/// rules, so it needs a `SIM_VERSION` bump.
pub const SPECIES: &[SpeciesTraits] = &[
    SpeciesTraits {
        name: "Human",
        min_lifespan: 6_000,
        lifespan_spread: 3_000,
        birth_food_cost: 15,
        crowd_tolerance: 20,
        // Restless and talkative: sociable, curious, ambitious; loyalty
        // and faith vary widely.
        personality: [
            lean(50, 45),
            lean(58, 45),
            lean(50, 45),
            lean(62, 45),
            lean(52, 45),
            lean(50, 45),
            lean(60, 45),
            lean(45, 45),
        ],
    },
    SpeciesTraits {
        name: "Sauran",
        min_lifespan: 7_500,
        lifespan_spread: 4_000,
        birth_food_cost: 20,
        crowd_tolerance: 15,
        // Patient and clannish: loyal, devout, diligent, less given to
        // talk or to strangers' ideas, slow to anger but not meek.
        personality: [
            lean(66, 37),
            lean(45, 37),
            lean(62, 37),
            lean(38, 37),
            lean(48, 42),
            lean(62, 37),
            lean(40, 37),
            lean(48, 42),
        ],
    },
];
