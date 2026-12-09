//! Instant world events on one entity.
//!
//! - `TeleportPadEntered`: triggered on a teleport pad entity when the player steps on it (the scene /
//!   physics sensor sends it); `logic::world::unlocks` unlocks the pad's point once.
//! - `ResourceNodeDepleted` / `ResourceNodeRespawned`: triggered on a resource node entity by
//!   `logic::chemistry` (presentation hides / shows the node).

use bevy::prelude::*;

/// The player stepped on the teleport pad `entity`.
#[derive(EntityEvent, Debug, Clone, Copy)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct TeleportPadEntered {
    pub entity: Entity,
    /// Who stepped on it.
    pub by: Entity,
}

/// The resource node `entity` was emptied.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct ResourceNodeDepleted {
    pub entity: Entity,
}

/// The resource node `entity` is full again.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct ResourceNodeRespawned {
    pub entity: Entity,
}
