//! Effect spawning through `sdk::render::vfx`.
//!
//! The single handler of `ParticleBurstRequested` (front-end keyframes). The effect itself is a
//! STUB in the sdk wrapper (no particles yet).

use bevy::prelude::*;

use crate::events::messages::frontend::ParticleBurstRequested;
use crate::sdk::render::vfx::{BurstKind, spawn_particle_burst};
use crate::sdk::schedule::GameSet;

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        spawn_requested_bursts
            .in_set(GameSet::Presentation)
            .run_if(on_message::<ParticleBurstRequested>),
    );
}

fn spawn_requested_bursts(mut commands: Commands, mut requests: MessageReader<ParticleBurstRequested>) {
    for request in requests.read() {
        spawn_particle_burst(&mut commands, BurstKind::VisorSparks, request.at);
    }
}
