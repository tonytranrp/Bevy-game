//! First-person rig: a world camera plus a view-model camera drawn on top.
//! Follows Bevy's `examples/camera/first_person_view_model.rs` (0.20).

use bevy::{camera::visibility::RenderLayers, prelude::*};

use crate::sdk::camera::layers::VIEW_MODEL_RENDER_LAYER;

/// Marks the camera that renders the world (variable, player-chosen FOV).
#[derive(Component, Debug)]
pub struct WorldModelCamera;

/// Marks the camera that renders only the view model (fixed FOV).
#[derive(Component, Debug)]
pub struct ViewModelCamera;

/// World camera: no `RenderLayers`, so it renders layer 0.
pub fn world_camera(fov_degrees: f32) -> impl Bundle {
    (
        WorldModelCamera,
        Camera3d::default(),
        Projection::from(PerspectiveProjection {
            fov: fov_degrees.to_radians(),
            ..default()
        }),
    )
}

/// View-model camera: fixed FOV, renders after (on top of) the world camera.
pub fn view_model_camera(fov_degrees: f32) -> impl Bundle {
    (
        ViewModelCamera,
        Camera3d::default(),
        Camera {
            order: 1,
            ..default()
        },
        Projection::from(PerspectiveProjection {
            fov: fov_degrees.to_radians(),
            ..default()
        }),
        RenderLayers::layer(VIEW_MODEL_RENDER_LAYER),
    )
}
