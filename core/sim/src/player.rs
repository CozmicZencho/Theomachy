//! Gods as data.
//!
//! Every god in a match is a [`Player`], human or AI, identified by a
//! [`PlayerId`]. Anything a god owns records its owner `PlayerId`, and anything
//! a god does arrives as an [`Input`](crate::Input) stamped with that id, so a
//! single-player game is just a match with one human in it.

use crate::SpeciesId;
use serde::{Deserialize, Serialize};

/// Most gods in one match.
pub const MAX_PLAYERS: usize = 32;

/// A god's seat in the match, `0..MAX_PLAYERS`. Player 0 is the host, and in
/// single-player the human.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PlayerId(pub u8);

impl PlayerId {
    /// No god: the god of people who believe in none yet, and the patron of
    /// a tribe that follows none (the domain opening, 0.6.4). Never a seat.
    pub const NONE: PlayerId = PlayerId(u8::MAX);

    /// A real god's seat, not [`PlayerId::NONE`].
    pub fn is_god(self) -> bool {
        self != PlayerId::NONE
    }
}

/// A pantheon: gods of one mythology allied together. Alliances are not in
/// the rules yet, so every player's pantheon is `None`; the slot exists so
/// adding them later is a rules change, not a data-model rewrite.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PantheonId(pub u8);

/// Who chooses a god's commands. Values are part of the C ABI.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerKind {
    #[default]
    Human = 0,
    /// Commands come from code inside the sim (not written yet).
    Ai = 1,
}

/// One god's seat at match setup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerSetup {
    pub kind: PlayerKind,
    /// The species of this god's starting tribe; `None` takes the species
    /// in turn by seat (seat `i` gets species `i % SPECIES.len()`).
    pub species: Option<SpeciesId>,
}

/// Per-god state. Faith, powers and knowledge will live here as they arrive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub kind: PlayerKind,
    /// Always `None` until pantheons are in the rules.
    pub pantheon: Option<PantheonId>,
    /// The gods this god knows of, one bit per `PlayerId`. A god learns of
    /// another only through its believers: when one of its tribes comes to
    /// border a tribe of the other god. Groundwork for the panel of gods met
    /// so far and for god diplomacy (see the roadmap).
    pub known_gods: u32,
    /// What this god's powers are paid with. Believers' prayers refill it.
    pub faith: u32,
    /// The creatures this god works through, once chosen (0.6.3).
    pub domain: Option<crate::DomainId>,
}

impl Player {
    pub fn knows(&self, other: PlayerId) -> bool {
        other.is_god() && self.known_gods & (1u32 << other.0 as u32) != 0
    }
}

/// Everything needed to start a match. A replay stores this, so the same
/// setup and the same inputs always produce the same game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameSetup {
    pub seed: u64,
    pub width: u32,
    pub height: u32,
    /// Seat `i` becomes `PlayerId(i)`. Clamped to `1..=MAX_PLAYERS` seats.
    pub players: Vec<PlayerSetup>,
    /// How gods begin.
    pub opening: Opening,
}

/// How a match begins.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Opening {
    /// Every god starts with a tribe that follows it.
    #[default]
    Tribes = 0,
    /// Gods start with no people at all. The tribes exist but believe in
    /// no god; each god chooses a creature domain and must win a first
    /// believer through its creatures, and belief spreads from there.
    Domains = 1,
}

impl GameSetup {
    /// One human god, nobody else.
    pub fn single_player(seed: u64, width: u32, height: u32) -> Self {
        Self {
            seed,
            width,
            height,
            players: vec![PlayerSetup { kind: PlayerKind::Human, species: None }],
            opening: Opening::Tribes,
        }
    }

    /// One human (player 0) and `ai_gods` AI gods, up to [`MAX_PLAYERS`] in all.
    pub fn with_ai_gods(seed: u64, width: u32, height: u32, ai_gods: usize) -> Self {
        let mut setup = Self::single_player(seed, width, height);
        let ai = ai_gods.min(MAX_PLAYERS - 1);
        setup.players.extend(std::iter::repeat(PlayerSetup { kind: PlayerKind::Ai, species: None }).take(ai));
        setup
    }

    /// The seats actually used: at least one, at most [`MAX_PLAYERS`].
    pub(crate) fn seats(&self) -> Vec<PlayerSetup> {
        let mut seats: Vec<PlayerSetup> = self.players.iter().copied().take(MAX_PLAYERS).collect();
        if seats.is_empty() {
            seats.push(PlayerSetup::default());
        }
        seats
    }
}
