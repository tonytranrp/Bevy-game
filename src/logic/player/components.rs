//! Player components. Tunable numbers live in settings components, not in systems.

use bevy::prelude::*;

use crate::events::messages::player::MovementMode;

/// The player body: position and yaw (the way the Sentinel faces). The third-person camera
/// (`logic/camera`, `sdk/camera`) is a separate entity that follows it.
#[derive(Component, Debug)]
#[require(
    PlayerId,
    MoveIntent,
    LookIntent,
    CameraIntent,
    WantsSprint,
    WantsWalk,
    WantsJump,
    WantsCrouch,
    CurrentMovementMode,
    ReportedMotion,
    MoveBasis,
    PlayerVelocity,
    PlayerView,
    Transform,
    Visibility
)]
pub struct Player;

/// Which player this is (ready for local multiplayer).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayerId(pub u8);

/// Wanted walk direction this frame relative to the camera (`MoveBasis`): x = right, y = forward,
/// length <= 1.
#[derive(Component, Debug, Default, Clone, Copy, Deref, DerefMut)]
pub struct MoveIntent(pub Vec2);

/// Wanted look change this frame, in mouse pixels (+x = right, +y = down). Turns the camera.
#[derive(Component, Debug, Default, Clone, Copy, Deref, DerefMut)]
pub struct LookIntent(pub Vec2);

/// Camera intents this frame (from the gameplay actions).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct CameraIntent {
    /// Zoom steps (> 0 = closer).
    pub zoom: f32,
    /// Held.
    pub aim: bool,
    /// Pressed this frame.
    pub pressed: CameraPresses,
}

/// Camera actions pressed this frame.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CameraPresses {
    pub recenter: bool,
    pub switch_shoulder: bool,
    /// Dev free camera toggle (always false in normal builds).
    pub toggle_free_camera: bool,
}

/// The yaw (radians, 0 = north) the move intent is relative to: the camera's yaw, written by the facing
/// rule (`logic/camera/facing.rs`) before movement.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct MoveBasis {
    pub yaw: f32,
    /// The camera takes the walk input (dev free camera) or owns the view: the body does not move.
    pub locked: bool,
    /// Basis hold (doc 06 s4.3): after a camera cut or while cameras blend, the pre-cut yaw and the stick
    /// direction it was held with; released when the stick drops below 0.1 or turns by more than 8 deg.
    pub hold: Option<(f32, f32)>,
}

/// The body's velocity this frame (m/s), from movement.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Deref)]
pub struct PlayerVelocity(pub Vec3);

/// The walk toggle is on (the walk toggle action flips it): the full stick / any key walks instead of running.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Deref, DerefMut)]
pub struct WantsWalk(pub bool);

/// Wants to sprint this frame.
#[derive(Component, Debug, Default, Clone, Copy, Deref, DerefMut)]
pub struct WantsSprint(pub bool);

/// Current movement mode (changes are reported with `MovementModeChanged`).
#[derive(Component, Debug, Default, Clone, Copy, Deref)]
pub struct CurrentMovementMode(pub MovementMode);

/// The jump button: held now, and pressed since the last read (the press edge, kept until the movement
/// rule hands it to the controller, so a tap shorter than a physics step still jumps).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WantsJump {
    pub held: bool,
    pub pressed: bool,
}

/// The crouch button is held.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Deref, DerefMut)]
pub struct WantsCrouch(pub bool);

/// The player's physics body (a separate entity: `sdk::physics::controller`). The player entity is what is
/// shown and followed (feet + yaw); the body is simulated in fixed steps and the player follows it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerBody(pub Entity);

/// How far below the body's centre the shown feet are (smoothed toward the controller's ground distance).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct BodyFollow {
    pub feet_offset_m: f32,
}

/// The controller's jump and landing counts already reported as `PlayerJumped` / `PlayerLanded`.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ReportedMotion {
    pub jumps: u32,
    pub landings: u32,
}

/// Useful positions and directions, updated every frame after the camera (third person: the eye is
/// the game camera's lens, not a head on the body).
#[derive(Component, Debug, Clone, Copy)]
#[expect(dead_code, reason = "toolkit API: read by upcoming features (interaction, AI, audio)")]
pub struct PlayerView {
    /// Where the player stands.
    pub feet: Vec3,
    /// The game camera's lens (third person).
    pub eye: Vec3,
    /// Flat direction the body faces (no pitch).
    pub forward: Vec3,
    /// Where the camera points (with pitch): the crosshair direction.
    pub aim: Vec3,
    /// The body's right.
    pub right: Vec3,
    pub up: Vec3,
    /// Radians: the body's heading.
    pub yaw: f32,
    /// Radians: the camera's view pitch (+ up).
    pub pitch: f32,
}

impl Default for PlayerView {
    fn default() -> Self {
        Self {
            feet: Vec3::ZERO,
            eye: Vec3::ZERO,
            forward: Vec3::NEG_Z,
            aim: Vec3::NEG_Z,
            right: Vec3::X,
            up: Vec3::Y,
            yaw: 0.0,
            pitch: 0.0,
        }
    }
}
