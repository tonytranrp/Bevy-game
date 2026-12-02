//! Player lifecycle, movement modes and camera.

use bevy::prelude::*;

/// Order: spawn a player at a position.
#[derive(Message, Debug, Clone, Copy)]
pub struct SpawnPlayerRequested {
    pub position: Vec3,
}

/// Order: move a player instantly (respawn, portals, debug).
#[derive(Message, Debug, Clone, Copy)]
pub struct TeleportRequested {
    pub player: Entity,
    pub position: Vec3,
}

/// Order: change the field of view by `steps` (> 0 zooms in).
#[derive(Message, Debug, Clone, Copy)]
pub struct FovStepRequested {
    pub player: Entity,
    pub steps: f32,
}

/// Fact: a player entity now exists.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlayerSpawned {
    pub player: Entity,
}

/// Fact: a player entity was removed.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlayerDespawned {
    pub player: Entity,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum MovementMode {
    #[default]
    Idle,
    Walk,
    Sprint,
    Crouch,
    Air,
}

/// Fact: the player started walking, sprinting, stopped, ...
#[derive(Message, Debug, Clone, Copy)]
pub struct MovementModeChanged {
    pub player: Entity,
    pub from: MovementMode,
    pub to: MovementMode,
}

/// Fact: the player left the ground by jumping.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlayerJumped {
    pub player: Entity,
}

/// Fact: the player touched the ground again.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlayerLanded {
    pub player: Entity,
    pub impact_speed: f32,
}

/// Fact: the world field of view changed.
#[derive(Message, Debug, Clone, Copy)]
pub struct FovChanged {
    pub player: Entity,
    pub fov_degrees: f32,
}
