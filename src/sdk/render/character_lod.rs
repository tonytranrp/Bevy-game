//! Character LOD tuning (`assets/config/player_lod.ron`, [`CharacterLodTuning`]) and the pure maths turning it
//! into Bevy [`VisibilityRange`]s (dithered crossfades, `bevy_camera::visibility::range`). Embedded and
//! validated by the shared loader; invalid text logs an error, inserts [`CharacterLodError`] and the fallback.

use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::assets::embedded::{EmbeddedConfig, install_config, parse_ron};

const PLAYER_LOD_RON: &str = include_str!("../../../assets/config/player_lod.ron");

/// Schema version this build reads.
const VERSION: u32 = 1;
/// Most levels a character may have.
const MAX_LEVELS: usize = 8;
/// Highest render layer the shadow proxy may use (`RenderLayers` supports more; keep it small).
const MAX_LAYER: usize = 31;

/// One level: mesh `mesh` of the LOD file shows until the camera is `until_m` from the model origin.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LodLevelTuning {
    pub mesh: String,
    pub until_m: f32,
}

/// The whole file.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct CharacterLodTuning {
    pub version: u32,
    pub levels: Vec<LodLevelTuning>,
    /// Crossfade width around each switch, as a fraction of the switch distance.
    pub crossfade_fraction: f32,
    pub shadow_mesh: String,
    pub shadow_layer: usize,
    /// The visor glow of the in-game body (research doc 07): LOD-file materials whose base colour is the
    /// original head atlas get the visor mask as emissive texture. `None` = no glow.
    #[serde(default)]
    pub visor: Option<VisorGlowTuning>,
}

/// In-game visor glow: `color x strength`, masked by `Body/textures/Image_0_visor_mask.png`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct VisorGlowTuning {
    /// Material names in the LOD file that use the original head atlas (the mask's UV space).
    pub materials: Vec<String>,
    /// Linear-ish sRGB 0..1.
    pub color: [f32; 3],
    /// Emissive strength (screen units at exposure weight 0; doc 07: 3-5).
    pub strength: f32,
    /// How much the camera exposure scales the glow (0 = not at all, 1 = fully; doc 07: 0.15).
    pub exposure_weight: f32,
}

/// Why the file was rejected.
#[derive(Debug, Clone, PartialEq)]
pub enum CharacterLodErrorKind {
    Parse(String),
    BadValue(String),
}

impl std::fmt::Display for CharacterLodErrorKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(message) => write!(f, "cannot parse character LOD tuning: {message}"),
            Self::BadValue(message) => write!(f, "bad character LOD value: {message}"),
        }
    }
}

/// Present when the embedded file is invalid (the fallback is in use).
#[derive(Resource, Debug, Clone)]
pub struct CharacterLodError(
    #[expect(dead_code, reason = "read by the debug inspector and tests; the error is also logged")]
    pub  CharacterLodErrorKind,
);

impl CharacterLodTuning {
    /// The built-in values (the same as the shipped file).
    pub fn fallback() -> Self {
        let level = |mesh: &str, until_m: f32| LodLevelTuning { mesh: mesh.to_owned(), until_m };
        Self {
            version: VERSION,
            levels: vec![level("LOD0", 2.5), level("LOD1", 6.0), level("LOD2", 15.0), level("LOD3", 2000.0)],
            crossfade_fraction: 0.1,
            shadow_mesh: "Shadow".to_owned(),
            shadow_layer: 7,
            visor: Some(VisorGlowTuning {
                materials: vec!["Material.001".to_owned()],
                color: [1.0, 0.1, 0.06],
                strength: 4.0,
                exposure_weight: 0.15,
            }),
        }
    }

    /// Every rule: version, 1..=8 levels with unique non-empty meshes and strictly increasing finite distances,
    /// a crossfade in [0, 0.5], a shadow layer in 1..=31.
    pub fn validate(&self) -> Result<(), CharacterLodErrorKind> {
        let bad = |text: String| Err(CharacterLodErrorKind::BadValue(text));
        if self.version != VERSION {
            return bad(format!("version {} (this build reads {VERSION})", self.version));
        }
        if self.levels.is_empty() || self.levels.len() > MAX_LEVELS {
            return bad(format!("levels: {} (1..={MAX_LEVELS})", self.levels.len()));
        }
        let mut previous = 0.0f32;
        for (index, level) in self.levels.iter().enumerate() {
            if level.mesh.is_empty() || self.levels.iter().skip(index + 1).any(|other| other.mesh == level.mesh) {
                return bad(format!("levels[{index}].mesh {:?} must be non-empty and unique", level.mesh));
            }
            if !(level.until_m.is_finite() && level.until_m > previous) {
                return bad(format!("levels[{index}].until_m {} must be finite and above {previous}", level.until_m));
            }
            previous = level.until_m;
        }
        if !(0.0..=0.5).contains(&self.crossfade_fraction) {
            return bad(format!("crossfade_fraction {} must be in [0, 0.5]", self.crossfade_fraction));
        }
        if self.shadow_mesh.is_empty() || self.levels.iter().any(|level| level.mesh == self.shadow_mesh) {
            return bad(format!("shadow_mesh {:?} must be non-empty and not a level", self.shadow_mesh));
        }
        if let Some(visor) = &self.visor {
            let ok = visor.strength.is_finite()
                && visor.strength >= 0.0
                && (0.0..=1.0).contains(&visor.exposure_weight)
                && visor.color.iter().all(|c| (0.0..=1.0).contains(c));
            if !ok {
                return bad("visor: strength >= 0, exposure_weight 0..=1, color 0..=1".to_owned());
            }
        }
        if !(1..=MAX_LAYER).contains(&self.shadow_layer) {
            return bad(format!(
                "shadow_layer {} must be in 1..={MAX_LAYER} (0 is the cameras' layer)",
                self.shadow_layer
            ));
        }
        Ok(())
    }

    /// Pure: the visibility range of every level, in order. Neighbouring levels share their margin (Bevy's
    /// crossfade needs `end_margin` of a level == `start_margin` of the next); the first starts at 0, the
    /// last ends hard at its `until_m`.
    pub fn visibility_ranges(&self) -> Vec<VisibilityRange> {
        let margin = |distance: f32| {
            let half = distance * self.crossfade_fraction * 0.5;
            (distance - half)..(distance + half)
        };
        let count = self.levels.len();
        self.levels
            .iter()
            .enumerate()
            .map(|(index, level)| {
                let start_margin = match index.checked_sub(1).and_then(|previous| self.levels.get(previous)) {
                    Some(previous) => margin(previous.until_m),
                    None => 0.0..0.0,
                };
                let end_margin = if index + 1 == count { level.until_m..level.until_m } else { margin(level.until_m) };
                VisibilityRange { start_margin, end_margin, use_aabb: false }
            })
            .collect()
    }
}

impl EmbeddedConfig for CharacterLodTuning {
    const CONFIG_NAME: &'static str = "character LOD tuning";
    type Error = CharacterLodErrorKind;
    type ErrorResource = CharacterLodError;

    fn config_text() -> &'static str {
        PLAYER_LOD_RON
    }

    fn parse_config(text: &str) -> Result<Self, CharacterLodErrorKind> {
        let tuning: Self = parse_ron(text).map_err(CharacterLodErrorKind::Parse)?;
        tuning.validate()?;
        Ok(tuning)
    }

    fn config_fallback() -> Option<Self> {
        Some(Self::fallback())
    }

    fn error_resource(error: CharacterLodErrorKind) -> CharacterLodError {
        CharacterLodError(error)
    }
}

/// Inserts [`CharacterLodTuning`] (or the error + fallback).
pub fn plugin(app: &mut App) {
    install_config::<CharacterLodTuning>(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::assets::embedded::testing::{
        assert_broken_text_installs_error_and_fallback, assert_embedded_is_valid,
    };

    #[test]
    fn embedded_file_is_valid_and_matches_the_fallback() {
        let tuning = assert_embedded_is_valid::<CharacterLodTuning>();
        assert_eq!(tuning, CharacterLodTuning::fallback());
        let message = assert_broken_text_installs_error_and_fallback::<CharacterLodTuning>();
        assert!(message.starts_with("cannot parse character LOD tuning"), "{message}");
    }

    #[test]
    fn bad_values_are_rejected_with_a_reason() {
        let base = CharacterLodTuning::fallback();
        let cases: Vec<(&str, fn(&mut CharacterLodTuning))> = vec![
            ("version", |t| t.version = 2),
            ("levels: 0", |t| t.levels.clear()),
            ("must be non-empty and unique", |t| t.levels[1].mesh = "LOD0".into()),
            ("until_m", |t| t.levels[2].until_m = 5.0),
            ("until_m", |t| t.levels[0].until_m = f32::NAN),
            ("crossfade_fraction", |t| t.crossfade_fraction = 0.6),
            ("shadow_mesh", |t| t.shadow_mesh = "LOD3".into()),
            ("shadow_layer", |t| t.shadow_layer = 0),
        ];
        for (reason, case) in cases {
            let mut tuning = base.clone();
            case(&mut tuning);
            match tuning.validate() {
                Err(CharacterLodErrorKind::BadValue(text)) => assert!(text.contains(reason), "{text} / {reason}"),
                other => panic!("{reason}: {other:?}"),
            }
        }
    }

    #[test]
    fn neighbouring_levels_share_their_crossfade_margin() {
        let tuning = CharacterLodTuning::fallback();
        let ranges = tuning.visibility_ranges();
        assert_eq!(ranges.len(), 4);
        assert_eq!(ranges[0].start_margin, 0.0..0.0);
        for pair in ranges.windows(2) {
            assert_eq!(pair[0].end_margin, pair[1].start_margin, "crossfade needs equal margins");
        }
        // 2.5 m switch, 10 % crossfade -> 2.375 .. 2.625 m.
        assert!((ranges[0].end_margin.start - 2.375).abs() < 1e-5 && (ranges[0].end_margin.end - 2.625).abs() < 1e-5);
        assert_eq!(ranges[3].end_margin, 2000.0..2000.0);
        // Exactly one level is fully shown at any distance outside the margins.
        for distance in [0.5f32, 3.5, 10.0, 500.0] {
            let shown =
                ranges.iter().filter(|r| r.start_margin.end <= distance && distance < r.end_margin.start).count();
            assert_eq!(shown, 1, "{distance} m");
        }
    }
}
