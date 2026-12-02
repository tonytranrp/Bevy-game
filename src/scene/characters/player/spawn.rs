//! Spawns the player when the game starts.

use bevy::prelude::*;

use crate::events::messages::player::PlayerSpawned;
use crate::logic::player::{FovSettings, Player, PlayerHead};
use crate::scene::characters::player::view_model;
use crate::sdk::camera::rigs::first_person::{view_model_camera, world_camera};
use crate::sdk::input::{bindings::spawn_gameplay_actions, gameplay_context};
use crate::sdk::schedule::AppState;

/// Eye height above the feet, in metres.
const EYE_HEIGHT: f32 = 1.0;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::InGame), spawn_player);
}

fn spawn_player(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut spawned: MessageWriter<PlayerSpawned>,
) {
    let fov = FovSettings::default();
    let arm = view_model::arm(&mut meshes, &mut materials);

    let player = commands
        .spawn((
            Name::new("Player"),
            Player,
            fov,
            gameplay_context(),
            Transform::default(),
            DespawnOnExit(AppState::InGame),
            children![(
                Name::new("Head"),
                PlayerHead,
                Transform::from_xyz(0.0, EYE_HEIGHT, 0.0),
                children![
                    (Name::new("World camera"), world_camera(fov.world_degrees)),
                    (Name::new("View-model camera"), view_model_camera(fov.view_model_degrees)),
                    arm,
                ],
            )],
        ))
        .id();

    spawn_gameplay_actions(&mut commands, player);
    spawned.write(PlayerSpawned { player });
}
