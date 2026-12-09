//! Health and damage (planned).

use bevy::prelude::*;

/// Order: apply damage to a target.
#[derive(Message, Debug, Clone, Copy)]
#[expect(dead_code, reason = "planned order: combat is not built yet (architecture PLANNED_EVENTS)")]
pub struct DealDamageRequested {
    pub target: Entity,
    pub amount: f32,
    pub source: Option<Entity>,
}

/// Fact: an entity's health changed.
#[derive(Message, Debug, Clone, Copy)]
#[expect(dead_code, reason = "planned fact: combat is not built yet (architecture PLANNED_EVENTS)")]
pub struct HealthChanged {
    pub entity: Entity,
    pub old: f32,
    pub new: f32,
}

/// Fact: an entity died.
#[derive(Message, Debug, Clone, Copy)]
#[expect(dead_code, reason = "planned fact: combat is not built yet (architecture PLANNED_EVENTS)")]
pub struct EntityDied {
    pub entity: Entity,
    pub killer: Option<Entity>,
}
