//! `GameSaveV1`: one save slot's payload: the world (`WorldSaveV1`) and where the player stands.
//!
//! Stored in the save envelope (`storage/envelope.rs`, kind [`GAME_KIND`], payload version
//! [`GAME_SAVE_VERSION`]); older payload versions go through [`GAME_MIGRATIONS`] first. Only stable ids and plain
//! numbers (never `Entity`, never Bevy types: [`TransformV1`] mirrors a `Transform`).

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::sdk::save::storage::StorageError;
#[cfg(test)]
use crate::sdk::save::storage::envelope::open;
use crate::sdk::save::storage::envelope::seal;
use crate::sdk::save::storage::migrate::{Migration, migrate};
use crate::sdk::world::RegionId;

use super::world::{WorldSaveV1, validate as validate_world};

/// The envelope kind of a game save.
pub const GAME_KIND: &str = "game";
/// The newest game save payload version this build writes.
pub const GAME_SAVE_VERSION: u32 = 1;
/// Upgrade steps of older payload versions (none yet: version 1 is the first).
pub const GAME_MIGRATIONS: &[Migration] = &[];

/// Version 1 of a game save.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameSaveV1 {
    pub world: WorldSaveV1,
    /// The player, if one was in the world when saving.
    pub player: Option<PlayerSaveV1>,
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
pub fn validate(save: &GameSaveV1) -> Result<(), StorageError> {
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
pub fn encode(save: &GameSaveV1, game_version: &str) -> Result<Vec<u8>, StorageError> {
    let text = ron::ser::to_string_pretty(save, ron::ser::PrettyConfig::default())
        .map_err(|error| StorageError::Corrupt { reason: format!("cannot encode: {error}") })?;
    Ok(seal(GAME_KIND, GAME_SAVE_VERSION, game_version, text.as_bytes()))
}

/// Decodes a verified payload of `payload_version` through `chain` (see the module doc) and validates it.
pub fn decode_payload(payload_version: u32, payload: &[u8], chain: &[Migration]) -> Result<GameSaveV1, StorageError> {
    let text = std::str::from_utf8(payload)
        .map_err(|_| StorageError::Corrupt { reason: "the payload is not text".to_owned() })?;
    let current = migrate(payload_version, GAME_SAVE_VERSION, text, chain)?;
    let save: GameSaveV1 =
        ron::from_str(&current).map_err(|error| StorageError::Corrupt { reason: error.to_string() })?;
    validate(&save)?;
    Ok(save)
}

/// Opens, migrates and validates whole file bytes (the game reads through `storage/file.rs` + `decode_payload`).
#[cfg(test)]
pub fn decode(bytes: &[u8]) -> Result<GameSaveV1, StorageError> {
    let (info, payload) = open(bytes, GAME_KIND)?;
    decode_payload(info.payload_version, payload, GAME_MIGRATIONS)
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

    fn game(world: WorldSaveV1) -> GameSaveV1 {
        GameSaveV1 {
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
        assert_eq!(decode(&newer), Err(StorageError::UnsupportedVersion { found: 2, supported: 1 }));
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
    fn version_zero_migrates_to_version_one() {
        let chain = [Migration { from: 0, upgrade: v0_to_v1 }];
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
        #[test]
        fn random_valid_saves_round_trip(world in arbitrary_world(), position in (-1e4f32..1e4, -1e4f32..1e4, -1e4f32..1e4), yaw in -6.3f32..6.3) {
            let at = Transform::from_xyz(position.0, position.1, position.2).with_rotation(Quat::from_rotation_y(yaw));
            let save = GameSaveV1 { world, player: Some(PlayerSaveV1 { region: region("test_region"), at: at.into() }) };
            let bytes = encode(&save, "0.1.0").expect("encode");
            prop_assert_eq!(decode(&bytes), Ok(save));
        }
    }
}
