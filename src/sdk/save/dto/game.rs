//! `GameSaveV2`: one save slot's payload: which game it is ([`GameId`]), the world (`WorldSaveV1`) and where the
//! player stands.
//!
//! Stored in the save envelope (`storage/envelope.rs`, kind [`GAME_KIND`], payload version
//! [`GAME_SAVE_VERSION`]); older payload versions go through [`GAME_MIGRATIONS`] first. Only stable ids and plain
//! numbers (never `Entity`, never Bevy types: [`TransformV1`] mirrors a `Transform`).
//!
//! Versions: 1 = world + player; 2 adds `game_id` (a version 1 save gets an id derived from its own text, so
//! every old save is its own game and keeps the same id each time it is read).
//!
//! [`inspect_slot`] tells who owns a slot file (which game, saved when), so autosaves never overwrite another
//! game and "continue" can find the newest save.

use std::path::Path;
use std::time::SystemTime;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::sdk::save::storage::StorageError;
use crate::sdk::save::storage::checksum::Fnv1a64;
#[cfg(test)]
use crate::sdk::save::storage::envelope::open;
use crate::sdk::save::storage::envelope::seal;
use crate::sdk::save::storage::file::{backup_path, read_first_valid};
use crate::sdk::save::storage::migrate::{Migration, migrate};
use crate::sdk::world::RegionId;

use super::world::{WorldSaveV1, validate as validate_world};

/// The envelope kind of a game save.
pub const GAME_KIND: &str = "game";
/// The newest game save payload version this build writes.
pub const GAME_SAVE_VERSION: u32 = 2;
/// Upgrade steps of older payload versions.
pub const GAME_MIGRATIONS: &[Migration] = &[Migration { from: 1, upgrade: v1_to_v2 }];

/// Which game a save belongs to: created when a new game starts, carried by every save of that game and adopted
/// by a load. Never 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GameId(pub u64);

impl GameId {
    /// A new, random id (std's per-process random hasher keys plus the time: no crate, no seed to manage).
    pub fn fresh() -> Self {
        use std::hash::{BuildHasher as _, Hasher as _};
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        let nanos = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
        hasher.write_u128(nanos);
        Self(hasher.finish() | 1)
    }

    /// The id of a version 1 save: derived from its payload text, so it is stable across reads.
    fn legacy(text: &str) -> Self {
        let mut hasher = Fnv1a64::default();
        hasher.update(b"game_id v1:");
        hasher.update(text.as_bytes());
        Self(hasher.finish() | 1)
    }
}

impl std::fmt::Display for GameId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

/// Version 2 of a game save.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameSaveV2 {
    /// The game this save belongs to.
    pub game_id: GameId,
    pub world: WorldSaveV1,
    /// The player, if one was in the world when saving.
    pub player: Option<PlayerSaveV1>,
}

/// Version 1 of a game save (read only, upgraded by [`v1_to_v2`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameSaveV1 {
    pub world: WorldSaveV1,
    pub player: Option<PlayerSaveV1>,
}

/// Version 1 -> 2: the game id is derived from the version 1 text.
fn v1_to_v2(text: &str) -> Result<String, String> {
    let old: GameSaveV1 = ron::from_str(text).map_err(|error| error.to_string())?;
    let new = GameSaveV2 { game_id: GameId::legacy(text), world: old.world, player: old.player };
    ron::to_string(&new).map_err(|error| error.to_string())
}

/// Where the player stood.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerSaveV1 {
    pub region: RegionId,
    pub at: TransformV1,
}

/// A transform as plain numbers (scale is not saved: the player is never scaled).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TransformV1 {
    pub translation: [f32; 3],
    /// Quaternion `x, y, z, w`.
    pub rotation: [f32; 4],
}

impl From<Transform> for TransformV1 {
    fn from(transform: Transform) -> Self {
        Self { translation: transform.translation.to_array(), rotation: transform.rotation.to_array() }
    }
}

impl TransformV1 {
    /// The transform (rotation normalised; a degenerate rotation becomes identity).
    pub fn to_transform(self) -> Transform {
        let rotation = Quat::from_array(self.rotation);
        let rotation = if rotation.is_finite() && rotation.length_squared() > 1e-6 {
            rotation.normalize()
        } else {
            Quat::IDENTITY
        };
        Transform::from_translation(Vec3::from_array(self.translation)).with_rotation(rotation)
    }
}

/// Every rule of a decoded game save (the world's rules plus finite player numbers).
pub fn validate(save: &GameSaveV2) -> Result<(), StorageError> {
    if let Some(error) = validate_world(&save.world).into_iter().next() {
        return Err(StorageError::Corrupt { reason: error.to_string() });
    }
    if let Some(player) = &save.player
        && !(player.at.translation.iter().chain(&player.at.rotation).all(|value| value.is_finite()))
    {
        return Err(StorageError::Corrupt { reason: "the player position is not a number".to_owned() });
    }
    Ok(())
}

/// The file bytes of `save` (envelope + RON payload).
pub fn encode(save: &GameSaveV2, game_version: &str) -> Result<Vec<u8>, StorageError> {
    let text = ron::ser::to_string_pretty(save, ron::ser::PrettyConfig::default())
        .map_err(|error| StorageError::Corrupt { reason: format!("cannot encode: {error}") })?;
    Ok(seal(GAME_KIND, GAME_SAVE_VERSION, game_version, text.as_bytes()))
}

/// Decodes a verified payload of `payload_version` through `chain` (see the module doc) and validates it.
pub fn decode_payload(payload_version: u32, payload: &[u8], chain: &[Migration]) -> Result<GameSaveV2, StorageError> {
    let text = std::str::from_utf8(payload)
        .map_err(|_| StorageError::Corrupt { reason: "the payload is not text".to_owned() })?;
    let current = migrate(payload_version, GAME_SAVE_VERSION, text, chain)?;
    let save: GameSaveV2 =
        ron::from_str(&current).map_err(|error| StorageError::Corrupt { reason: error.to_string() })?;
    validate(&save)?;
    Ok(save)
}

/// Opens, migrates and validates whole file bytes (the game reads through `storage/file.rs` + `decode_payload`).
#[cfg(test)]
pub fn decode(bytes: &[u8]) -> Result<GameSaveV2, StorageError> {
    let (info, payload) = open(bytes, GAME_KIND)?;
    decode_payload(info.payload_version, payload, GAME_MIGRATIONS)
}

/// Who owns a slot file (see [`inspect_slot`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotOwner {
    /// Nothing loadable: no file, or only damaged files (a write keeps damaged files aside, never destroys them).
    Empty,
    /// A loadable save (the main file or, when that is damaged, a backup) of `game_id`, written at `saved_at`
    /// (the file's modification time, when the platform has one), in `region` (where the player was).
    Game { game_id: GameId, saved_at: Option<SystemTime>, region: Option<RegionId> },
    /// A file that cannot be judged: unreadable (locked, no permission) or from a newer build. Never written by
    /// an autosave, never continued.
    Unknown(StorageError),
}

/// Reads `path` (and its backups, like a load) and tells who owns it (blocking: run it on `IoTaskPool`).
pub fn inspect_slot(path: &Path, max_bytes: u64, backups: u32) -> SlotOwner {
    let read = read_first_valid(path, GAME_KIND, max_bytes, backups, |info, payload| {
        decode_payload(info.payload_version, payload, GAME_MIGRATIONS)
    });
    match read {
        Ok((save, from_backup)) => {
            let file = from_backup.map_or_else(|| path.to_path_buf(), |k| backup_path(path, k));
            let saved_at = std::fs::metadata(file).and_then(|metadata| metadata.modified()).ok();
            let region = save
                .player
                .as_ref()
                .map(|player| player.region.clone())
                .or_else(|| save.world.current.as_ref().map(|visit| visit.region.clone()));
            SlotOwner::Game { game_id: save.game_id, saved_at, region }
        }
        Err(StorageError::NotFound | StorageError::Corrupt { .. }) => SlotOwner::Empty,
        Err(error) => SlotOwner::Unknown(error),
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::sdk::save::dto::world::tests::sample;
    use crate::sdk::save::dto::world::{ClockV1, WeatherV1};
    use crate::sdk::world::WeatherKind;

    fn region(text: &str) -> RegionId {
        RegionId::new(text).expect("id")
    }

    fn game(world: WorldSaveV1) -> GameSaveV2 {
        GameSaveV2 {
            game_id: GameId(7),
            world,
            player: Some(PlayerSaveV1 {
                region: region("verdant_valley"),
                at: Transform::from_xyz(1.0, 2.0, 3.0).into(),
            }),
        }
    }

    #[test]
    fn round_trip_and_damage() {
        let save = game(sample());
        let bytes = encode(&save, "0.1.0").expect("encode");
        assert_eq!(decode(&bytes), Ok(save));
        let mut flipped = bytes.clone();
        if let Some(byte) = flipped.get_mut(bytes.len() / 2) {
            *byte ^= 0x01;
        }
        assert!(matches!(decode(&flipped), Err(StorageError::Corrupt { .. })));
        assert!(
            matches!(decode(bytes.get(..bytes.len() - 10).expect("cut")), Err(StorageError::Corrupt { .. })),
            "truncated"
        );
        let newer = seal(GAME_KIND, GAME_SAVE_VERSION + 1, "9.0.0", b"(whatever)");
        assert_eq!(
            decode(&newer),
            Err(StorageError::UnsupportedVersion { found: GAME_SAVE_VERSION + 1, supported: GAME_SAVE_VERSION })
        );
        let mut bad = game(sample());
        if let Some(player) = bad.player.as_mut() {
            player.at.translation[1] = f32::NAN;
        }
        assert!(matches!(validate(&bad), Err(StorageError::Corrupt { .. })));
    }

    #[test]
    fn transform_conversion() {
        let at = Transform::from_xyz(1.0, 2.0, 3.0).with_rotation(Quat::from_rotation_y(0.5));
        assert_eq!(TransformV1::from(at).to_transform(), at);
        let degenerate = TransformV1 { translation: [0.0; 3], rotation: [0.0; 4] };
        assert_eq!(degenerate.to_transform().rotation, Quat::IDENTITY);
    }

    /// A synthetic version 0 (the player's position as a bare array, no rotation) proves the migration chain.
    #[derive(Debug, Deserialize, Serialize)]
    struct GameSaveV0 {
        world: WorldSaveV1,
        player_region: Option<RegionId>,
        player_position: Option<[f32; 3]>,
    }

    fn v0_to_v1(text: &str) -> Result<String, String> {
        let old: GameSaveV0 = ron::from_str(text).map_err(|error| error.to_string())?;
        let player = match (old.player_region, old.player_position) {
            (Some(region), Some(translation)) => {
                Some(PlayerSaveV1 { region, at: TransformV1 { translation, rotation: [0.0, 0.0, 0.0, 1.0] } })
            }
            _ => None,
        };
        ron::to_string(&GameSaveV1 { world: old.world, player }).map_err(|error| error.to_string())
    }

    #[test]
    fn version_zero_migrates_through_the_shipped_chain() {
        let chain = [Migration { from: 0, upgrade: v0_to_v1 }, GAME_MIGRATIONS[0]];
        let old = GameSaveV0 {
            world: sample(),
            player_region: Some(region("verdant_valley")),
            player_position: Some([5.0, 6.0, 7.0]),
        };
        let text = ron::to_string(&old).expect("v0 text");
        let bytes = seal(GAME_KIND, 0, "0.0.1", text.as_bytes());
        let (info, payload) = open(&bytes, GAME_KIND).expect("envelope");
        let save = decode_payload(info.payload_version, payload, &chain).expect("migrated");
        assert_eq!(save.world, sample());
        assert_eq!(save.player.map(|player| player.at.to_transform()), Some(Transform::from_xyz(5.0, 6.0, 7.0)));
        assert!(matches!(decode(&bytes), Err(StorageError::Corrupt { .. })), "the shipped chain has no step from 0");
    }

    /// A version 1 file (written by the previous build) loads, and its derived game id is stable and distinct.
    #[test]
    fn version_one_gets_a_stable_game_id() {
        let v1 = |world: WorldSaveV1| {
            let old = GameSaveV1 { world, player: None };
            seal(GAME_KIND, 1, "0.1.0", ron::to_string(&old).expect("v1 text").as_bytes())
        };
        let first = decode(&v1(sample())).expect("a version 1 save loads");
        assert_eq!(first.world, sample());
        assert_eq!(decode(&v1(sample())).map(|save| save.game_id), Ok(first.game_id), "same text, same id");
        let mut other = sample();
        other.clock.day += 1;
        assert_ne!(decode(&v1(other)).map(|save| save.game_id), Ok(first.game_id), "another save, another game");
        assert_ne!(first.game_id.0, 0);
        assert_ne!(GameId::fresh(), GameId::fresh());
    }

    #[test]
    fn inspect_tells_the_owner_of_a_slot() {
        use crate::sdk::save::storage::file::write_atomic;
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("slot_0.sav");
        let max = 1 << 20;
        assert_eq!(inspect_slot(&path, max, 2), SlotOwner::Empty);
        let bytes = encode(&game(sample()), "0.1.0").expect("encode");
        write_atomic(&path, &bytes, |_| true, max, 2).expect("write");
        assert!(matches!(
            inspect_slot(&path, max, 2),
            SlotOwner::Game { game_id: GameId(7), saved_at: Some(_), region: Some(_) }
        ));
        std::fs::write(&path, b"damaged").expect("damage");
        assert_eq!(inspect_slot(&path, max, 2), SlotOwner::Empty, "damaged without a backup: nothing to protect");
        let newer = seal(GAME_KIND, GAME_SAVE_VERSION + 1, "9.0.0", b"(whatever)");
        std::fs::write(&path, newer).expect("newer");
        assert!(matches!(inspect_slot(&path, max, 2), SlotOwner::Unknown(StorageError::UnsupportedVersion { .. })));
    }

    fn arbitrary_world() -> impl Strategy<Value = WorldSaveV1> {
        (0..=super::super::world::MAX_DAY, 0.0f64..1.0, 0.0f64..1e7, any::<u64>(), 0u64..1000, 0usize..7, 0.0f32..=1.0)
            .prop_map(|(day, fraction, elapsed, seed, rolls, kind, wetness)| WorldSaveV1 {
                clock: ClockV1 { day, fraction, elapsed_secs: elapsed },
                weather: WeatherV1 {
                    seed,
                    rolls,
                    current: WeatherKind::ALL.get(kind).copied().unwrap_or(WeatherKind::Clear),
                    ends_at_secs: elapsed + 10.0,
                    wetness,
                },
                ..sample()
            })
    }

    proptest! {
        /// Any payload text inside a valid envelope (a hand edit with a fixed checksum) is refused or decoded and
        /// validated, never a panic.
        #[test]
        fn arbitrary_payloads_never_panic(text in r"\PC{0,400}", version in 0u32..4) {
            let bytes = seal(GAME_KIND, version, "0.1.0", text.as_bytes());
            let _ = decode(&bytes);
        }

        /// A real save with one character changed (and the checksum fixed up) is refused or still a valid save.
        #[test]
        fn edited_saves_are_refused_or_valid(at in any::<prop::sample::Index>(), with in "[ -~]") {
            let text = ron::to_string(&game(sample())).expect("text");
            let index = at.index(text.len());
            let edited: String = text.char_indices().map(|(i, c)| if i == index { with.clone() } else { c.to_string() }).collect();
            if let Ok(save) = decode(&seal(GAME_KIND, GAME_SAVE_VERSION, "0.1.0", edited.as_bytes())) {
                prop_assert!(validate(&save).is_ok());
            }
        }

        #[test]
        fn random_valid_saves_round_trip(world in arbitrary_world(), game_id in any::<u64>(), position in (-1e4f32..1e4, -1e4f32..1e4, -1e4f32..1e4), yaw in -6.3f32..6.3) {
            let at = Transform::from_xyz(position.0, position.1, position.2).with_rotation(Quat::from_rotation_y(yaw));
            let save = GameSaveV2 { game_id: GameId(game_id | 1), world, player: Some(PlayerSaveV1 { region: region("test_region"), at: at.into() }) };
            let bytes = encode(&save, "0.1.0").expect("encode");
            prop_assert_eq!(decode(&bytes), Ok(save));
        }
    }
}
