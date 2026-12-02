//! Damage hitting one entity right now (planned).

use bevy::prelude::*;

/// Triggered on the entity that is hit: `commands.trigger(Damage { .. })`.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct Damage {
    pub entity: Entity,
    pub amount: f32,
    pub source: Option<Entity>,
}
