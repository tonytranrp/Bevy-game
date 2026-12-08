//! Demo lighting.

use bevy::{color::palettes::tailwind, prelude::*};

use crate::sdk::schedule::AppState;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::InGame), spawn_lights);
}

fn spawn_lights(mut commands: Commands) {
    commands.spawn((
        Name::new("Key light"),
        PointLight {
            color: Color::from(tailwind::ROSE_300),
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-2.0, 4.0, -0.75),
        DespawnOnExit(AppState::InGame),
    ));
}
