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
    CurrentMovementMode,
    MovementSettings,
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
}

/// The body's velocity this frame (m/s), from movement.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Deref)]
pub struct PlayerVelocity(pub Vec3);

/// Wants to sprint this frame.
#[derive(Component, Debug, Default, Clone, Copy, Deref, DerefMut)]
pub struct WantsSprint(pub bool);

/// Current movement mode (changes are reported with `MovementModeChanged`).
#[derive(Component, Debug, Default, Clone, Copy, Deref)]
pub struct CurrentMovementMode(pub MovementMode);

#[derive(Component, Debug, Clone, Copy)]
pub struct MovementSettings {
    /// Metres per second.
    pub walk_speed: f32,
    /// Metres per second.
    pub sprint_speed: f32,
}

impl Default for MovementSettings {
    fn default() -> Self {
        Self { walk_speed: 4.0, sprint_speed: 7.5 }
    }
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
