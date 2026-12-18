//! Personalities: what each person is like, and how they came to be so.
//!
//! Every person has eight integer [`Trait`]s from 0 to 100 and a set of
//! [`Quirk`]s. A personality comes from three places:
//!
//! - **Inherited.** A child's traits are the mean of its two parents',
//!   pulled a little toward its tribe's culture, plus a random mutation.
//!   Each of a parent's innate quirks passes on with some chance.
//! - **Innate and rare.** Now and then a child is born with a quirk neither
//!   parent had (tireless, long-lived, silver-tongued...).
//! - **Learned.** Life leaves marks: famine, sickness, a miracle, the loss
//!   of a parent, a journey to new land. Each gives a learned quirk and
//!   nudges traits, so the same person can change over a lifetime. Only
//!   the inborn `nature` passes to children, never the scars.
//!
//! Leanings come from culture, never from species: species are biology
//! only (docs/SPECIES.md). Each tribe rolls its own [`Culture`] when it is
//! founded, so two Sauran tribes can turn out zealous and skeptical, and a
//! tribe that breaks away takes its parent's culture and drifts from it.
//!
//! Named characters such as "traitorous" or "opportunist" are not stored:
//! they are read from the trait mix by [`Personality::archetype`]. What a
//! person does is decided from the traits themselves, never the name.
//!
//! Integers only, and every roll uses the world `Rng`.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// Lowest and highest value of a trait.
pub const TRAIT_MAX: u8 = 100;
/// How many traits a person has.
pub const TRAIT_COUNT: usize = 8;
/// A child's traits move this many percent of the way from its parents'
/// mean toward its tribe's culture.
pub const CULTURE_PULL_PERCENT: i32 = 20;
/// Largest mutation of an inherited trait, each way (the sum of two rolls,
/// so small changes are likelier than big ones).
pub const MUTATION: i32 = 28;
/// Chance (in this many births, 1) that a child is born with a rare innate
/// quirk that neither parent had.
pub const RARE_QUIRK_ODDS: u32 = 40;
/// Chance, in percent, that each of a parent's innate quirks passes on.
pub const QUIRK_INHERIT_PERCENT: u32 = 35;

/// One side of a person's character. Values index [`Personality::traits`]
/// and are part of the C ABI and saves: never renumber; add at the end.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Trait {
    /// Faithful to their tribe and god. Low loyalty turns coats.
    Loyalty = 0,
    /// Wants more: land, food, standing. Drives raids and opportunism.
    Ambition = 1,
    /// Prays, heeds signs, believes.
    Piety = 2,
    /// Seeks company and talks: spreads news and beliefs.
    Sociability = 3,
    /// Faces danger: settles far, fights, checks strange signs.
    Boldness = 4,
    /// Works hard and fast.
    Diligence = 5,
    /// Listens to strangers, tries new things and new gods.
    Curiosity = 6,
    /// Quick to anger: quarrels, resents, raids.
    Temper = 7,
}

impl Trait {
    pub const ALL: [Trait; TRAIT_COUNT] = [
        Trait::Loyalty,
        Trait::Ambition,
        Trait::Piety,
        Trait::Sociability,
        Trait::Boldness,
        Trait::Diligence,
        Trait::Curiosity,
        Trait::Temper,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Trait::Loyalty => "Loyalty",
            Trait::Ambition => "Ambition",
            Trait::Piety => "Piety",
            Trait::Sociability => "Sociability",
            Trait::Boldness => "Boldness",
            Trait::Diligence => "Diligence",
            Trait::Curiosity => "Curiosity",
            Trait::Temper => "Temper",
        }
    }
}

/// Where a quirk comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuirkKind {
    /// Born with it, rarely; can pass to children.
    Innate,
    /// Gained from something that happened to them; never inherited.
    Learned,
}

/// A rare or acquired mark on a person. Values are bit positions in
/// [`Personality::quirks`] and part of the C ABI and saves: never renumber;
/// add at the end.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Quirk {
    /// Innate. Works a third faster.
    Tireless = 0,
    /// Innate. Lives a quarter longer.
    LongLived = 1,
    /// Innate. Twice as persuasive when sharing beliefs.
    SilverTongued = 2,
    /// Innate. Their faith is hard to shake, for good or ill.
    IronWilled = 3,
    /// Innate. Dreams vividly; signs and dreams take hold in them easily.
    Visionary = 4,
    /// Learned. Made by a god's own hand (divine creation), not born.
    Godmade = 5,
    /// Learned. Went hungry to the edge of starving. Hoards food, trusts
    /// their god less.
    FamineScarred = 6,
    /// Learned. Saw a miracle with their own eyes.
    MiracleTouched = 7,
    /// Learned. Lived through sickness in a packed settlement; wants room.
    PlagueSurvivor = 8,
    /// Learned. Lost a parent.
    Bereaved = 9,
    /// Learned. Left home to found a new settlement.
    Wanderer = 10,
    /// Learned. Turned from their god to another.
    Convert = 11,
    /// Learned. Went raiding.
    Veteran = 12,
    /// Learned. Their home was raided.
    Raided = 13,
    /// Learned. Saw a god's dream come true.
    DreamWitness = 14,
}

impl Quirk {
    pub const ALL: [Quirk; 15] = [
        Quirk::Tireless,
        Quirk::LongLived,
        Quirk::SilverTongued,
        Quirk::IronWilled,
        Quirk::Visionary,
        Quirk::Godmade,
        Quirk::FamineScarred,
        Quirk::MiracleTouched,
        Quirk::PlagueSurvivor,
        Quirk::Bereaved,
        Quirk::Wanderer,
        Quirk::Convert,
        Quirk::Veteran,
        Quirk::Raided,
        Quirk::DreamWitness,
    ];

    /// The innate quirks, which a child can be born with.
    pub const INNATE: [Quirk; 5] =
        [Quirk::Tireless, Quirk::LongLived, Quirk::SilverTongued, Quirk::IronWilled, Quirk::Visionary];

    pub fn bit(self) -> u32 {
        1u32 << self as u32
    }

    pub fn kind(self) -> QuirkKind {
        if Quirk::INNATE.contains(&self) {
            QuirkKind::Innate
        } else {
            QuirkKind::Learned
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Quirk::Tireless => "Tireless",
            Quirk::LongLived => "Long-lived",
            Quirk::SilverTongued => "Silver-tongued",
            Quirk::IronWilled => "Iron-willed",
            Quirk::Visionary => "Visionary",
            Quirk::Godmade => "Godmade",
            Quirk::FamineScarred => "Famine-scarred",
            Quirk::MiracleTouched => "Miracle-touched",
            Quirk::PlagueSurvivor => "Plague survivor",
            Quirk::Bereaved => "Bereaved",
            Quirk::Wanderer => "Wanderer",
            Quirk::Convert => "Convert",
            Quirk::Veteran => "Veteran",
            Quirk::Raided => "Raided",
            Quirk::DreamWitness => "Dream witness",
        }
    }

    /// How the experience behind a learned quirk shifts traits, in trait
    /// order. Innate quirks shift nothing (they act directly).
    pub fn trait_shift(self) -> [i8; TRAIT_COUNT] {
        //   loy  amb  pie  soc  bol  dil  cur  tem
        match self {
            Quirk::Godmade => [10, 0, 15, 0, 0, 0, 0, 0],
            Quirk::FamineScarred => [-8, 5, -8, 0, 0, 5, 0, 8],
            Quirk::MiracleTouched => [5, 0, 15, 0, 0, 0, 5, 0],
            Quirk::PlagueSurvivor => [0, 0, 0, -5, 5, 0, 5, 0],
            Quirk::Bereaved => [0, 0, 3, -4, 0, 0, 0, 4],
            Quirk::Wanderer => [0, 5, 0, 0, 5, 0, 8, 0],
            Quirk::Convert => [-5, 0, 0, 0, 0, 0, 5, 0],
            Quirk::Veteran => [0, 5, 0, 0, 6, 0, 0, 6],
            Quirk::Raided => [6, 0, 0, 0, 0, 0, -3, 8],
            Quirk::DreamWitness => [0, 0, 10, 0, 0, 0, 8, 0],
            _ => [0; TRAIT_COUNT],
        }
    }
}

/// A named character read from a trait mix. Not stored and never used by
/// the rules: it is a label for people (and the UI) to read.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Archetype {
    Ordinary = 0,
    /// Disloyal and ambitious: will betray tribe or god for gain.
    Traitorous = 1,
    /// Ambitious and of shallow loyalty: goes where the winds favour.
    Opportunist = 2,
    /// Devout and loyal to the bone.
    Zealot = 3,
    /// Angry and fearless: first into a fight.
    Firebrand = 4,
    /// Devout and curious: sees meaning in everything.
    Mystic = 5,
    /// Talks to everyone about everything.
    Gossip = 6,
    /// Keeps to themselves.
    Loner = 7,
    /// Works from dawn to dusk.
    Toiler = 8,
    /// Shies from every danger.
    Timid = 9,
    /// Loyal and steady, the backbone of a tribe.
    Steadfast = 10,
    /// Curious and bold: always looking past the next hill.
    Seeker = 11,
    /// Doubts the gods.
    Skeptic = 12,
}

impl Archetype {
    pub fn name(self) -> &'static str {
        match self {
            Archetype::Ordinary => "Ordinary",
            Archetype::Traitorous => "Traitorous",
            Archetype::Opportunist => "Opportunist",
            Archetype::Zealot => "Zealot",
            Archetype::Firebrand => "Firebrand",
            Archetype::Mystic => "Mystic",
            Archetype::Gossip => "Gossip",
            Archetype::Loner => "Loner",
            Archetype::Toiler => "Toiler",
            Archetype::Timid => "Timid",
            Archetype::Steadfast => "Steadfast",
            Archetype::Seeker => "Seeker",
            Archetype::Skeptic => "Skeptic",
        }
    }
}

/// How a culture leans in one trait: people are rolled around `mean`, up
/// to `spread` either way (the sum of two rolls, so most land near it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leaning {
    pub mean: u8,
    pub spread: u8,
}

/// A new tribe's leaning in each trait is 50 moved up to this far either way.
pub const CULTURE_OFFSET: i32 = 15;
/// How widely people of one culture vary around its leaning.
pub const CULTURE_SPREAD: u8 = 42;
/// How far each leaning moves, either way, when a settlement breaks away
/// and starts a tribe of its own.
pub const CULTURE_DRIFT: i32 = 6;

/// A tribe's culture: how its people lean in each trait, in [`Trait`]
/// order. Spreads are wide, so cultures overlap: a leaning is a tendency,
/// not a rule.
pub type Culture = [Leaning; TRAIT_COUNT];

/// A culture for a tribe founded from nothing: every trait 50, shifted at
/// random by up to [`CULTURE_OFFSET`].
pub fn roll_culture(rng: &mut Rng) -> Culture {
    let mut c = [Leaning::default(); TRAIT_COUNT];
    for l in &mut c {
        l.mean = clamp_trait(50 + bell(rng, CULTURE_OFFSET));
        l.spread = CULTURE_SPREAD;
    }
    c
}

/// The culture of a tribe that broke away from one with `parent`: the same
/// leanings, each drifted a little.
pub fn drift_culture(parent: &Culture, rng: &mut Rng) -> Culture {
    let mut c = *parent;
    for l in &mut c {
        l.mean = clamp_trait(l.mean as i32 + bell(rng, CULTURE_DRIFT));
    }
    c
}

/// What a person is like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Personality {
    /// What they are like now, indexed by [`Trait`], each
    /// 0..=[`TRAIT_MAX`]: their nature, shifted by what they lived through.
    /// Every rule reads these.
    pub traits: [u8; TRAIT_COUNT],
    /// What they were born with. Children inherit their parents' nature,
    /// not their scars, so a tribe's hard times shape the living without
    /// ratcheting every generation further.
    pub nature: [u8; TRAIT_COUNT],
    /// One bit per [`Quirk`].
    pub quirks: u32,
}

impl Personality {
    pub fn get(&self, t: Trait) -> u32 {
        self.traits[t as usize] as u32
    }

    pub fn has(&self, q: Quirk) -> bool {
        self.quirks & q.bit() != 0
    }

    /// Shifts one trait by `delta`, kept within 0..=100.
    pub fn nudge(&mut self, t: Trait, delta: i32) {
        let v = &mut self.traits[t as usize];
        *v = (*v as i32 + delta).clamp(0, TRAIT_MAX as i32) as u8;
    }

    /// Gives a learned quirk and applies its trait shifts, once: a second
    /// famine doesn't scar the same way twice. Returns whether it was new.
    pub fn learn(&mut self, q: Quirk) -> bool {
        if self.has(q) {
            return false;
        }
        self.quirks |= q.bit();
        for (t, d) in Trait::ALL.into_iter().zip(q.trait_shift()) {
            self.nudge(t, d as i32);
        }
        true
    }

    /// The quirks this person has, in quirk order.
    pub fn quirk_list(&self) -> impl Iterator<Item = Quirk> + '_ {
        Quirk::ALL.into_iter().filter(|q| self.has(*q))
    }

    /// A personality for someone with no parents in the world (a founder
    /// or a god's creation): each trait rolled around its tribe's culture.
    pub fn roll(culture: &Culture, rng: &mut Rng) -> Personality {
        let leaning = culture;
        let mut p = Personality::default();
        for (i, l) in leaning.iter().enumerate() {
            p.nature[i] = clamp_trait(l.mean as i32 + bell(rng, l.spread as i32));
        }
        p.traits = p.nature;
        if rng.chance(1, RARE_QUIRK_ODDS) {
            p.quirks |= Quirk::INNATE[rng.below(Quirk::INNATE.len() as u32) as usize].bit();
        }
        p
    }

    /// A child's personality: the mean of its parents, pulled toward its
    /// tribe's culture, plus mutation. Innate quirks pass on by chance,
    /// and now and then a new one appears.
    pub fn inherit(a: &Personality, b: &Personality, culture: &Culture, rng: &mut Rng) -> Personality {
        let leaning = culture;
        let mut p = Personality::default();
        for (i, l) in leaning.iter().enumerate() {
            let mean = (a.nature[i] as i32 + b.nature[i] as i32) / 2;
            let pulled = mean + (l.mean as i32 - mean) * CULTURE_PULL_PERCENT / 100;
            p.nature[i] = clamp_trait(pulled + bell(rng, MUTATION));
        }
        p.traits = p.nature;
        for q in Quirk::INNATE {
            let carriers = a.has(q) as u32 + b.has(q) as u32;
            if carriers > 0 && rng.chance(QUIRK_INHERIT_PERCENT * carriers, 100) {
                p.quirks |= q.bit();
            }
        }
        if rng.chance(1, RARE_QUIRK_ODDS) {
            p.quirks |= Quirk::INNATE[rng.below(Quirk::INNATE.len() as u32) as usize].bit();
        }
        p
    }

    /// The named character this trait mix reads as. The first rule that
    /// fits wins, so the most striking traits name a person first.
    pub fn archetype(&self) -> Archetype {
        let t = |x: Trait| self.get(x);
        use Trait::*;
        if t(Loyalty) < 25 && t(Ambition) >= 65 {
            Archetype::Traitorous
        } else if t(Piety) >= 75 && t(Loyalty) >= 60 {
            Archetype::Zealot
        } else if t(Temper) >= 70 && t(Boldness) >= 60 {
            Archetype::Firebrand
        } else if t(Ambition) >= 65 && t(Loyalty) < 50 {
            Archetype::Opportunist
        } else if t(Piety) >= 65 && t(Curiosity) >= 65 {
            Archetype::Mystic
        } else if t(Piety) < 20 {
            Archetype::Skeptic
        } else if t(Sociability) >= 75 {
            Archetype::Gossip
        } else if t(Sociability) < 20 {
            Archetype::Loner
        } else if t(Diligence) >= 75 {
            Archetype::Toiler
        } else if t(Boldness) < 20 {
            Archetype::Timid
        } else if t(Curiosity) >= 70 && t(Boldness) >= 55 {
            Archetype::Seeker
        } else if t(Loyalty) >= 75 {
            Archetype::Steadfast
        } else {
            Archetype::Ordinary
        }
    }
}

/// A roll in `-spread..=spread`, as the sum of two uniform rolls so values
/// near 0 are likelier (a triangle, the integer stand-in for a bell).
fn bell(rng: &mut Rng, spread: i32) -> i32 {
    if spread <= 0 {
        return 0;
    }
    let half = spread as u32;
    let a = rng.below(half + 1) as i32;
    let b = rng.below(half + 1) as i32;
    a + b - spread
}

fn clamp_trait(v: i32) -> u8 {
    v.clamp(0, TRAIT_MAX as i32) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn culture(loyalty: u8, sociability: u8) -> Culture {
        let mut c = [Leaning { mean: 50, spread: CULTURE_SPREAD }; TRAIT_COUNT];
        c[Trait::Loyalty as usize].mean = loyalty;
        c[Trait::Sociability as usize].mean = sociability;
        c
    }

    fn mean_of(c: &Culture, t: Trait, n: u32) -> u32 {
        let mut rng = Rng::new(9);
        (0..n).map(|_| Personality::roll(c, &mut rng).get(t)).sum::<u32>() / n
    }

    #[test]
    fn cultures_lean_but_overlap() {
        // A loyal, reserved culture and a fickle, talkative one differ on
        // average...
        let (clannish, open) = (culture(65, 38), culture(40, 62));
        let n = 2_000;
        assert!(mean_of(&clannish, Trait::Loyalty, n) > mean_of(&open, Trait::Loyalty, n));
        assert!(mean_of(&open, Trait::Sociability, n) > mean_of(&clannish, Trait::Sociability, n));
        // ...but the ranges overlap.
        let mut rng = Rng::new(3);
        let a: Vec<u32> = (0..500).map(|_| Personality::roll(&open, &mut rng).get(Trait::Loyalty)).collect();
        let b: Vec<u32> =
            (0..500).map(|_| Personality::roll(&clannish, &mut rng).get(Trait::Loyalty)).collect();
        assert!(a.iter().max() > b.iter().min());
    }

    #[test]
    fn tribes_roll_their_own_cultures_and_breakaways_drift() {
        let mut rng = Rng::new(11);
        let cultures: Vec<Culture> = (0..20).map(|_| roll_culture(&mut rng)).collect();
        for c in &cultures {
            for l in c {
                assert!((35..=65).contains(&l.mean), "{}", l.mean);
            }
        }
        assert!(cultures.windows(2).any(|w| w[0] != w[1]), "every tribe rolled the same culture");
        let child = drift_culture(&cultures[0], &mut rng);
        for (a, b) in cultures[0].iter().zip(child) {
            assert!((a.mean as i32 - b.mean as i32).abs() <= CULTURE_DRIFT);
            assert_eq!(a.spread, b.spread);
        }
    }

    #[test]
    fn children_take_after_their_parents() {
        let mut rng = Rng::new(1);
        let mut bold = Personality::roll(&culture(50, 50), &mut rng);
        bold.nature = [90; TRAIT_COUNT];
        let mut meek = bold;
        meek.nature = [10; TRAIT_COUNT];
        for _ in 0..200 {
            let high = Personality::inherit(&bold, &bold, &culture(50, 50), &mut rng);
            let low = Personality::inherit(&meek, &meek, &culture(50, 50), &mut rng);
            for i in 0..TRAIT_COUNT {
                assert!(high.traits[i] > low.traits[i], "a child of bold parents came out meeker");
            }
        }
    }

    #[test]
    fn innate_quirks_run_in_families_and_learned_ones_do_not() {
        let mut rng = Rng::new(5);
        let mut parent = Personality::roll(&culture(50, 50), &mut rng);
        parent.quirks = Quirk::LongLived.bit() | Quirk::FamineScarred.bit();
        let n = 1_000;
        let mut long_lived = 0;
        for _ in 0..n {
            let child = Personality::inherit(&parent, &parent, &culture(50, 50), &mut rng);
            long_lived += child.has(Quirk::LongLived) as u32;
            assert!(!child.has(Quirk::FamineScarred));
        }
        // Two carriers: about 70%. Nobody else: about 2.5% (1 in 40 times 1/5).
        assert!((600..800).contains(&long_lived), "{long_lived} of {n}");
    }

    #[test]
    fn learning_shifts_traits_once() {
        let mut p = Personality { traits: [50; TRAIT_COUNT], nature: [50; TRAIT_COUNT], quirks: 0 };
        assert!(p.learn(Quirk::FamineScarred));
        assert_eq!(p.get(Trait::Loyalty), 42);
        assert_eq!(p.get(Trait::Temper), 58);
        assert!(!p.learn(Quirk::FamineScarred));
        assert_eq!(p.get(Trait::Loyalty), 42);
        assert_eq!(p.nature[Trait::Loyalty as usize], 50, "scars are not nature");
        p.nudge(Trait::Piety, -1_000);
        assert_eq!(p.get(Trait::Piety), 0);
    }

    #[test]
    fn archetypes_read_from_trait_mixes() {
        let mut p = Personality { traits: [50; TRAIT_COUNT], ..Default::default() };
        assert_eq!(p.archetype(), Archetype::Ordinary);
        p.traits[Trait::Loyalty as usize] = 10;
        p.traits[Trait::Ambition as usize] = 80;
        assert_eq!(p.archetype(), Archetype::Traitorous);
        p.traits[Trait::Loyalty as usize] = 40;
        assert_eq!(p.archetype(), Archetype::Opportunist);
        let zealot = Personality { traits: [80, 50, 90, 50, 50, 50, 50, 50], ..Default::default() };
        assert_eq!(zealot.archetype(), Archetype::Zealot);
    }
}
