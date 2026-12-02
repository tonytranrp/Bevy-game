//! Interacting with things in the world (planned).

use bevy::prelude::*;

/// Triggered on the object the player used.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct Interacted {
    pub entity: Entity,
    pub by: Entity,
}

/// Triggered on an object when the player starts looking at it.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct FocusGained {
    pub entity: Entity,
    pub by: Entity,
}

/// Triggered on an object when the player stops looking at it.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct FocusLost {
    pub entity: Entity,
    pub by: Entity,
}
