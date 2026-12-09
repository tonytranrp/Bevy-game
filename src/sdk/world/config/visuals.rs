//! Region presentation tuning, from `assets/config/region_visuals.ron` (embedded, validated; invalid ->
//! `DataError<RegionVisuals>` + the built-in fallback), read by `scene/world/regions`: the PLACEHOLDER shapes and colours of the logic data
//! entities (teleport pads, energy sites per state, resource nodes available / depleted, refining stations),
//! the pad sensor, the placeholder ground and how long feedback toasts stay.

use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::validate::{WorldDataError, check_non_negative, check_positive, check_unit};

const VISUALS_RON: &str = include_str!("../../../../assets/config/region_visuals.ron");

/// Region presentation tuning.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct RegionVisuals {
    /// Schema version (1).
    pub version: u32,
    pub pad: PadLook,
    pub pad_sensor: PadSensorTuning,
    pub site: SiteLook,
    pub node: NodeLook,
    pub station: StationLook,
    pub placeholder_ground: PlaceholderGroundTuning,
    pub feedback: FeedbackTuning,
}

/// One placeholder finish: base colour and glow (sRGB 0..1; glow = `emissive` x `emissive_strength`, in the
/// sky's physical light units, so daylight-visible glow needs thousands).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Finish {
    pub color: [f32; 3],
    /// Perceptual roughness 0..1.
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub emissive_strength: f32,
}

/// Teleport pad: a flat disc, locked or unlocked.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct PadLook {
    pub radius_m: f32,
    pub thickness_m: f32,
    pub locked: Finish,
    pub unlocked: Finish,
}

/// When the player counts as standing on a pad (relative to the pad's origin). Leaving re-arms it only past
/// `rearm_margin_m` beyond any limit, so standing on the edge does not fire again and again.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[expect(
    clippy::struct_field_names,
    reason = "every field is a length: the `_m` unit suffix is the RON files' convention"
)]
pub struct PadSensorTuning {
    /// Horizontal reach (m).
    pub radius_m: f32,
    /// How far below the pad origin the feet may be (m).
    pub below_m: f32,
    /// How far above the pad origin the feet may be (m).
    pub above_m: f32,
    /// Extra distance (m) to leave before the pad can fire again.
    pub rearm_margin_m: f32,
}

/// Energy site: a block with one finish per state.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct SiteLook {
    /// Width, height, depth (m).
    pub size_m: [f32; 3],
    pub broken: Finish,
    pub repairing: Finish,
    pub repaired: Finish,
    pub powered: Finish,
}

/// Resource node: a ball, available or depleted.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct NodeLook {
    pub radius_m: f32,
    pub available: Finish,
    pub depleted: Finish,
}

/// Refining station: a block.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct StationLook {
    /// Width, height, depth (m).
    pub size_m: [f32; 3],
    pub finish: Finish,
}

/// The generated ground used while a region's heightmap is not baked (or unusable).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct PlaceholderGroundTuning {
    /// Samples per side; `samples - 1` must be a multiple of the terrain's `chunk_cells` (128).
    pub samples: u32,
    /// Inverse-distance weighting power (higher = flatter around each content point).
    pub idw_power: f32,
}

/// Feedback toasts (`ShowNotification`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct FeedbackTuning {
    /// Seconds a toast stays.
    pub notification_secs: f32,
}

fn check_finish(errors: &mut Vec<WorldDataError>, what: &str, finish: &Finish) {
    for (index, channel) in finish.color.iter().chain(&finish.emissive).enumerate() {
        check_unit(errors, &format!("{what} colour channel {index}"), *channel);
    }
    check_unit(errors, &format!("{what} roughness"), finish.roughness);
    check_non_negative(errors, &format!("{what} emissive_strength"), finish.emissive_strength);
}

impl EmbeddedData for RegionVisuals {
    const NAME: &'static str = "region visuals (assets/config/region_visuals.ron)";
    const VERSION: u32 = 1;

    fn embedded_text() -> &'static str {
        VISUALS_RON
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn validate(&self) -> Vec<WorldDataError> {
        let mut errors = Vec::new();
        check_positive(&mut errors, "pad.radius_m", self.pad.radius_m);
        check_positive(&mut errors, "pad.thickness_m", self.pad.thickness_m);
        check_finish(&mut errors, "pad.locked", &self.pad.locked);
        check_finish(&mut errors, "pad.unlocked", &self.pad.unlocked);
        let sensor = &self.pad_sensor;
        check_positive(&mut errors, "pad_sensor.radius_m", sensor.radius_m);
        check_non_negative(&mut errors, "pad_sensor.below_m", sensor.below_m);
        check_positive(&mut errors, "pad_sensor.above_m", sensor.above_m);
        check_positive(&mut errors, "pad_sensor.rearm_margin_m", sensor.rearm_margin_m);
        for (index, size) in self.site.size_m.iter().chain(&self.station.size_m).enumerate() {
            check_positive(&mut errors, &format!("site/station size {index}"), *size);
        }
        for (what, finish) in [
            ("site.broken", &self.site.broken),
            ("site.repairing", &self.site.repairing),
            ("site.repaired", &self.site.repaired),
            ("site.powered", &self.site.powered),
            ("node.available", &self.node.available),
            ("node.depleted", &self.node.depleted),
            ("station.finish", &self.station.finish),
        ] {
            check_finish(&mut errors, what, finish);
        }
        check_positive(&mut errors, "node.radius_m", self.node.radius_m);
        if self.placeholder_ground.samples < 2 {
            errors.push(WorldDataError::BadNumber { what: "placeholder_ground.samples (at least 2)".to_owned() });
        }
        check_positive(&mut errors, "placeholder_ground.idw_power", self.placeholder_ground.idw_power);
        check_positive(&mut errors, "feedback.notification_secs", self.feedback.notification_secs);
        errors
    }

    fn fallback() -> Option<Self> {
        let grey = Finish { color: [0.5, 0.5, 0.5], roughness: 0.6, emissive: [0.0, 0.0, 0.0], emissive_strength: 0.0 };
        let lit =
            Finish { color: [0.5, 0.5, 0.5], roughness: 0.6, emissive: [1.0, 1.0, 1.0], emissive_strength: 1000.0 };
        Some(Self {
            version: Self::VERSION,
            pad: PadLook { radius_m: 1.5, thickness_m: 0.2, locked: grey, unlocked: lit },
            pad_sensor: PadSensorTuning { radius_m: 1.5, below_m: 0.5, above_m: 2.5, rearm_margin_m: 0.75 },
            site: SiteLook { size_m: [8.0, 6.0, 8.0], broken: grey, repairing: grey, repaired: grey, powered: lit },
            node: NodeLook { radius_m: 0.6, available: lit, depleted: grey },
            station: StationLook { size_m: [1.2, 1.0, 1.2], finish: grey },
            placeholder_ground: PlaceholderGroundTuning { samples: 257, idw_power: 2.0 },
            feedback: FeedbackTuning { notification_secs: 4.0 },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_file_and_fallback_are_valid() {
        let shipped = RegionVisuals::embedded().expect("shipped region_visuals.ron is valid");
        assert!(shipped.pad_sensor.radius_m > 0.0);
        let fallback = RegionVisuals::fallback().expect("fallback");
        assert!(fallback.validate().is_empty(), "{:?}", fallback.validate());
    }

    #[test]
    fn validation_catches_each_failure() {
        let good = RegionVisuals::embedded().expect("valid");
        let mut bad = good.clone();
        bad.pad.radius_m = 0.0;
        bad.pad_sensor.rearm_margin_m = f32::NAN;
        bad.site.powered.color[1] = 1.5;
        bad.node.depleted.emissive_strength = -1.0;
        bad.station.size_m[2] = -1.0;
        bad.placeholder_ground.samples = 1;
        bad.feedback.notification_secs = 0.0;
        assert_eq!(bad.validate().len(), 7, "{:?}", bad.validate());
        let mut version = VISUALS_RON.replacen("version: 1", "version: 2", 1);
        assert!(RegionVisuals::parse(&version).is_err());
        version = "(".to_owned();
        assert!(RegionVisuals::parse(&version).is_err());
    }
}
