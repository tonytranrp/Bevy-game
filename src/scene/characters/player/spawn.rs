//! Spawns the player when the game starts: the body with its gameplay input context and a placeholder
//! capsule the size of the camera's target capsule (`camera.ron` `collision.target_*`), so the
//! third-person camera has something to look at until the animated Sentinel is wired in.

use bevy::color::palettes::tailwind;
use bevy::prelude::*;

use crate::events::messages::player::PlayerSpawned;
use crate::logic::player::Player;
use crate::sdk::camera::CameraTuning;
use crate::sdk::input::{bindings::spawn_gameplay_actions, gameplay_context};
use crate::sdk::schedule::AppState;

/// Placeholder body finish.
const BODY_ROUGHNESS: f32 = 0.55;
const BODY_METALLIC: f32 = 0.4;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::InGame), spawn_player);
}

fn spawn_player(
    mut commands: Commands,
    tuning: Res<CameraTuning>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut spawned: MessageWriter<PlayerSpawned>,
) {
    let radius = tuning.collision.target_radius_m;
    let height = tuning.collision.target_height_m;
    let body = (
        Name::new("Placeholder body"),
        Mesh3d(meshes.add(Capsule3d::new(radius, (height - 2.0 * radius).max(0.0)))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::from(tailwind::TEAL_600),
            perceptual_roughness: BODY_ROUGHNESS,
            metallic: BODY_METALLIC,
            ..default()
        })),
        // Feet at the player's origin.
        Transform::from_xyz(0.0, height / 2.0, 0.0),
    );
    let player = commands
        .spawn((Name::new("Player"), Player, gameplay_context(), Transform::default(), DespawnOnExit(AppState::InGame), children![body]))
        .id();

    spawn_gameplay_actions(&mut commands, player);
    spawned.write(PlayerSpawned { player });
}
