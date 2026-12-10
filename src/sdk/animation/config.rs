//! `assets/config/character.ron`: the Sentinel's animation tuning (clip names, cycle key ranges, strides
//! and contact phases measured from the clips, blend speeds, pose key ranges). Embedded at compile time and
//! validated through the shared embedded-data helper (`sdk::assets::embedded`, contract C4): an invalid file
//! logs every error, inserts `DataError<CharacterTuning>` and the built-in [`CharacterTuning::fallback`].

use bevy::prelude::*;
use serde::Deserialize;

use super::gaze::GazeTuning;
use super::secondary::SecondaryTuning;
use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::validate::WorldDataError;

/// The text compiled into the binary.
pub const CHARACTER_RON: &str = include_str!("../../../assets/config/character.ron");

/// Which foot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum FootSide {
    Left,
    Right,
}

/// A foot touching down at a phase of a cycle.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Contact {
    /// 0..1 over the loop.
    pub phase: f32,
    pub foot: FootSide,
}

/// Where the model sits under the player.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct ModelTuning {
    /// Height of the rest soles in the glb's space (m); the model is raised by its negation.
    pub sole_height_m: f32,
    /// Turn about Y so the model faces the player's forward (-Z).
    pub yaw_deg: f32,
}

/// Named single-pose and arm clips of the glb (the locomotion cycles name their own clips).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ClipNames {
    pub idle: String,
    pub air: String,
    pub land: String,
    pub crouch: String,
    pub left_arm: String,
    pub right_arm: String,
}

impl ClipNames {
    /// Every name, in a fixed order.
    pub fn all(&self) -> [&str; 6] {
        [&self.idle, &self.air, &self.land, &self.crouch, &self.left_arm, &self.right_arm]
    }
}

/// The most locomotion cycles the blend space holds.
pub const MAX_CYCLES: usize = 6;

/// A locomotion cycle of the 1-D blend space (`character.ron` `cycles`, ordered by authored speed).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CycleTuning {
    /// For logs (e.g. "run").
    pub name: String,
    /// Clip name in the glb.
    pub clip: String,
    pub first_key: u32,
    pub last_key: u32,
    /// Ground per cycle at the authored speed (m); authored speed = stride / loop time.
    pub stride_m: f32,
    pub contacts: Vec<Contact>,
    /// The clip's arm channels show (an arm swing): masked to the arms, it replaces the relaxed arm pose by its
    /// weight. Otherwise only its body part plays.
    #[serde(default)]
    pub arms: bool,
    /// Playback is never faster than this times the authored rate (above it the feet slide).
    pub max_rate: f32,
    /// Planar speed window (m/s) over which this cycle hands over to the next one (unused on the last).
    pub hand_over_mps: (f32, f32),
}

/// A looping clip without a stride (idle).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct LoopTuning {
    pub first_key: u32,
    pub last_key: u32,
}

/// The speed blend.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct LocomotionTuning {
    /// Planar speed (m/s) over which idle hands over to the first cycle.
    pub idle_to_walk_mps: (f32, f32),
    pub crouch_walk_mix: f32,
}

/// Single-pose clips and the landing.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct PoseTuning {
    pub crouch_keys: (u32, u32),
    pub air_keys: (u32, u32),
    pub air_tuck_rising: f32,
    pub air_tuck_falling: f32,
    pub land_down_keys: (u32, u32),
    pub land_up_keys: (u32, u32),
    pub land_duration_s: f32,
    pub land_min_speed_mps: f32,
    pub land_full_speed_mps: f32,
    pub land_min_weight: f32,
}

/// Hiding the model when the camera is inside it.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct SelfFadeTuning {
    /// Hide when the camera's fade alpha drops below this.
    pub hide_below: f32,
    /// Show again when it rises above this.
    pub show_above: f32,
}

/// Blend speeds.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct BlendTuning {
    pub air_half_life_s: f32,
    pub crouch_time_s: f32,
}

/// Footstep presentation (`scene/characters/player/footsteps.rs`): the dust puff placeholder.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct FootstepTuning {
    pub dust: bool,
    /// Spheres per step, their start radius (m), growth factor over the life, life (s).
    pub puffs: u32,
    pub radius_m: f32,
    pub grow: f32,
    pub life_s: f32,
    /// Start speeds (m/s): up, and outward round the foot; speed lost per second.
    pub rise_mps: f32,
    pub spread_mps: f32,
    pub drag_per_s: f32,
    /// Ankle above the sole (m) when the foot IK has no ground for the foot.
    pub ankle_height_m: f32,
    /// Terrain steeper than this counts as rock (the ground-type hook).
    pub rock_slope_deg: f32,
}

/// Foot IK and pelvis height on uneven ground (`rig/foot_ik.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct FootIkTuning {
    pub enabled: bool,
    /// Each foot's ground ray starts this far above the feet plane and reaches this far below it.
    pub ray_up_m: f32,
    pub ray_down_m: f32,
    /// A foot's offset from the feet plane is clamped to `-max_drop_m..max_raise_m`.
    pub max_raise_m: f32,
    pub max_drop_m: f32,
    /// The pelvis drops at most this far.
    pub max_pelvis_drop_m: f32,
    /// Animated sole height above the feet plane (m): planted below `.0`, free above `.1` (linear between).
    pub contact_m: (f32, f32),
    /// A planted sole turns to the ground's normal up to this angle.
    pub max_tilt_deg: f32,
    /// Spring half-lives of the foot offsets and the pelvis drop.
    pub foot_half_life_s: f32,
    pub pelvis_half_life_s: f32,
    /// Solver passes (knee, hip, ankle) per frame.
    pub passes: u32,
}

/// `character.ron`.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct CharacterTuning {
    pub version: u32,
    pub key_rate_hz: f32,
    pub model: ModelTuning,
    pub clips: ClipNames,
    pub cycles: Vec<CycleTuning>,
    pub idle: LoopTuning,
    pub locomotion: LocomotionTuning,
    pub poses: PoseTuning,
    pub self_fade: SelfFadeTuning,
    pub blend: BlendTuning,
    pub foot_ik: FootIkTuning,
    pub gaze: GazeTuning,
    pub secondary: SecondaryTuning,
    pub footsteps: FootstepTuning,
}

impl CharacterTuning {
    /// The built-in values (identical to the shipped file; a test keeps them in sync).
    pub fn fallback() -> Self {
        let contacts = |left: f32, right: f32| {
            vec![Contact { phase: left, foot: FootSide::Left }, Contact { phase: right, foot: FootSide::Right }]
        };
        let cycle = |name: &str,
                     clip: &str,
                     last_key: u32,
                     stride_m: f32,
                     (l, r): (f32, f32),
                     arms: bool,
                     max_rate: f32,
                     hand_over_mps: (f32, f32)| CycleTuning {
            name: name.into(),
            clip: clip.into(),
            first_key: 0,
            last_key,
            stride_m,
            contacts: contacts(l, r),
            arms,
            max_rate,
            hand_over_mps,
        };
        Self {
            version: 1,
            key_rate_hz: 24.0,
            model: ModelTuning { sole_height_m: -0.9514, yaw_deg: 180.0 },
            clips: ClipNames {
                idle: "Leg_Cycle_Idle".into(),
                air: "Leg_Cycle_JumpTuck".into(),
                land: "Leg_Cycle_Land".into(),
                crouch: "Leg_Cycle_Crouch".into(),
                left_arm: "L3_Pose_Relaxed".into(),
                right_arm: "R3_Pose_Relaxed".into(),
            },
            cycles: vec![
                cycle("walk_slow", "Leg_Cycle_Walk", 32, 0.715, (0.0625, 0.5625), false, 1.25, (0.7, 1.3)),
                cycle("walk", "Loco_Walk", 23, 1.405, (0.0, 0.5), true, 1.25, (2.1, 2.3)),
                cycle("jog", "Leg_Cycle_Run", 20, 2.05, (0.0, 0.5), false, 1.15, (2.6, 3.6)),
                cycle("run", "Loco_Run", 17, 2.765, (0.0, 0.5), true, 1.15, (4.4, 6.0)),
                cycle("sprint", "Loco_Sprint", 13, 3.417, (0.0, 0.5), true, 1.15, (7.0, 8.0)),
            ],
            idle: LoopTuning { first_key: 0, last_key: 48 },
            locomotion: LocomotionTuning { idle_to_walk_mps: (0.1, 0.4), crouch_walk_mix: 0.35 },
            poses: PoseTuning {
                crouch_keys: (0, 8),
                air_keys: (0, 12),
                air_tuck_rising: 0.55,
                air_tuck_falling: 0.3,
                land_down_keys: (0, 8),
                land_up_keys: (28, 36),
                land_duration_s: 0.5,
                land_min_speed_mps: 2.0,
                land_full_speed_mps: 9.0,
                land_min_weight: 0.3,
            },
            self_fade: SelfFadeTuning { hide_below: 0.45, show_above: 0.55 },
            blend: BlendTuning { air_half_life_s: 0.06, crouch_time_s: 0.25 },
            foot_ik: FootIkTuning {
                enabled: true,
                ray_up_m: 0.6,
                ray_down_m: 0.8,
                max_raise_m: 0.45,
                max_drop_m: 0.45,
                max_pelvis_drop_m: 0.35,
                contact_m: (0.03, 0.1),
                max_tilt_deg: 25.0,
                foot_half_life_s: 0.04,
                pelvis_half_life_s: 0.08,
                passes: 3,
            },
            gaze: GazeTuning::fallback(),
            secondary: SecondaryTuning::fallback(),
            footsteps: FootstepTuning {
                dust: true,
                puffs: 6,
                radius_m: 0.05,
                grow: 3.0,
                life_s: 0.7,
                rise_mps: 0.3,
                spread_mps: 0.6,
                drag_per_s: 2.5,
                ankle_height_m: 0.13,
                rock_slope_deg: 35.0,
            },
        }
    }

    /// Clip time (s) of a fractional key (keys start at frame 1: key k is at (k + 1) / rate).
    pub fn key_time(&self, key: f32) -> f32 {
        (key + 1.0) / self.key_rate_hz
    }

    /// The speed (m/s) a cycle was authored for: stride / loop time.
    pub fn authored_speed(&self, cycle: &CycleTuning) -> f32 {
        cycle.stride_m / self.loop_seconds(cycle.first_key, cycle.last_key).max(f32::EPSILON)
    }

    /// Seconds per loop of keys `first..last`.
    pub fn loop_seconds(&self, first: u32, last: u32) -> f32 {
        crate::utils::math::cast::u32_to_f32(last.saturating_sub(first)) / self.key_rate_hz
    }
}

fn bad(errors: &mut Vec<WorldDataError>, what: &str) {
    errors.push(WorldDataError::BadNumber { what: what.to_owned() });
}

fn check_range(errors: &mut Vec<WorldDataError>, what: &str, (a, b): (f32, f32)) {
    if !(a.is_finite() && b.is_finite() && a >= 0.0 && b > a) {
        bad(errors, what);
    }
}

fn check_keys(errors: &mut Vec<WorldDataError>, what: &str, (a, b): (u32, u32)) {
    if b <= a {
        bad(errors, what);
    }
}

impl CharacterTuning {
    fn validate_cycles(&self, e: &mut Vec<WorldDataError>) {
        if self.cycles.is_empty() || self.cycles.len() > MAX_CYCLES {
            bad(e, "cycles: 1 to 6 locomotion cycles");
        }
        let mut last_speed = 0.0;
        let mut last_window = (f32::NEG_INFINITY, f32::NEG_INFINITY);
        for (index, cycle) in self.cycles.iter().enumerate() {
            let what = &cycle.name;
            if cycle.clip.trim().is_empty() {
                e.push(WorldDataError::Missing { what: format!("{what}: a clip name") });
            }
            check_keys(e, &format!("{what}: last_key after first_key"), (cycle.first_key, cycle.last_key));
            if !(cycle.stride_m.is_finite() && cycle.stride_m > 0.0) {
                bad(e, &format!("{what}.stride_m"));
            }
            if cycle.contacts.iter().any(|contact| !(0.0..1.0).contains(&contact.phase)) {
                bad(e, &format!("{what}.contacts: phases in [0, 1)"));
            }
            if !(cycle.max_rate.is_finite() && cycle.max_rate >= 1.0) {
                bad(e, &format!("{what}.max_rate: at least 1"));
            }
            let speed = self.authored_speed(cycle);
            if speed <= last_speed {
                bad(e, &format!("{what}: cycles ordered by authored speed (stride / loop time)"));
            }
            last_speed = speed;
            if index + 1 < self.cycles.len() {
                check_range(e, &format!("{what}.hand_over_mps"), cycle.hand_over_mps);
                if cycle.hand_over_mps.0 < last_window.1 {
                    bad(e, &format!("{what}.hand_over_mps: windows in speed order, not overlapping"));
                }
                last_window = cycle.hand_over_mps;
            }
        }
    }

    fn validate_layers(&self, e: &mut Vec<WorldDataError>) {
        let ik = &self.foot_ik;
        check_range(e, "foot_ik.contact_m", ik.contact_m);
        for (what, value) in [
            ("foot_ik.ray_up_m", ik.ray_up_m),
            ("foot_ik.ray_down_m", ik.ray_down_m),
            ("foot_ik.max_raise_m", ik.max_raise_m),
            ("foot_ik.max_drop_m", ik.max_drop_m),
            ("foot_ik.max_pelvis_drop_m", ik.max_pelvis_drop_m),
            ("foot_ik.foot_half_life_s", ik.foot_half_life_s),
            ("foot_ik.pelvis_half_life_s", ik.pelvis_half_life_s),
        ] {
            if !(value.is_finite() && value > 0.0) {
                bad(e, what);
            }
        }
        if !(ik.max_tilt_deg.is_finite() && (0.0..=60.0).contains(&ik.max_tilt_deg)) {
            bad(e, "foot_ik.max_tilt_deg: 0..=60");
        }
        if !(1..=8).contains(&ik.passes) {
            bad(e, "foot_ik.passes: 1..=8");
        }
        let f = &self.footsteps;
        if f.puffs > 32 || ![f.radius_m, f.grow, f.life_s].iter().all(|v| v.is_finite() && *v > 0.0) {
            bad(e, "footsteps: puffs <= 32, radius_m / grow / life_s > 0");
        }
        if ![f.rise_mps, f.spread_mps, f.drag_per_s, f.ankle_height_m, f.rock_slope_deg]
            .iter()
            .all(|v| v.is_finite() && *v >= 0.0)
        {
            bad(e, "footsteps: speeds, drag, ankle height and rock slope >= 0");
        }
        for problem in self.gaze.problems().into_iter().chain(self.secondary.problems()) {
            bad(e, problem);
        }
    }
}

impl EmbeddedData for CharacterTuning {
    const NAME: &'static str = "character tuning";
    const VERSION: u32 = 1;

    fn embedded_text() -> &'static str {
        CHARACTER_RON
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn validate(&self) -> Vec<WorldDataError> {
        let mut e = Vec::new();
        if !(self.key_rate_hz.is_finite() && self.key_rate_hz > 0.0) {
            bad(&mut e, "key_rate_hz");
        }
        if !(self.model.sole_height_m.is_finite() && self.model.yaw_deg.is_finite()) {
            bad(&mut e, "model");
        }
        for name in self.clips.all() {
            if name.trim().is_empty() {
                e.push(WorldDataError::Missing { what: "a clip name".into() });
            }
        }
        self.validate_cycles(&mut e);
        check_keys(&mut e, "idle: last_key after first_key", (self.idle.first_key, self.idle.last_key));
        let l = &self.locomotion;
        check_range(&mut e, "locomotion.idle_to_walk_mps", l.idle_to_walk_mps);
        if self.cycles.first().is_some_and(|first| first.hand_over_mps.0 < l.idle_to_walk_mps.1) {
            bad(&mut e, "locomotion: the first hand-over starts before idle_to_walk_mps ends");
        }
        if !(0.0..=1.0).contains(&l.crouch_walk_mix) {
            bad(&mut e, "locomotion.crouch_walk_mix: 0..=1");
        }
        let p = &self.poses;
        check_keys(&mut e, "poses.crouch_keys", p.crouch_keys);
        check_keys(&mut e, "poses.air_keys", p.air_keys);
        check_keys(&mut e, "poses.land_down_keys", p.land_down_keys);
        check_keys(&mut e, "poses.land_up_keys", p.land_up_keys);
        for (what, value) in [
            ("poses.air_tuck_rising", p.air_tuck_rising),
            ("poses.air_tuck_falling", p.air_tuck_falling),
            ("poses.land_min_weight", p.land_min_weight),
        ] {
            if !(0.0..=1.0).contains(&value) {
                bad(&mut e, &format!("{what}: 0..=1"));
            }
        }
        let fade = &self.self_fade;
        if !(0.0..=1.0).contains(&fade.hide_below)
            || !(0.0..=1.0).contains(&fade.show_above)
            || fade.show_above < fade.hide_below
        {
            bad(&mut e, "self_fade: 0 <= hide_below <= show_above <= 1");
        }
        check_range(
            &mut e,
            "poses.land_min_speed_mps .. land_full_speed_mps",
            (p.land_min_speed_mps, p.land_full_speed_mps),
        );
        for (what, value) in [
            ("poses.land_duration_s", p.land_duration_s),
            ("blend.air_half_life_s", self.blend.air_half_life_s),
            ("blend.crouch_time_s", self.blend.crouch_time_s),
        ] {
            if !(value.is_finite() && value > 0.0) {
                bad(&mut e, what);
            }
        }
        self.validate_layers(&mut e);
        e
    }

    fn fallback() -> Option<Self> {
        Some(Self::fallback())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_file_is_valid_and_matches_the_fallback() {
        let tuning = CharacterTuning::embedded().unwrap_or_else(|errors| panic!("{errors}"));
        assert_eq!(tuning, CharacterTuning::fallback(), "keep fallback() in sync with character.ron");
        // Slow walk: 32 keys = 1.3333 s; key 0 is at 1/24 s. The new cycles play at the game's speeds.
        let slow = &tuning.cycles[0];
        assert!((tuning.loop_seconds(slow.first_key, slow.last_key) - 4.0 / 3.0).abs() < 1e-6);
        for (name, speed) in [("walk", 1.5), ("run", 4.0), ("sprint", 6.5)] {
            let cycle = tuning.cycles.iter().find(|c| c.name == name).expect(name);
            // Measured on the skinned soles: within 4 % of the game speed (the playback rate covers it).
            assert!(
                (tuning.authored_speed(cycle) / speed - 1.0).abs() < 0.04,
                "{name}: {}",
                tuning.authored_speed(cycle)
            );
        }
        assert!((tuning.key_time(0.0) - 1.0 / 24.0).abs() < 1e-7);
        assert!((tuning.key_time(32.0) - 1.375).abs() < 1e-6, "the walk's last key");
    }

    #[test]
    fn bad_values_are_reported() {
        let mut t = CharacterTuning::fallback();
        t.cycles[0].stride_m = 0.0;
        t.cycles[2].contacts[0].phase = 1.0;
        t.cycles[1].hand_over_mps = (0.2, 0.1);
        t.cycles[3].max_rate = 0.5;
        t.poses.crouch_keys = (8, 8);
        t.clips.idle = " ".into();
        t.foot_ik.passes = 0;
        t.foot_ik.contact_m = (0.1, 0.05);
        let errors: Vec<String> = t.validate().iter().map(ToString::to_string).collect();
        for expected in [
            "walk_slow.stride_m",
            "jog.contacts",
            "walk.hand_over_mps",
            "run.max_rate",
            "crouch_keys",
            "missing a clip name",
            "foot_ik.passes",
            "foot_ik.contact_m",
        ] {
            assert!(errors.iter().any(|e| e.contains(expected)), "{expected} not in {errors:?}");
        }
    }
}
