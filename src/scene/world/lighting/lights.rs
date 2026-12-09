//! Lighting of the fallback level (`levels/test_level.rs`): one point light, only when the game was entered
//! without a region. Regions are lit by their sky (sun, moon, atmosphere). Tuning: `assets/config/lighting.ron`.

use bevy::prelude::*;

use crate::logic::world::RegionArrivalSet;
use crate::scene::world::levels::test_level::no_region;
use crate::sdk::assets::embedded;
use crate::sdk::schedule::AppState;
use crate::sdk::world::config::FallbackSceneConfig;

pub fn plugin(app: &mut App) {
    embedded::install::<FallbackSceneConfig>(app);
    app.add_systems(OnEnter(AppState::InGame), spawn_lights.after(RegionArrivalSet).run_if(no_region));
}

fn spawn_lights(mut commands: Commands, config: Res<FallbackSceneConfig>) {
    let light = config.fallback_light;
    commands.spawn((
        Name::new("Key light"),
        PointLight {
            color: Color::srgb_from_array(light.color),
            intensity: light.intensity_lm,
            range: light.range_m,
            shadow_maps_enabled: light.shadows,
            ..default()
        },
        Transform::from_translation(Vec3::from_array(light.position)),
        DespawnOnExit(AppState::InGame),
    ));
}
