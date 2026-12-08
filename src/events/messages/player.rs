//! Player lifecycle and movement modes (the camera has its own area: `camera.rs`).

use bevy::prelude::*;

/// Order: spawn a player at a position.
#[derive(Message, Debug, Clone, Copy)]
pub struct SpawnPlayerRequested {
    pub position: Vec3,
}

/// Order: put a player at a world transform instantly (region entry, local-teleport arrival, respawn, save load,
/// debug). The handler (in `logic::player`) moves the body through the character controller: it resets velocity
/// and the controller state so nothing carries over, then sends [`PlayerPlaced`]. Senders never write the
/// player's `Transform` themselves. Not the world's `LocalTeleportRequested` (that one picks a teleport point and
/// is refused or completed by `logic::world`; the world presentation then sends this order with the point's `at`).
#[derive(Message, Debug, Clone, Copy)]
pub struct PlacePlayerRequested {
    pub player: Entity,
    pub at: Transform,
}

/// Fact: a player was placed by [`PlacePlayerRequested`].
#[derive(Message, Debug, Clone, Copy)]
pub struct PlayerPlaced {
    pub player: Entity,
    pub at: Transform,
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
