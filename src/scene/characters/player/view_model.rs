//! The first-person view model: the player's arm (a placeholder box for now).

use bevy::{camera::visibility::RenderLayers, color::palettes::tailwind, light::NotShadowCaster, prelude::*};

use crate::sdk::camera::layers::VIEW_MODEL_RENDER_LAYER;

/// The right arm, only seen by the view-model camera.
pub fn arm(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> impl Bundle {
    (
        Name::new("Arm"),
        Mesh3d(meshes.add(Cuboid::new(0.1, 0.1, 0.5))),
        MeshMaterial3d(materials.add(Color::from(tailwind::TEAL_200))),
        Transform::from_xyz(0.2, -0.1, -0.25),
        RenderLayers::layer(VIEW_MODEL_RENDER_LAYER),
        // Free-floating arm: shadows would look wrong.
        NotShadowCaster,
    )
}
