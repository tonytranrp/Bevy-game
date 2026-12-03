//! The front-end stage around the character: key and rim light (as the old boot preview and hub
//! backdrop) and the background STUB.
//!
//! STUB background: the camera clears to the forest green and the UI backdrop shade
//! (`scene/ui/frontend/backdrop.rs`) darkens the left column. [`FrontEndBackground`] marks where
//! the valley environment (`MenuSceneAssets`) will be spawned; the character will later slide
//! into it from the lobby (see `scene/characters/sentinel/frontend.rs`).

use bevy::prelude::*;

use crate::sdk::schedule::FrontEnd;

/// Key light (front-left).
const KEY_ILLUMINANCE: f32 = 6_000.0;
const KEY_POSITION: Vec3 = Vec3::new(-2.0, 4.0, 3.0);
const KEY_TARGET: Vec3 = Vec3::new(0.0, 1.0, 0.0);
/// Crimson rim light from behind.
const RIM_COLOR: Color = Color::srgb(1.0, 0.25, 0.2);
const RIM_INTENSITY: f32 = 400_000.0;
const RIM_RANGE: f32 = 12.0;
const RIM_POSITION: Vec3 = Vec3::new(1.2, 2.4, -1.8);

/// STUB: where the lobby environment (green valley) goes. Empty for now.
#[derive(Component, Debug)]
pub struct FrontEndBackground;

/// `OnEnter(FrontEnd)`.
pub(super) fn spawn_stage(mut commands: Commands) {
    let scoped = DespawnOnExit(FrontEnd);
    commands.spawn((
        Name::new("Front-end key light"),
        DirectionalLight {
            illuminance: KEY_ILLUMINANCE,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_translation(KEY_POSITION).looking_at(KEY_TARGET, Vec3::Y),
        scoped.clone(),
    ));
    commands.spawn((
        Name::new("Front-end rim light"),
        PointLight {
            color: RIM_COLOR,
            intensity: RIM_INTENSITY,
            range: RIM_RANGE,
            ..default()
        },
        Transform::from_translation(RIM_POSITION),
        scoped.clone(),
    ));
    commands.spawn((
        Name::new("Background (STUB: valley environment later)"),
        FrontEndBackground,
        Transform::default(),
        Visibility::default(),
        scoped,
    ));
}
