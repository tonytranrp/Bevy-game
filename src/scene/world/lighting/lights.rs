//! Demo lighting.

use bevy::{camera::visibility::RenderLayers, color::palettes::tailwind, prelude::*};

use crate::sdk::camera::layers::{DEFAULT_RENDER_LAYER, VIEW_MODEL_RENDER_LAYER};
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
        // Lights both the world and the view model (the arm).
        RenderLayers::from_layers(&[DEFAULT_RENDER_LAYER, VIEW_MODEL_RENDER_LAYER]),
        DespawnOnExit(AppState::InGame),
    ));
}
