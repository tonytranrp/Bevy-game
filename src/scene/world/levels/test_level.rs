//! The demo level: a floor and two boxes.

use bevy::prelude::*;

use crate::sdk::schedule::AppState;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::InGame), spawn_test_level);
}

fn spawn_test_level(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let floor = meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(10.0)));
    let cube = meshes.add(Cuboid::new(2.0, 0.5, 1.0));
    let material = materials.add(Color::WHITE);
    let scoped = DespawnOnExit(AppState::InGame);

    // No `RenderLayers` = layer 0, rendered by the world camera.
    commands.spawn((Name::new("Floor"), Mesh3d(floor), MeshMaterial3d(material.clone()), scoped.clone()));
    commands.spawn((
        Name::new("Box low"),
        Mesh3d(cube.clone()),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(0.0, 0.25, -3.0),
        scoped.clone(),
    ));
    commands.spawn((
        Name::new("Box high"),
        Mesh3d(cube),
        MeshMaterial3d(material),
        Transform::from_xyz(0.75, 1.75, 0.0),
        scoped,
    ));
}
