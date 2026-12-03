//! The hub's own 3D set dressing: the pedestal under the character. It is lobby-only: it grows in
//! with the lobby UI at the end of the intro cinematic (fade group `LobbyOnly`). Camera, lights and
//! background are shared with the boot screen (`scene/world/frontend`).

use bevy::prelude::*;

use crate::scene::ui::frontend::FadeGroup;
use crate::scene::ui::theme::PEDESTAL;
use crate::sdk::assets::frontend::Group;
use crate::sdk::schedule::AppState;

/// Pedestal size (m) and finish.
const PEDESTAL_RADIUS: f32 = 0.9;
const PEDESTAL_HEIGHT: f32 = 0.06;
const PEDESTAL_ROUGHNESS: f32 = 0.6;
const PEDESTAL_METALLIC: f32 = 0.3;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::MainMenu), spawn_pedestal);
}

fn spawn_pedestal(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Name::new("Pedestal"),
        FadeGroup(Group::LobbyOnly),
        Mesh3d(meshes.add(Cylinder::new(PEDESTAL_RADIUS, PEDESTAL_HEIGHT))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: PEDESTAL,
            perceptual_roughness: PEDESTAL_ROUGHNESS,
            metallic: PEDESTAL_METALLIC,
            ..default()
        })),
        // Top face at y = 0, under the character's feet.
        Transform::from_xyz(0.0, -PEDESTAL_HEIGHT / 2.0, 0.0),
        // Hidden until its group shows it (no full-size flash on the first frame).
        Visibility::Hidden,
        DespawnOnExit(AppState::MainMenu),
    ));
}
