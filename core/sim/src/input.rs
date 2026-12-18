//! Stamped player input and why the sim refused some of it.
//!
//! A [`Command`](crate::Command) is what a god wants. An [`Input`] is that
//! command stamped with who sent it, which tick it applies on, and a sequence
//! number. Every peer applies the inputs of tick `t` at the start of tick `t`,
//! sorted by `(player, seq)`, so arrival order on the network never matters.

use crate::{Command, PlayerId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Input {
    /// The tick this input applies on: it runs at the start of the step that
    /// begins with `World::tick == tick`.
    pub tick: u64,
    pub player: PlayerId,
    /// Per-player counter, increasing. Orders one player's inputs within a tick.
    pub seq: u32,
    pub command: Command,
}

impl Input {
    /// The order inputs are applied in within one tick.
    pub fn order_key(&self) -> (PlayerId, u32) {
        (self.player, self.seq)
    }
}

/// Why the sim refused an input. Values are part of the C ABI.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RejectReason {
    /// No god sits in that seat.
    UnknownPlayer = 1,
    /// The target tile is off the map.
    OutOfBounds = 2,
    /// The target is not on land held by a tribe that follows this god.
    NotYourLand = 3,
    /// There is no walkable land near enough to the target.
    NoLandNearby = 4,
    /// No grass in range for a blessing to change.
    NothingToBless = 5,
    /// The input arrived after its tick had already run.
    TooLate = 6,
    /// The god has no living tribe to send a sign to.
    NoFollowers = 7,
    /// The god has too little faith for this power.
    NotEnoughFaith = 8,
    /// Nobody by that id is alive.
    NoSuchPerson = 9,
    /// No such dream symbol or meaning.
    UnknownDream = 10,
    /// The god has not chosen a creature domain yet.
    NoDomain = 11,
    /// The god already chose its domain, or there is no such domain.
    DomainNotAllowed = 12,
    /// The place is beyond the domain's reach from the person.
    TooFar = 13,
    /// That creature is not of the god's domain.
    NotYourCreature = 14,
}

impl RejectReason {
    pub fn describe(self) -> &'static str {
        match self {
            RejectReason::UnknownPlayer => "no such god",
            RejectReason::OutOfBounds => "target is off the map",
            RejectReason::NotYourLand => "none of your followers live there",
            RejectReason::NoLandNearby => "no land near the target",
            RejectReason::NothingToBless => "no grass there to bless",
            RejectReason::TooLate => "command arrived too late",
            RejectReason::NoFollowers => "no tribe follows you",
            RejectReason::NotEnoughFaith => "not enough faith",
            RejectReason::NoSuchPerson => "that person is gone",
            RejectReason::UnknownDream => "no such dream",
            RejectReason::NoDomain => "choose a creature domain first",
            RejectReason::DomainNotAllowed => "a god chooses its domain once",
            RejectReason::TooFar => "too far for your creatures",
            RejectReason::NotYourCreature => "that creature is not of your domain",
        }
    }
}

/// A refused input, kept so the UI can tell the player why nothing happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rejection {
    pub input: Input,
    pub reason: RejectReason,
}
