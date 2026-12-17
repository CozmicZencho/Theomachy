//! Versioned save files.
//!
//! Layout: 4-byte magic `THEO`, a little-endian `u16` format version, then the
//! whole [`World`] encoded with `postcard` (a compact, documented serde
//! format with a stable wire format).
//!
//! Bump [`SAVE_FORMAT_VERSION`] whenever a serialized struct changes shape
//! (a field added, removed, reordered or retyped). Old saves then fail with
//! [`LoadError::UnsupportedVersion`] instead of decoding into garbage, and a
//! migration can be added for that version here.

use crate::World;

pub const SAVE_MAGIC: [u8; 4] = *b"THEO";
pub const SAVE_FORMAT_VERSION: u16 = 1;
const HEADER_LEN: usize = 6;

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    NotASave,
    UnsupportedVersion(u16),
    Corrupt,
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::NotASave => write!(f, "not a Theomachy save file"),
            LoadError::UnsupportedVersion(v) => {
                write!(f, "save format {v} is not supported (this build reads {SAVE_FORMAT_VERSION})")
            }
            LoadError::Corrupt => write!(f, "save file is damaged"),
        }
    }
}

impl std::error::Error for LoadError {}

impl World {
    /// Encodes the full world, including the RNG and queued commands, so a
    /// loaded world continues exactly as the original would have.
    pub fn save(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN + self.map.tiles.len() * 2);
        out.extend_from_slice(&SAVE_MAGIC);
        out.extend_from_slice(&SAVE_FORMAT_VERSION.to_le_bytes());
        postcard::to_extend(self, out).expect("encoding to a Vec cannot fail")
    }

    pub fn load(bytes: &[u8]) -> Result<World, LoadError> {
        if bytes.len() < HEADER_LEN || bytes[..4] != SAVE_MAGIC {
            return Err(LoadError::NotASave);
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != SAVE_FORMAT_VERSION {
            return Err(LoadError::UnsupportedVersion(version));
        }
        postcard::from_bytes(&bytes[HEADER_LEN..]).map_err(|_| LoadError::Corrupt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Command;

    #[test]
    fn loaded_world_continues_identically() {
        let mut original = World::new(77, 64, 64);
        for _ in 0..1500 {
            original.step();
        }
        original.queue(Command::Bless { x: 30, y: 30 });

        let mut loaded = World::load(&original.save()).unwrap();
        assert_eq!(loaded.state_hash(), original.state_hash());
        for _ in 0..1500 {
            original.step();
            loaded.step();
        }
        assert_eq!(loaded.state_hash(), original.state_hash());
    }

    #[test]
    fn rejects_other_files_and_versions() {
        assert_eq!(World::load(b"hello").unwrap_err(), LoadError::NotASave);
        let mut bytes = World::new(1, 16, 16).save();
        bytes[4] = 99;
        assert_eq!(World::load(&bytes).unwrap_err(), LoadError::UnsupportedVersion(99));
        let mut truncated = World::new(1, 16, 16).save();
        truncated.truncate(20);
        assert_eq!(World::load(&truncated).unwrap_err(), LoadError::Corrupt);
    }
}
