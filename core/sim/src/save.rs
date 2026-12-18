//! Versioned save files.
//!
//! Layout: 4-byte magic `THEO`, a little-endian `u16` format version, a
//! little-endian `u32` [`SIM_VERSION`](crate::SIM_VERSION), then the session's
//! game state encoded with `postcard` (a compact, documented serde format
//! with a stable wire format).
//!
//! A save holds the [`World`], the inputs still waiting for their tick and the
//! replay recorded so far, so a loaded game continues exactly as the original
//! would have and its replay still starts from tick 0. Pause and speed are
//! not saved: they are not game state.
//!
//! Bump [`SAVE_FORMAT_VERSION`] whenever a serialized struct changes shape
//! (a field added, removed, reordered or retyped). Old saves then fail with
//! [`LoadError::UnsupportedVersion`] instead of decoding into garbage, and a
//! migration can be added for that version here. Saves from another
//! `SIM_VERSION` are refused too until save migrations exist (planned for
//! the release candidate, 0.14).

use crate::{Input, PlayerId, Replay, Session, World, SIM_VERSION};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SAVE_MAGIC: [u8; 4] = *b"THEO";
pub const SAVE_FORMAT_VERSION: u16 = 13;
const HEADER_LEN: usize = 10;

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    NotASave,
    UnsupportedVersion(u16),
    /// Saved under different rules.
    SimVersionMismatch {
        save: u32,
        build: u32,
    },
    Corrupt,
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::NotASave => write!(f, "not a Theomachy save file"),
            LoadError::UnsupportedVersion(v) => {
                write!(f, "save format {v} is not supported (this build reads {SAVE_FORMAT_VERSION})")
            }
            LoadError::SimVersionMismatch { save, build } => {
                write!(f, "save is from sim version {save}, this build is sim version {build}")
            }
            LoadError::Corrupt => write!(f, "save file is damaged"),
        }
    }
}

impl std::error::Error for LoadError {}

#[derive(Serialize, Deserialize)]
struct SaveData {
    world: World,
    pending: Vec<Input>,
    next_seq: BTreeMap<PlayerId, u32>,
    input_delay: u64,
    replay: Replay,
}

impl Session {
    pub fn save(&self) -> Vec<u8> {
        let data = SaveData {
            world: self.world.clone(),
            pending: self.pending.values().flatten().copied().collect(),
            next_seq: self.next_seq.clone(),
            input_delay: self.input_delay,
            replay: self.replay.clone(),
        };
        let mut out = Vec::with_capacity(HEADER_LEN + self.world.map.tiles.len() * 2);
        out.extend_from_slice(&SAVE_MAGIC);
        out.extend_from_slice(&SAVE_FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&SIM_VERSION.to_le_bytes());
        postcard::to_extend(&data, out).expect("encoding to a Vec cannot fail")
    }

    /// Restores a saved session. The clock starts at its defaults (running,
    /// speed 1); callers that want to keep the current pace set it again.
    pub fn load(bytes: &[u8]) -> Result<Session, LoadError> {
        if bytes.len() < HEADER_LEN || bytes[..4] != SAVE_MAGIC {
            return Err(LoadError::NotASave);
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != SAVE_FORMAT_VERSION {
            return Err(LoadError::UnsupportedVersion(version));
        }
        let sim_version = u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]);
        if sim_version != SIM_VERSION {
            return Err(LoadError::SimVersionMismatch { save: sim_version, build: SIM_VERSION });
        }
        let data: SaveData = postcard::from_bytes(&bytes[HEADER_LEN..]).map_err(|_| LoadError::Corrupt)?;
        let mut session = Session::from_parts(data.world, data.replay);
        session.next_seq = data.next_seq;
        session.input_delay = data.input_delay;
        for input in data.pending {
            session.schedule(input);
        }
        Ok(session)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, GameSetup};

    #[test]
    fn loaded_session_continues_identically() {
        let mut original = Session::new(GameSetup::with_ai_gods(77, 64, 64, 2));
        original.set_input_delay(4);
        for _ in 0..1500 {
            original.step();
        }
        original.submit(PlayerId(0), Command::Bless { x: 30, y: 30 });
        original.submit(PlayerId(2), Command::Bless { x: 20, y: 30 });

        let mut loaded = Session::load(&original.save()).unwrap();
        assert_eq!(loaded.world().state_hash(), original.world().state_hash());
        for _ in 0..1500 {
            original.step();
            loaded.step();
        }
        assert_eq!(loaded.world().state_hash(), original.world().state_hash());
        assert_eq!(loaded.submit(PlayerId(0), Command::Bless { x: 1, y: 1 }).seq, 1);

        // The replay survives the save and still plays back from tick 0.
        assert!(loaded.replay().play().matches());
    }

    #[test]
    fn rejects_other_files_and_versions() {
        assert_eq!(Session::load(b"hello").unwrap_err(), LoadError::NotASave);
        let save = Session::single_player(1, 16, 16).save();
        let mut bytes = save.clone();
        bytes[4] = 99;
        assert_eq!(Session::load(&bytes).unwrap_err(), LoadError::UnsupportedVersion(99));
        let mut bytes = save.clone();
        bytes[6] = bytes[6].wrapping_add(1);
        assert!(matches!(Session::load(&bytes), Err(LoadError::SimVersionMismatch { .. })));
        let mut truncated = save;
        truncated.truncate(20);
        assert_eq!(Session::load(&truncated).unwrap_err(), LoadError::Corrupt);
    }
}
