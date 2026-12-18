//! Replays: a match's setup plus every input, in order.
//!
//! Because the sim is deterministic, setup + inputs is the whole game. A
//! replay is also exactly what the 2.0 network stream carries, so it doubles
//! as the best desync and regression test there is: play it back and compare
//! the state hash at every checkpoint.
//!
//! File layout: 4-byte magic `THRP`, a little-endian `u16` replay format
//! version, a little-endian `u32` [`SIM_VERSION`], then the [`Replay`] encoded
//! with `postcard`.

use crate::{GameSetup, Input, World, SIM_VERSION};
use serde::{Deserialize, Serialize};

pub const REPLAY_MAGIC: [u8; 4] = *b"THRP";
/// Bump when [`Replay`] changes shape.
pub const REPLAY_FORMAT_VERSION: u16 = 2;
/// A state hash is recorded every this many ticks.
pub const CHECKPOINT_INTERVAL: u64 = 100;
const HEADER_LEN: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checkpoint {
    /// `World::tick` after the step, so the hash covers ticks `0..tick`.
    pub tick: u64,
    pub hash: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replay {
    pub sim_version: u32,
    pub setup: GameSetup,
    /// Every input the world was given, in tick order, including refused ones.
    pub inputs: Vec<Input>,
    pub checkpoints: Vec<Checkpoint>,
    /// How many ticks the recorded game ran.
    pub end_tick: u64,
    /// `state_hash` at `end_tick`.
    pub end_hash: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReplayError {
    NotAReplay,
    UnsupportedFormat(u16),
    /// Recorded under different rules; it cannot reproduce under these.
    SimVersionMismatch {
        replay: u32,
        build: u32,
    },
    Corrupt,
}

impl std::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReplayError::NotAReplay => write!(f, "not a Theomachy replay"),
            ReplayError::UnsupportedFormat(v) => {
                write!(f, "replay format {v} is not supported (this build reads {REPLAY_FORMAT_VERSION})")
            }
            ReplayError::SimVersionMismatch { replay, build } => {
                write!(f, "replay was recorded with sim version {replay}, this build is sim version {build}")
            }
            ReplayError::Corrupt => write!(f, "replay file is damaged"),
        }
    }
}

impl std::error::Error for ReplayError {}

/// The first place a playback disagreed with the recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Divergence {
    pub tick: u64,
    pub expected: u64,
    pub actual: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplayReport {
    pub end_tick: u64,
    pub end_hash: u64,
    pub checkpoints_checked: usize,
    pub rejected_inputs: usize,
    /// `None` when every checkpoint and the final hash matched.
    pub first_divergence: Option<Divergence>,
}

impl ReplayReport {
    pub fn matches(&self) -> bool {
        self.first_divergence.is_none()
    }
}

impl Replay {
    /// An empty recording of a match about to start.
    pub fn new(setup: GameSetup) -> Self {
        let end_hash = World::from_setup(&setup).state_hash();
        Self {
            sim_version: SIM_VERSION,
            setup,
            inputs: Vec::new(),
            checkpoints: Vec::new(),
            end_tick: 0,
            end_hash,
        }
    }

    /// Records one step: the inputs it was given and the world after it.
    pub(crate) fn record_step(&mut self, inputs: &[Input], world: &World) {
        self.inputs.extend_from_slice(inputs);
        self.end_tick = world.tick;
        if world.tick % CHECKPOINT_INTERVAL == 0 {
            let hash = world.state_hash();
            self.checkpoints.push(Checkpoint { tick: world.tick, hash });
            self.end_hash = hash;
        } else {
            // Hashing every tick would be wasteful; the end hash is filled in
            // by `Session::replay` when the recording is taken.
            self.end_hash = 0;
        }
    }

    /// Plays the replay from the start and compares every checkpoint and the
    /// final hash with the recording.
    pub fn play(&self) -> ReplayReport {
        self.play_with(|_| {})
    }

    /// Like [`play`](Self::play), calling `observe` after every tick.
    pub fn play_with(&self, mut observe: impl FnMut(&World)) -> ReplayReport {
        let mut world = World::from_setup(&self.setup);
        let mut next_input = 0;
        let mut next_checkpoint = 0;
        let mut rejected_inputs = 0;
        let mut first_divergence = None;
        let mut tick_inputs = Vec::new();

        while world.tick < self.end_tick {
            tick_inputs.clear();
            while let Some(input) = self.inputs.get(next_input).filter(|i| i.tick <= world.tick) {
                tick_inputs.push(*input);
                next_input += 1;
            }
            rejected_inputs += world.step(&tick_inputs).len();
            observe(&world);

            if let Some(cp) = self.checkpoints.get(next_checkpoint).filter(|cp| cp.tick == world.tick) {
                next_checkpoint += 1;
                let actual = world.state_hash();
                if actual != cp.hash && first_divergence.is_none() {
                    first_divergence = Some(Divergence { tick: cp.tick, expected: cp.hash, actual });
                }
            }
        }

        let end_hash = world.state_hash();
        if end_hash != self.end_hash && first_divergence.is_none() {
            first_divergence =
                Some(Divergence { tick: world.tick, expected: self.end_hash, actual: end_hash });
        }
        ReplayReport {
            end_tick: world.tick,
            end_hash,
            checkpoints_checked: next_checkpoint,
            rejected_inputs,
            first_divergence,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN + self.inputs.len() * 16);
        out.extend_from_slice(&REPLAY_MAGIC);
        out.extend_from_slice(&REPLAY_FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&self.sim_version.to_le_bytes());
        postcard::to_extend(self, out).expect("encoding to a Vec cannot fail")
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Replay, ReplayError> {
        if bytes.len() < HEADER_LEN || bytes[..4] != REPLAY_MAGIC {
            return Err(ReplayError::NotAReplay);
        }
        let format = u16::from_le_bytes([bytes[4], bytes[5]]);
        if format != REPLAY_FORMAT_VERSION {
            return Err(ReplayError::UnsupportedFormat(format));
        }
        let sim_version = u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]);
        if sim_version != SIM_VERSION {
            return Err(ReplayError::SimVersionMismatch { replay: sim_version, build: SIM_VERSION });
        }
        let replay: Replay = postcard::from_bytes(&bytes[HEADER_LEN..]).map_err(|_| ReplayError::Corrupt)?;
        if replay.sim_version != sim_version {
            return Err(ReplayError::Corrupt);
        }
        Ok(replay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, PlayerId, Session};

    fn recorded_game() -> Replay {
        recorded_session().replay()
    }

    fn recorded_session() -> Session {
        let mut s = Session::new(GameSetup::with_ai_gods(21, 48, 48, 2));
        let (hx, hy) = s.world().tribes[0].capital().unwrap().hearth;
        for round in 0..6 {
            s.submit(PlayerId(0), Command::Bless { x: hx + round, y: hy - 3 });
            s.submit(PlayerId(0), Command::SpawnVillager { x: hx, y: hy });
            s.submit(PlayerId(2), Command::Bless { x: hx - 5, y: hy + round });
            s.submit(PlayerId(1), Command::SpawnVillager { x: hx, y: hy }); // refused: not theirs
            for _ in 0..137 {
                s.step();
            }
        }
        s
    }

    #[test]
    fn playback_reproduces_the_recording() {
        let session = recorded_session();
        let replay = session.replay();
        assert_eq!(replay.inputs.len(), 24);
        let report = replay.play();
        assert_eq!(report.first_divergence, None);
        assert_eq!(report.end_tick, 6 * 137);
        assert_eq!(report.checkpoints_checked, (6 * 137 / CHECKPOINT_INTERVAL) as usize);
        assert_eq!(report.rejected_inputs, session.rejected_total() as usize);
        assert!(report.rejected_inputs >= 6);
    }

    #[test]
    fn round_trips_through_bytes() {
        let replay = recorded_game();
        let loaded = Replay::from_bytes(&replay.to_bytes()).unwrap();
        assert_eq!(loaded, replay);
        assert!(loaded.play().matches());
    }

    #[test]
    fn detects_a_tampered_recording() {
        let mut replay = recorded_game();
        replay
            .inputs
            .retain(|i| !(i.player == PlayerId(0) && matches!(i.command, Command::SpawnVillager { .. })));
        let report = replay.play();
        let d = report.first_divergence.expect("removing inputs must change the game");
        assert_eq!(d.tick, CHECKPOINT_INTERVAL);
    }

    #[test]
    fn rejects_other_files_and_versions() {
        assert_eq!(Replay::from_bytes(b"THEO123456").unwrap_err(), ReplayError::NotAReplay);
        let mut bytes = recorded_game().to_bytes();
        bytes[6] = bytes[6].wrapping_add(1);
        assert!(matches!(Replay::from_bytes(&bytes), Err(ReplayError::SimVersionMismatch { .. })));
        let mut bytes = recorded_game().to_bytes();
        bytes[4] = 99;
        assert_eq!(Replay::from_bytes(&bytes).unwrap_err(), ReplayError::UnsupportedFormat(99));
        let mut bytes = recorded_game().to_bytes();
        bytes.truncate(15);
        assert_eq!(Replay::from_bytes(&bytes).unwrap_err(), ReplayError::Corrupt);
    }

    /// The golden replay is checked in and played on every OS in CI. If this
    /// fails after a rules change, that change altered outcomes: bump
    /// `SIM_VERSION` and re-record it (see `core/replays/README.md`).
    #[test]
    fn golden_replay_still_matches() {
        let bytes = include_bytes!("../../replays/golden.threplay");
        let replay = Replay::from_bytes(bytes).unwrap_or_else(|e| {
            panic!("golden replay unreadable ({e}); re-record it, see core/replays/README.md")
        });
        let report = replay.play();
        assert!(report.matches(), "golden replay diverged: {:?}", report.first_divergence);
    }
}
