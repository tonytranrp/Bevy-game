//! Game camera orders and facts (`Design/GAME-Camera.md` s8).
//!
//! Every order has exactly one handler, in `logic/camera/orders.rs`:
//! - `CameraModeRequested` (REAL: orbit, aim, fixed, dev free; other modes refused until they exist),
//! - `CameraCutRequested`, `CameraShakeRequested`, `CameraImpulseRequested`, `CameraProfileRequested` (REAL),
//! - `CameraInteractionRequested`, `CinematicRequested`, `CameraPresetRequested`, `PhotoModeRequested`
//!   (refused with `CameraRequestRefused` until Phase 2 / 3 builds them).
//!
//! Per-frame values (look delta, pivot, distance) are components (`RigInput`, `CameraBrain`), never
//! messages.

use bevy::prelude::*;

use crate::sdk::camera::{CameraModeKind, RenderProfileKind};

/// Order: show this camera mode (orbit = back to the default rules). `spot` picks a fixed spot of
/// `camera.ron` for `Fixed`.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct CameraModeRequested {
    pub mode: CameraModeKind,
    pub spot: Option<usize>,
}

/// Order: cut (no blend) on the next frame: springs reset, TAA history reset, short settle.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraCutRequested;

/// Order: add shake trauma (0..=1).
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct CameraShakeRequested {
    pub trauma: f32,
}

/// Order: a one-shot camera kick (degrees of yaw and pitch).
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct CameraImpulseRequested {
    pub yaw_deg: f32,
    pub pitch_deg: f32,
}

/// Order: the interaction camera for `kind` (a key of `camera.ron` `interactions`), aimed at `target`.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct CameraInteractionRequested {
    pub kind: String,
    pub target: Entity,
}

/// Order: play a cinematic camera track.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct CinematicRequested {
    pub track: String,
}

/// Order: blend to a zone camera preset (a key of `camera.ron` `presets`).
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct CameraPresetRequested {
    pub preset: String,
}

/// Order: render with this graphics preset.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraProfileRequested {
    pub profile: RenderProfileKind,
}

/// Order: enter (`true`) or leave photo mode.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhotoModeRequested {
    pub enter: bool,
}

/// Fact: the shown camera mode changed (`from` is `None` for the first camera).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraModeChanged {
    pub from: Option<CameraModeKind>,
    pub to: CameraModeKind,
}

/// Fact: the camera cut (teleport, region travel, `CameraCutRequested`).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraCutHappened;

/// Fact: a blend between cameras ended; `to` is now fully shown.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraBlendFinished {
    pub to: CameraModeKind,
}

/// Fact: an interaction camera blended back (Phase 2).
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct CameraInteractionFinished {
    pub kind: String,
}

/// Fact: a cinematic ended and control is back (Phase 3).
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct CinematicFinished {
    pub track: String,
}

/// Fact: something started blocking the camera boom (it was pulled in by `pulled_in_m`), or stopped
/// (`pulled_in_m` = 0). Sent on change only.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct CameraObstructed {
    pub obstructed: bool,
    pub pulled_in_m: f32,
}

/// Fact: a camera order was refused (`request` = the order's name).
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct CameraRequestRefused {
    pub request: &'static str,
    pub reason: String,
}
