//! Player components. Tunable numbers live in settings components, not in systems.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use crate::events::messages::player::MovementMode;

/// The player body: position and yaw (turning left/right).
/// Its `PlayerHead` child holds the pitch (looking up/down) and the cameras.
#[derive(Component, Debug)]
#[require(
    PlayerId,
    MoveIntent,
    LookIntent,
    WantsSprint,
    CurrentMovementMode,
    MovementSettings,
    LookSettings,
    FovSettings,
    PlayerView,
    Transform,
    Visibility
)]
pub struct Player;

/// Which player this is (ready for local multiplayer).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayerId(pub u8);

/// The head: a child of `Player`, rotated only in pitch.
#[derive(Component, Debug)]
#[require(Transform, Visibility)]
pub struct PlayerHead;

/// Query filter for head entities, disjoint from the body (`Player`) query.
pub type HeadFilter = (With<PlayerHead>, Without<Player>);

/// Wanted walk direction this frame: x = right, y = forward, length <= 1.
#[derive(Component, Debug, Default, Clone, Copy, Deref, DerefMut)]
pub struct MoveIntent(pub Vec2);

/// Wanted look change this frame, in mouse pixels (+x = right, +y = down).
#[derive(Component, Debug, Default, Clone, Copy, Deref, DerefMut)]
pub struct LookIntent(pub Vec2);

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

#[derive(Component, Debug, Clone, Copy)]
pub struct LookSettings {
    /// Radians per mouse pixel (x = yaw, y = pitch).
    pub sensitivity: Vec2,
    pub invert_y: bool,
    /// Kept just short of straight up/down to avoid gimbal flips.
    pub pitch_limit: f32,
}

impl Default for LookSettings {
    fn default() -> Self {
        Self {
            sensitivity: Vec2::new(0.003, 0.002),
            invert_y: false,
            pitch_limit: FRAC_PI_2 - 0.01,
        }
    }
}

#[derive(Component, Debug, Clone, Copy)]
#[expect(clippy::struct_field_names, reason = "the shared suffix is the unit; without it every use would hide that the values are degrees")]
pub struct FovSettings {
    pub world_degrees: f32,
    pub min_degrees: f32,
    pub max_degrees: f32,
    /// Degrees per zoom step.
    pub step_degrees: f32,
    /// The view model (arm) keeps a fixed FOV.
    pub view_model_degrees: f32,
}

impl Default for FovSettings {
    fn default() -> Self {
        Self {
            world_degrees: 90.0,
            min_degrees: 20.0,
            max_degrees: 160.0,
            step_degrees: 1.0,
            view_model_degrees: 70.0,
        }
    }
}

/// Useful positions and directions, updated every frame from the body and head.
#[derive(Component, Debug, Clone, Copy)]
#[expect(dead_code, reason = "toolkit API: read by upcoming features (interaction, AI, audio)")]
pub struct PlayerView {
    /// Where the player stands.
    pub feet: Vec3,
    /// Camera position.
    pub eye: Vec3,
    /// Flat walking direction (no pitch).
    pub forward: Vec3,
    /// Where the camera points (with pitch).
    pub aim: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// Radians, turning left/right.
    pub yaw: f32,
    /// Radians, looking up/down.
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
