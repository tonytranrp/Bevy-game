//! The hub backdrop: camera, lights and a pedestal for the character showcase.

use bevy::prelude::*;

use crate::sdk::schedule::AppState;

/// Camera sits left of the character so the menu has room on the left.
const CAMERA_POSITION: Vec3 = Vec3::new(-1.05, 1.35, 3.6);
const CAMERA_TARGET: Vec3 = Vec3::new(-1.05, 1.05, 0.0);
const BACKGROUND: Color = Color::srgb(0.035, 0.04, 0.055);

#[derive(Component, Debug)]
pub struct HubCamera;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::MainMenu), spawn_hub_backdrop);
}

fn spawn_hub_backdrop(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let scoped = DespawnOnExit(AppState::MainMenu);

    commands.spawn((
        Name::new("Hub camera"),
        HubCamera,
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(BACKGROUND),
            ..default()
        },
        AmbientLight {
            brightness: 120.0,
            ..default()
        },
        Transform::from_translation(CAMERA_POSITION).looking_at(CAMERA_TARGET, Vec3::Y),
        scoped.clone(),
    ));

    // Key light from the front-left, a crimson rim light from behind.
    commands.spawn((
        Name::new("Hub key light"),
        DirectionalLight {
            illuminance: 6_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-2.0, 4.0, 3.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
        scoped.clone(),
    ));
    commands.spawn((
        Name::new("Hub rim light"),
        PointLight {
            color: Color::srgb(1.0, 0.25, 0.2),
            intensity: 400_000.0,
            range: 12.0,
            ..default()
        },
        Transform::from_xyz(1.2, 2.4, -1.8),
        scoped.clone(),
    ));

    commands.spawn((
        Name::new("Pedestal"),
        Mesh3d(meshes.add(Cylinder::new(0.9, 0.06))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.08, 0.085, 0.1),
            perceptual_roughness: 0.6,
            metallic: 0.3,
            ..default()
        })),
        Transform::from_xyz(0.0, -0.03, 0.0),
        scoped,
    ));
}
