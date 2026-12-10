//! [`CameraTuning`]: every camera number, from `assets/config/camera.ron`, embedded at compile time.
//!
//! Parsed and validated while the app is built (the shared loader, `sdk/assets/embedded.rs`): a valid file is
//! inserted as [`CameraTuning`]; an invalid one logs every error, inserts `DataError<CameraTuning>` and
//! [`CameraTuning::fallback`] (never a panic). Dev builds reload the file from disk when it changes
//! (`sdk/camera/dev_reload.rs`). The rules live in `validate.rs`.

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::render::{AntiAliasing, RenderProfile, RenderProfileKind};
use crate::sdk::animation::timeline::Ease;
use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::validate::WorldDataError;

/// The file compiled into the binary.
pub const CAMERA_RON: &str = include_str!("../../../assets/config/camera.ron");
/// Path of the same file under the crate root (dev live reload, dev panel "save to RON").
#[cfg(any(test, feature = "dev"))]
pub const CAMERA_RON_PATH: &str = "assets/config/camera.ron";

/// A `min..=max` range with a default inside it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RangeDefault {
    pub min: f32,
    pub default: f32,
    pub max: f32,
}

/// A `min..=max` range.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MinMax {
    pub min: f32,
    pub max: f32,
}

/// Mouse look defaults (player settings start from these).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LookTuning {
    /// Radians per mouse pixel.
    pub sensitivity_x: f32,
    pub sensitivity_y: f32,
    pub invert_y: bool,
}

/// Critically damped follow springs (half-lives in seconds; 0 = no smoothing).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SmoothingTuning {
    pub position_half_life_s: f32,
    pub rotation_half_life_s: f32,
    /// The pivot's vertical half-life (s), slower than `position_half_life_s`: filters the gait's bob out of
    /// the view (`02_human_vision_and_camera.md` s2.1).
    pub vertical_half_life_s: f32,
    pub distance_half_life_s: f32,
    /// The pivot ignores target moves smaller than this (m).
    pub dead_zone_m: f32,
}

/// The default third-person orbit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OrbitTuning {
    /// Pivot above the target's feet (m).
    pub pivot_height_m: f32,
    /// Shoulder offset magnitude (m).
    pub shoulder_offset_m: f32,
    /// Boom length range and default (m).
    pub distance_m: RangeDefault,
    /// View pitch limits (degrees; + looks up).
    pub pitch_deg: MinMax,
    /// Metres per zoom step.
    pub zoom_step_m: f32,
    /// View pitch of a new orbit (degrees, + up).
    pub start_pitch_deg: f32,
    /// Seconds without look input while moving before the camera swings behind the target.
    pub recenter_after_s: f32,
    /// Half-life of that swing (and of the Recenter action).
    pub recenter_half_life_s: f32,
    /// The swing never turns faster than this (degrees per second).
    pub recenter_max_rate_deg_s: f32,
    /// The recenter swing speeds up / slows down at most this fast (deg/s^2): no jump from rest to the cap.
    pub recenter_max_accel_deg_s2: f32,
    /// Auto-recenter only while the walk input is within this angle of straight ahead (degrees).
    pub recenter_max_input_deg: f32,
    /// A swing ends this close to behind the target (degrees).
    pub recenter_done_deg: f32,
    pub smoothing: SmoothingTuning,
}

/// Shoulder aim (closer, narrower).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AimTuning {
    pub distance_m: f32,
    /// Aim FOV = the player's FOV x this (relative, so a wide-FOV player keeps the same zoom feel).
    pub fov_scale: f32,
    pub shoulder_offset_m: f32,
    pub pivot_height_m: f32,
    /// Blend in/out of aim (s).
    pub blend_s: f32,
    /// Reach of the crosshair ray (m).
    pub max_range_m: f32,
}

/// Field of view (degrees).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FovTuning {
    pub default_deg: f32,
    pub min_deg: f32,
    pub max_deg: f32,
    /// Extra FOV while sprinting.
    pub sprint_kick_deg: f32,
    /// Half-life of the kick in and out (s).
    pub kick_half_life_s: f32,
    /// Half-life of the kick going away (slower than its rise, 02 s3.2).
    pub kick_fall_half_life_s: f32,
}

/// Boom collision against `CAMERA_BLOCKER` colliders, the target's capsule and the terrain.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CollisionTuning {
    /// Radius of the swept sphere (m).
    pub radius_m: f32,
    /// Boom shortens with this half-life (fast)...
    pub pull_in_half_life_s: f32,
    /// ...and grows back with this one (slow).
    pub ease_out_half_life_s: f32,
    /// The boom never gets shorter than this (m).
    pub near_limit_m: f32,
    /// Grow back only when the clear length beats the current one by this much (m).
    pub hysteresis_m: f32,
    /// Report `CameraObstructed` when the boom is pulled in by more than this (m).
    pub obstructed_report_m: f32,
    /// The followed target's capsule (the camera is kept outside it).
    pub target_radius_m: f32,
    pub target_height_m: f32,
    /// Minimum lens height above the terrain (m).
    pub terrain_margin_m: f32,
}

/// Dither fade of the target when the lens is very close (Phase 2 material).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SelfFadeTuning {
    /// Fading starts at this lens-to-pivot distance (m)...
    pub start_m: f32,
    /// ...and the target is invisible at this one.
    pub end_m: f32,
}

/// Trauma shake and impulses.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShakeTuning {
    pub max_angle_deg: f32,
    pub max_offset_m: f32,
    /// Trauma lost per second.
    pub decay_per_s: f32,
    pub frequency_hz: f32,
    /// Half-life of one impulse kick (s).
    pub impulse_half_life_s: f32,
}

/// Parkour / climbing assist (Phase 2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TraversalTuning {
    pub distance_add_m: f32,
    pub swing_deg: f32,
    /// Look input overrides the swing for this long (s).
    pub override_hold_s: f32,
}

/// Soft framing of an interactable (Phase 2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FramingTuning {
    /// Soft framing on (Phase 2 wires it).
    pub enabled: bool,
    /// Interactables closer than this are framing candidates (m).
    pub radius_m: f32,
    pub max_pivot_shift_m: f32,
    pub max_distance_add_m: f32,
}

/// Pivot lead in the movement direction (Phase 2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LookAheadTuning {
    /// Lead time (s): lead = speed x this, capped at `max_m`.
    pub lead_s: f32,
    pub max_m: f32,
    /// No lead below this speed (m/s).
    pub min_speed_mps: f32,
}

/// Tiny camera sway from the wind (Phase 2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindTuning {
    pub max_angle_deg: f32,
    pub frequency_hz: f32,
    /// Wind speed (m/s) giving the full sway.
    pub full_speed_mps: f32,
}

/// Camera volumes (interiors) blend (Phase 2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct InteriorTuning {
    pub blend_s: f32,
}

/// Mixed facing: how fast the body turns toward its walk direction.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FacingTuning {
    pub turn_rate_deg_s: f32,
}

/// The dev free-fly camera.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DevFreeTuning {
    pub speed_mps: f32,
    pub sprint_multiplier: f32,
}

/// Blends between virtual cameras.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BlendTuning {
    pub default_s: f32,
    pub curve: Ease,
    /// After a cut the springs rest this long (no follow lag) (s).
    pub cut_settle_s: f32,
}

/// Lens planes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LensTuning {
    pub near_m: f32,
    /// Beyond the largest region (~2.5 km+).
    pub far_m: f32,
}

/// The four render presets.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ProfilesTuning {
    pub low: RenderProfile,
    pub medium: RenderProfile,
    pub high: RenderProfile,
    pub ultra: RenderProfile,
    /// The preset a new player starts with.
    pub default: RenderProfileKind,
}

impl ProfilesTuning {
    /// The preset of `kind`.
    pub fn get(&self, kind: RenderProfileKind) -> &RenderProfile {
        match kind {
            RenderProfileKind::Low => &self.low,
            RenderProfileKind::Medium => &self.medium,
            RenderProfileKind::High => &self.high,
            RenderProfileKind::Ultra => &self.ultra,
        }
    }
}

/// How the camera reacts to one interaction kind (Phase 2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum InteractionShot {
    /// Smooth push-in toward the hands / object.
    PushIn { distance_m: f32, fov_deg: f32, duration_s: f32 },
    /// The object is held in front of the camera and turned with the mouse.
    Inspect { distance_m: f32 },
}

/// A zone camera preset (Phase 2: `region.ron` zones name one).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CameraPreset {
    pub distance_m: f32,
    pub pivot_height_m: f32,
}

/// Photo mode limits (later).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PhotoTuning {
    /// The free photo camera stays this close to the player (m).
    pub max_distance_m: f32,
    pub fov_deg: MinMax,
}

/// A fixed camera spot (screenshots, `SENTINEL_CAMERA_SPOT`). Terrain-local metres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraSpot {
    pub name: String,
    /// X, Y, Z: Y is the lens height above sea level, or above the ground when `above_ground`.
    pub position: [f32; 3],
    pub above_ground: bool,
    /// Degrees: yaw 0 looks north (-Z), +90 west; pitch + looks up.
    pub yaw_deg: f32,
    pub pitch_deg: f32,
}

/// Dev tools.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DevTuning {
    /// Seconds between checks of `camera.ron` on disk (dev live reload).
    pub reload_poll_s: f32,
}

/// All camera tuning (one file).
#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraTuning {
    /// Schema version (1).
    pub version: u32,
    pub look: LookTuning,
    pub orbit: OrbitTuning,
    pub aim: AimTuning,
    pub fov: FovTuning,
    pub collision: CollisionTuning,
    pub self_fade: SelfFadeTuning,
    pub shake: ShakeTuning,
    pub traversal: TraversalTuning,
    pub framing: FramingTuning,
    pub look_ahead: LookAheadTuning,
    pub wind: WindTuning,
    pub interior: InteriorTuning,
    pub facing: FacingTuning,
    pub dev_free: DevFreeTuning,
    pub blends: BlendTuning,
    pub lens: LensTuning,
    pub profiles: ProfilesTuning,
    pub interactions: BTreeMap<String, InteractionShot>,
    pub presets: BTreeMap<String, CameraPreset>,
    pub photo: PhotoTuning,
    pub spots: Vec<CameraSpot>,
    pub dev: DevTuning,
}

impl EmbeddedData for CameraTuning {
    const NAME: &'static str = "camera tuning";
    const VERSION: u32 = 1;

    fn embedded_text() -> &'static str {
        CAMERA_RON
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn validate(&self) -> Vec<WorldDataError> {
        super::validate::validate(self)
    }

    fn fallback() -> Option<Self> {
        Some(Self::fallback())
    }
}

impl CameraTuning {
    /// Built-in safe tuning (used when the file is invalid). Passes validation (tested).
    pub fn fallback() -> Self {
        let profile = |aa, occlusion_culling, bloom, contact_shadow_steps, shadow_map_size| RenderProfile {
            aa,
            occlusion_culling,
            bloom,
            motion_blur: false,
            contact_shadow_steps,
            shadow_map_size,
        };
        Self {
            version: 1,
            look: LookTuning { sensitivity_x: 0.0015, sensitivity_y: 0.0012, invert_y: false },
            orbit: OrbitTuning {
                pivot_height_m: 1.55,
                shoulder_offset_m: 0.45,
                distance_m: RangeDefault { min: 1.8, default: 3.5, max: 6.0 },
                pitch_deg: MinMax { min: -70.0, max: 75.0 },
                zoom_step_m: 0.4,
                start_pitch_deg: -11.5,
                recenter_after_s: 2.5,
                recenter_half_life_s: 0.35,
                recenter_max_rate_deg_s: 60.0,
                recenter_max_accel_deg_s2: 150.0,
                recenter_max_input_deg: 30.0,
                recenter_done_deg: 0.5,
                smoothing: SmoothingTuning {
                    position_half_life_s: 0.08,
                    rotation_half_life_s: 0.0,
                    vertical_half_life_s: 0.2,
                    distance_half_life_s: 0.15,
                    dead_zone_m: 0.02,
                },
            },
            aim: AimTuning {
                distance_m: 1.4,
                fov_scale: 0.8,
                shoulder_offset_m: 0.55,
                pivot_height_m: 1.6,
                blend_s: 0.2,
                max_range_m: 200.0,
            },
            fov: FovTuning {
                default_deg: 60.0,
                min_deg: 45.0,
                max_deg: 80.0,
                sprint_kick_deg: 4.0,
                kick_half_life_s: 0.3,
                kick_fall_half_life_s: 0.45,
            },
            collision: CollisionTuning {
                radius_m: 0.25,
                pull_in_half_life_s: 0.03,
                ease_out_half_life_s: 0.35,
                near_limit_m: 0.5,
                hysteresis_m: 0.05,
                obstructed_report_m: 0.5,
                target_radius_m: 0.4,
                target_height_m: 1.86,
                terrain_margin_m: 0.3,
            },
            self_fade: SelfFadeTuning { start_m: 0.6, end_m: 0.35 },
            shake: ShakeTuning {
                max_angle_deg: 2.5,
                max_offset_m: 0.01,
                decay_per_s: 1.6,
                frequency_hz: 18.0,
                impulse_half_life_s: 0.12,
            },
            traversal: TraversalTuning { distance_add_m: 0.8, swing_deg: 20.0, override_hold_s: 1.5 },
            framing: FramingTuning { enabled: true, radius_m: 6.0, max_pivot_shift_m: 1.2, max_distance_add_m: 1.5 },
            look_ahead: LookAheadTuning { lead_s: 0.25, max_m: 0.6, min_speed_mps: 1.0 },
            wind: WindTuning { max_angle_deg: 0.12, frequency_hz: 1.0, full_speed_mps: 15.0 },
            interior: InteriorTuning { blend_s: 0.5 },
            facing: FacingTuning { turn_rate_deg_s: 540.0 },
            dev_free: DevFreeTuning { speed_mps: 12.0, sprint_multiplier: 5.0 },
            blends: BlendTuning { default_s: 0.35, curve: Ease::CubicInOut, cut_settle_s: 0.25 },
            lens: LensTuning { near_m: 0.05, far_m: 6000.0 },
            profiles: ProfilesTuning {
                low: profile(AntiAliasing::Smaa, false, false, 0, 1024),
                medium: profile(AntiAliasing::Taa, true, true, 0, 1024),
                high: profile(AntiAliasing::Taa, true, true, 0, 2048),
                ultra: profile(AntiAliasing::Taa, true, true, 16, 4096),
                default: RenderProfileKind::High,
            },
            interactions: BTreeMap::from([
                ("pick_up".to_owned(), InteractionShot::PushIn { distance_m: 1.6, fov_deg: 50.0, duration_s: 0.4 }),
                ("inspect".to_owned(), InteractionShot::Inspect { distance_m: 0.7 }),
            ]),
            presets: BTreeMap::from([(
                "lab_interior".to_owned(),
                CameraPreset { distance_m: 2.2, pivot_height_m: 1.4 },
            )]),
            photo: PhotoTuning { max_distance_m: 8.0, fov_deg: MinMax { min: 20.0, max: 90.0 } },
            spots: Vec::new(),
            dev: DevTuning { reload_poll_s: 0.5 },
        }
    }

    /// Parses and validates `text` (shortcut for tests and the dev reload).
    #[cfg(any(test, feature = "dev"))]
    pub fn from_ron(text: &str) -> Result<Self, crate::sdk::world::validate::DataErrors> {
        <Self as EmbeddedData>::parse(text)
    }

    /// The tuning as pretty RON (dev panel "save to RON").
    #[cfg(any(test, feature = "dev"))]
    pub fn to_ron(&self) -> Result<String, ron::Error> {
        let config = ron::ser::PrettyConfig::new().depth_limit(4).struct_names(false);
        ron::ser::to_string_pretty(self, config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_and_fallback_are_valid() {
        let tuning = CameraTuning::from_ron(CAMERA_RON).unwrap_or_else(|errors| panic!("camera.ron: {errors}"));
        assert!(tuning.spots.len() >= 3, "screenshot spots");
        assert!(super::super::validate::validate(&CameraTuning::fallback()).is_empty(), "fallback valid");
        // The plan's headline numbers.
        assert!((tuning.orbit.distance_m.default - 3.5).abs() < 1e-6 && (tuning.fov.default_deg - 60.0).abs() < 1e-6);
    }

    #[test]
    fn spots_are_inside_the_test_region() {
        // Moved from `scene/world/dev` with the inspection spots (TestRegion is 1536 m across).
        let tuning = CameraTuning::from_ron(CAMERA_RON).expect("valid");
        for spot in &tuning.spots {
            let [x, _, z] = spot.position;
            assert!(x.abs() < 768.0 && z.abs() < 768.0, "{}", spot.name);
        }
    }

    #[test]
    fn round_trips_through_ron() {
        let tuning = CameraTuning::from_ron(CAMERA_RON).expect("valid");
        let text = tuning.to_ron().expect("serialises");
        let again = CameraTuning::from_ron(&text).unwrap_or_else(|errors| panic!("{errors}\n{text}"));
        assert_eq!(again, tuning);
    }

    #[test]
    fn wrong_version_and_bad_syntax_are_rejected() {
        let errors =
            CameraTuning::from_ron(&CAMERA_RON.replacen("version: 1", "version: 2", 1)).expect_err("version 2");
        assert!(matches!(errors.0.as_slice(), [WorldDataError::Version { found: 2, expected: 1, .. }]));
        let errors = CameraTuning::from_ron("(version: 1,").expect_err("syntax");
        assert!(matches!(errors.0.as_slice(), [WorldDataError::Parse(_)]));
    }
}
