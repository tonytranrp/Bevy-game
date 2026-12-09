//! Particle effects facade, STUB (planned on `bevy_hanabi`, not a dependency yet).
//!
//! The game calls [`spawn_particle_burst`]; today it only logs. To make it real: add `bevy_hanabi`
//! to `Cargo.toml` (check its Bevy 0.20 support), add `bevy_hanabi::HanabiPlugin` in `RenderExtrasPlugin`, build one `EffectAsset` (a short radial
//! burst: `SetPositionSphereModifier` + `SetVelocitySphereModifier`, `SpawnerSettings::once`)
//! when the plugin starts, and spawn a `ParticleEffect` at `at` here. Hanabi needs compute
//! shaders (WebGPU only on the web), so keep every hanabi type inside this file.

use bevy::prelude::*;

/// What a burst looks like (placeholder: one look for now).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BurstKind {
    /// Sparks from the Sentinel's visor (front-end title moment and push-in).
    VisorSparks,
}

/// STUB: spawns a one-shot particle burst at `at` (world space). Logs only.
pub fn spawn_particle_burst(_commands: &mut Commands, kind: BurstKind, at: Vec3) {
    debug!("STUB particle burst {kind:?} at {at}");
}
