//! `assets/config/character.ron`: the Sentinel's animation tuning (clip names, cycle key ranges, strides
//! and contact phases measured from the clips, blend speeds, pose key ranges). Embedded at compile time and
//! validated through the shared embedded-data helper (`sdk::assets::embedded`, contract C4): an invalid file
//! logs every error, inserts `DataError<CharacterTuning>` and the built-in [`CharacterTuning::fallback`].

use bevy::prelude::*;
use serde::Deserialize;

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

/// Named clips of the glb.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ClipNames {
    pub idle: String,
    pub walk: String,
    pub run: String,
    pub air: String,
    pub land: String,
    pub crouch: String,
    pub left_arm: String,
    pub right_arm: String,
}

impl ClipNames {
    /// Every name, in a fixed order.
    pub fn all(&self) -> [&str; 8] {
        [&self.idle, &self.walk, &self.run, &self.air, &self.land, &self.crouch, &self.left_arm, &self.right_arm]
    }
}

/// A locomotion cycle.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CycleTuning {
    pub first_key: u32,
    pub last_key: u32,
    /// Ground per cycle at the authored speed (m).
    pub stride_m: f32,
    pub contacts: Vec<Contact>,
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
    pub idle_to_walk_mps: (f32, f32),
    pub walk_to_run_mps: (f32, f32),
    pub max_playback: f32,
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

/// `character.ron`.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct CharacterTuning {
    pub version: u32,
    pub key_rate_hz: f32,
    pub model: ModelTuning,
    pub clips: ClipNames,
    pub walk: CycleTuning,
    pub run: CycleTuning,
    pub idle: LoopTuning,
    pub locomotion: LocomotionTuning,
    pub poses: PoseTuning,
    pub self_fade: SelfFadeTuning,
    pub blend: BlendTuning,
}

impl CharacterTuning {
    /// The built-in values (identical to the shipped file; a test keeps them in sync).
    pub fn fallback() -> Self {
        let contacts = |left: f32, right: f32| {
            vec![Contact { phase: left, foot: FootSide::Left }, Contact { phase: right, foot: FootSide::Right }]
        };
        Self {
            version: 1,
            key_rate_hz: 24.0,
            model: ModelTuning { sole_height_m: -0.9514, yaw_deg: 180.0 },
            clips: ClipNames {
                idle: "Leg_Cycle_Idle".into(),
                walk: "Leg_Cycle_Walk".into(),
                run: "Leg_Cycle_Run".into(),
                air: "Leg_Cycle_JumpTuck".into(),
                land: "Leg_Cycle_Land".into(),
                crouch: "Leg_Cycle_Crouch".into(),
                left_arm: "L3_Pose_Relaxed".into(),
                right_arm: "R3_Pose_Relaxed".into(),
            },
            walk: CycleTuning { first_key: 0, last_key: 32, stride_m: 0.715, contacts: contacts(0.0625, 0.5625) },
            run: CycleTuning { first_key: 0, last_key: 20, stride_m: 2.05, contacts: contacts(0.0, 0.5) },
            idle: LoopTuning { first_key: 0, last_key: 48 },
            locomotion: LocomotionTuning {
                idle_to_walk_mps: (0.1, 0.6),
                walk_to_run_mps: (1.2, 2.2),
                max_playback: 3.2,
                crouch_walk_mix: 0.35,
            },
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
        }
    }

    /// Clip time (s) of a fractional key (keys start at frame 1: key k is at (k + 1) / rate).
    pub fn key_time(&self, key: f32) -> f32 {
        (key + 1.0) / self.key_rate_hz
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
        for (what, cycle) in [("walk", &self.walk), ("run", &self.run)] {
            check_keys(&mut e, &format!("{what}: last_key after first_key"), (cycle.first_key, cycle.last_key));
            if !(cycle.stride_m.is_finite() && cycle.stride_m > 0.0) {
                bad(&mut e, &format!("{what}.stride_m"));
            }
            if cycle.contacts.iter().any(|contact| !(0.0..1.0).contains(&contact.phase)) {
                bad(&mut e, &format!("{what}.contacts: phases in [0, 1)"));
            }
        }
        check_keys(&mut e, "idle: last_key after first_key", (self.idle.first_key, self.idle.last_key));
        let l = &self.locomotion;
        check_range(&mut e, "locomotion.idle_to_walk_mps", l.idle_to_walk_mps);
        check_range(&mut e, "locomotion.walk_to_run_mps", l.walk_to_run_mps);
        if l.walk_to_run_mps.0 < l.idle_to_walk_mps.1 {
            bad(&mut e, "locomotion: walk_to_run_mps starts before idle_to_walk_mps ends");
        }
        if !(l.max_playback.is_finite() && l.max_playback >= 1.0) {
            bad(&mut e, "locomotion.max_playback: at least 1");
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
        // Walk: 32 keys = 1.3333 s; key 0 is at 1/24 s.
        assert!((tuning.loop_seconds(tuning.walk.first_key, tuning.walk.last_key) - 4.0 / 3.0).abs() < 1e-6);
        assert!((tuning.key_time(0.0) - 1.0 / 24.0).abs() < 1e-7);
        assert!((tuning.key_time(32.0) - 1.375).abs() < 1e-6, "the walk's last key");
    }

    #[test]
    fn bad_values_are_reported() {
        let mut t = CharacterTuning::fallback();
        t.walk.stride_m = 0.0;
        t.run.contacts[0].phase = 1.0;
        t.locomotion.walk_to_run_mps = (0.2, 0.1);
        t.locomotion.max_playback = 0.5;
        t.poses.crouch_keys = (8, 8);
        t.clips.idle = " ".into();
        let errors: Vec<String> = t.validate().iter().map(ToString::to_string).collect();
        for expected in
            ["walk.stride_m", "run.contacts", "walk_to_run_mps", "max_playback", "crouch_keys", "missing a clip name"]
        {
            assert!(errors.iter().any(|e| e.contains(expected)), "{expected} not in {errors:?}");
        }
    }
}
