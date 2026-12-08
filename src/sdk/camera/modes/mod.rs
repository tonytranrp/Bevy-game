//! Camera modes: one pure `solve` per mode, from [`RigInput`] (+ the mode's own state) to a
//! [`RigFrame`]. No ECS access anywhere in this folder.
//!
//! REAL in Phase 1: [`orbit`] (`ThirdPersonOrbit`), [`fixed`], [`dev_free`], [`aim`] (maths complete,
//! used while the Aim action is held). STUB (pure maths tested, no virtual camera spawns them yet):
//! [`interaction`], [`authored`], [`inspect`], [`cinematic`], [`traversal`], [`framing`], [`photo`]
//! (photo = settings slot; its order is refused).

pub mod aim;
pub mod dev_free;
pub mod fixed;
pub mod orbit;

/// The Phase 2/3 stub modes (files stay in this folder; grouped here so one lint expectation covers
/// exactly them and not the real modes).
#[cfg_attr(not(test), expect(dead_code, reason = "Phase 2/3 stub modes: pure maths unit-tested now, wired when their feature lands"))]
mod stubs {
    #[path = "../authored.rs"]
    pub mod authored;
    #[path = "../cinematic.rs"]
    pub mod cinematic;
    #[path = "../framing.rs"]
    pub mod framing;
    #[path = "../inspect.rs"]
    pub mod inspect;
    #[path = "../interaction.rs"]
    pub mod interaction;
    #[path = "../photo.rs"]
    pub mod photo;
    #[path = "../traversal.rs"]
    pub mod traversal;
}

pub use stubs::{authored, cinematic, framing, inspect, interaction, photo, traversal};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::config::CameraTuning;
use super::input::RigInput;
use super::pose::{CameraPose, RigFrame};

pub use orbit::{OrbitState, ShoulderSide};

/// Which mode a virtual camera runs (the data-free name, used by orders, facts and config).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Reflect)]
pub enum CameraModeKind {
    ThirdPersonOrbit,
    Aim,
    Interaction,
    AuthoredShot,
    Inspect,
    Cinematic,
    Traversal,
    Framing,
    Fixed,
    DevFree,
    Photo,
}

impl CameraModeKind {
    /// Every mode.
    #[cfg(any(test, feature = "dev"))]
    pub const ALL: [Self; 11] = [
        Self::ThirdPersonOrbit,
        Self::Aim,
        Self::Interaction,
        Self::AuthoredShot,
        Self::Inspect,
        Self::Cinematic,
        Self::Traversal,
        Self::Framing,
        Self::Fixed,
        Self::DevFree,
        Self::Photo,
    ];

    /// Parses a mode name (any case, `_` and `-` ignored): `orbit` and `third_person_orbit` both work.
    #[cfg(any(test, feature = "dev"))]
    pub fn parse(text: &str) -> Option<Self> {
        let key: String = text.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
        match key.as_str() {
            "orbit" | "thirdperson" | "thirdpersonorbit" => Some(Self::ThirdPersonOrbit),
            "free" | "devfree" => Some(Self::DevFree),
            other => Self::ALL.into_iter().find(|kind| format!("{kind:?}").to_ascii_lowercase() == other),
        }
    }
}

/// Player view preferences the modes read (from `CameraSettings`, comfort applied).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewPrefs {
    /// Vertical FOV of the explore camera (degrees).
    pub fov_deg: f32,
    /// Look smoothing on (rotation springs).
    pub smooth_look: bool,
    /// Auto-recenter while moving (off with reduce motion).
    pub auto_recenter: bool,
}

/// What a mode solved this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModeOutput {
    pub frame: RigFrame,
    /// Follow smoothing applies (orbit-like modes); free cameras are exact.
    pub smoothed: bool,
    /// The boom is swept against the world.
    pub collides: bool,
}

/// One virtual camera's mode with its state.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(not(test), expect(dead_code, reason = "the Phase 2/3 stub modes' variants are built by tests only until their features land"))]
pub enum CameraMode {
    ThirdPersonOrbit(OrbitState),
    Aim(aim::AimState),
    Interaction(interaction::PushIn),
    AuthoredShot(authored::AuthoredShot),
    Inspect(inspect::InspectState),
    Cinematic(cinematic::CinematicPlayback),
    Traversal(traversal::TraversalState),
    Framing(framing::FramingState),
    Fixed(fixed::FixedShot),
    DevFree(dev_free::DevFreeState),
    Photo(photo::PhotoState),
}

impl CameraMode {
    pub fn kind(&self) -> CameraModeKind {
        match self {
            Self::ThirdPersonOrbit(_) => CameraModeKind::ThirdPersonOrbit,
            Self::Aim(_) => CameraModeKind::Aim,
            Self::Interaction(_) => CameraModeKind::Interaction,
            Self::AuthoredShot(_) => CameraModeKind::AuthoredShot,
            Self::Inspect(_) => CameraModeKind::Inspect,
            Self::Cinematic(_) => CameraModeKind::Cinematic,
            Self::Traversal(_) => CameraModeKind::Traversal,
            Self::Framing(_) => CameraModeKind::Framing,
            Self::Fixed(_) => CameraModeKind::Fixed,
            Self::DevFree(_) => CameraModeKind::DevFree,
            Self::Photo(_) => CameraModeKind::Photo,
        }
    }

    /// Pure apart from the mode's own state: one frame.
    pub fn solve(&mut self, input: &RigInput, tuning: &CameraTuning, prefs: ViewPrefs) -> ModeOutput {
        match self {
            Self::ThirdPersonOrbit(state) => state.solve(input, &tuning.orbit, prefs),
            Self::Aim(state) => state.solve(input, tuning),
            Self::Interaction(state) => free_output(state.solve(input.dt)),
            Self::AuthoredShot(shot) => free_output(shot.pose()),
            Self::Inspect(state) => state.solve(input, tuning),
            Self::Cinematic(playback) => free_output(playback.advance(input.dt)),
            Self::Traversal(state) => state.solve(input, tuning, prefs),
            Self::Framing(state) => state.solve(input, tuning, prefs),
            Self::Fixed(shot) => ModeOutput { frame: shot.frame(prefs.fov_deg), smoothed: false, collides: false },
            Self::DevFree(state) => ModeOutput { frame: state.solve(input, tuning.dev_free, prefs.fov_deg), smoothed: false, collides: false },
            Self::Photo(state) => ModeOutput { frame: state.frame(), smoothed: false, collides: false },
        }
    }

    /// Called when this camera becomes the live one: modes that share the player's view direction (orbit,
    /// aim, traversal, framing) take it over from `previous`; the dev free camera starts where `previous`
    /// was. Fixed shots, cinematics and authored shots keep their own pose.
    pub fn take_over(&mut self, previous: &CameraPose, tuning: &CameraTuning) {
        let (yaw, pitch) = previous.yaw_pitch();
        match self {
            Self::ThirdPersonOrbit(state) => state.take_view(yaw, pitch, &tuning.orbit),
            Self::Aim(state) => state.take_view(yaw, pitch, tuning),
            Self::Traversal(state) => state.orbit.take_view(yaw, pitch, &tuning.orbit),
            Self::Framing(state) => state.orbit.take_view(yaw, pitch, &tuning.orbit),
            Self::DevFree(state) => *state = dev_free::DevFreeState::from_pose(previous),
            Self::Interaction(_)
            | Self::AuthoredShot(_)
            | Self::Inspect(_)
            | Self::Cinematic(_)
            | Self::Fixed(_)
            | Self::Photo(_) => {}
        }
    }
}

/// A finished pose as a free frame (no smoothing, no collision).
fn free_output(pose: CameraPose) -> ModeOutput {
    ModeOutput { frame: RigFrame::free(pose.position, pose.rotation, pose.fov_deg), smoothed: false, collides: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_mode_names() {
        assert_eq!(CameraModeKind::parse("orbit"), Some(CameraModeKind::ThirdPersonOrbit));
        assert_eq!(CameraModeKind::parse("Third_Person_Orbit"), Some(CameraModeKind::ThirdPersonOrbit));
        assert_eq!(CameraModeKind::parse("dev-free"), Some(CameraModeKind::DevFree));
        assert_eq!(CameraModeKind::parse("FIXED"), Some(CameraModeKind::Fixed));
        assert_eq!(CameraModeKind::parse("aim"), Some(CameraModeKind::Aim));
        assert_eq!(CameraModeKind::parse("selfie"), None);
        for kind in CameraModeKind::ALL {
            assert_eq!(CameraModeKind::parse(&format!("{kind:?}")), Some(kind));
        }
    }

    #[test]
    fn every_mode_solves_finite_and_reports_its_kind() {
        let tuning = CameraTuning::fallback();
        let prefs = ViewPrefs { fov_deg: 60.0, smooth_look: true, auto_recenter: true };
        let input = RigInput { dt: 0.016, look: Vec2::new(0.01, 0.0), ..default() };
        for mut mode in all_modes(&tuning) {
            let kind = mode.kind();
            let out = mode.solve(&input, &tuning, prefs);
            assert!(out.frame.is_finite() && out.frame.compose().is_finite(), "{kind:?}");
            mode.take_over(&CameraPose::default(), &tuning);
            assert!(mode.solve(&input, &tuning, prefs).frame.compose().is_finite(), "{kind:?} after take-over");
        }
        let kinds: Vec<CameraModeKind> = all_modes(&tuning).iter().map(CameraMode::kind).collect();
        assert_eq!(kinds, CameraModeKind::ALL.to_vec(), "one sample per kind, in order");
    }

    /// One instance of every mode.
    pub(crate) fn all_modes(tuning: &CameraTuning) -> Vec<CameraMode> {
        let pose = CameraPose { position: Vec3::new(0.0, 2.0, 4.0), ..default() };
        vec![
            CameraMode::ThirdPersonOrbit(OrbitState::new(0.0, -0.2, 3.5, ShoulderSide::Right)),
            CameraMode::Aim(aim::AimState::new(0.0, 0.0)),
            CameraMode::Interaction(interaction::PushIn::new(pose, Vec3::ZERO, 1.6, 50.0, 0.4)),
            CameraMode::AuthoredShot(authored::AuthoredShot { position: Vec3::new(3.0, 2.0, 3.0), look_at: Vec3::ZERO, fov_deg: 40.0 }),
            CameraMode::Inspect(inspect::InspectState::new(Vec3::Y, 0.7)),
            CameraMode::Cinematic(cinematic::CinematicPlayback::new(cinematic::CinematicTrack::hold(pose))),
            CameraMode::Traversal(traversal::TraversalState::new(OrbitState::new(0.0, -0.2, 3.5, ShoulderSide::Right))),
            CameraMode::Framing(framing::FramingState::new(OrbitState::new(0.0, -0.2, 3.5, ShoulderSide::Right))),
            CameraMode::Fixed(fixed::FixedShot { position: Vec3::new(1.0, 5.0, 1.0), yaw_deg: 10.0, pitch_deg: -20.0 }),
            CameraMode::DevFree(dev_free::DevFreeState::from_pose(&pose)),
            CameraMode::Photo(photo::PhotoState::from_pose(&pose, tuning)),
        ]
    }
}
