//! The fallback level: a floor and boxes (`assets/config/lighting.ron`), spawned only when the game is entered
//! WITHOUT a region (the region could not be entered, e.g. its manifest is missing). Regions bring their own
//! ground and sky (`scene/world/regions`), so a normal game never shows this; it exists so the screen is never
//! empty.

use bevy::prelude::*;

use crate::events::messages::ui::ShowNotification;
use crate::logic::world::{CurrentRegion, RegionArrivalSet};
use crate::scene::world::regions::RegionVisuals;
use crate::sdk::schedule::AppState;
use crate::sdk::world::config::FallbackSceneConfig;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::InGame), spawn_test_level.after(RegionArrivalSet).run_if(no_region));
}

/// Run condition: `InGame` was entered but no region was (see the module doc).
pub fn no_region(current: Res<CurrentRegion>) -> bool {
    current.visit().is_none()
}

fn spawn_test_level(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    config: Res<FallbackSceneConfig>,
    visuals: Res<RegionVisuals>,
    mut notes: MessageWriter<ShowNotification>,
) {
    warn!("in game without a region: showing the fallback level");
    notes.write(ShowNotification {
        text: "No region could be entered: showing the test level".to_owned(),
        seconds: visuals.feedback.notification_secs,
    });
    let level = &config.fallback_level;
    let material = materials.add(Color::srgb_from_array(level.color));
    let scoped = DespawnOnExit(AppState::InGame);
    // No `RenderLayers` = layer 0, rendered by the world camera.
    let floor = meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(level.floor_half_size_m)));
    commands.spawn((Name::new("Floor"), Mesh3d(floor), MeshMaterial3d(material.clone()), scoped.clone()));
    for (index, cube) in level.boxes.iter().enumerate() {
        commands.spawn((
            Name::new(format!("Box {index}")),
            Mesh3d(meshes.add(Cuboid::from_size(Vec3::from_array(cube.size_m)))),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(Vec3::from_array(cube.position)),
            scoped.clone(),
        ));
    }
}
