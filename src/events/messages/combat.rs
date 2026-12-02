//! Health and damage (planned).

use bevy::prelude::*;

/// Order: apply damage to a target.
#[derive(Message, Debug, Clone, Copy)]
pub struct DealDamageRequested {
    pub target: Entity,
    pub amount: f32,
    pub source: Option<Entity>,
}

/// Fact: an entity's health changed.
#[derive(Message, Debug, Clone, Copy)]
pub struct HealthChanged {
    pub entity: Entity,
    pub old: f32,
    pub new: f32,
}

/// Fact: an entity died.
#[derive(Message, Debug, Clone, Copy)]
pub struct EntityDied {
    pub entity: Entity,
    pub killer: Option<Entity>,
}
