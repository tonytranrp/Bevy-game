//! The player: a world-model camera, a view-model camera, and the player's arm.
//!
//! The view model (the player's own body) renders on its own `RenderLayers`
//! layer with a fixed FOV, so changing the world FOV never distorts the arm.

use std::f32::consts::FRAC_PI_2;

use bevy::{
    camera::visibility::RenderLayers, color::palettes::tailwind,
    input::mouse::AccumulatedMouseMotion, light::NotShadowCaster, prelude::*,
};

/// Used implicitly by all entities without a `RenderLayers` component.
/// The world model camera and all objects other than the player are on this layer.
pub const DEFAULT_RENDER_LAYER: usize = 0;

/// Used by the view model camera and the player's arm.
pub const VIEW_MODEL_RENDER_LAYER: usize = 1;

const VIEW_MODEL_FOV_DEGREES: f32 = 70.0;
const DEFAULT_WORLD_FOV_DEGREES: f32 = 90.0;
const MIN_WORLD_FOV_DEGREES: f32 = 20.0;
const MAX_WORLD_FOV_DEGREES: f32 = 160.0;
/// Keep pitch just short of straight up/down to avoid gimbal flips.
const PITCH_LIMIT: f32 = FRAC_PI_2 - 0.01;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_view_model)
            .add_systems(Update, (move_player, change_fov));
    }
}

#[derive(Debug, Component)]
pub struct Player;

/// Mouse look sensitivity (x = yaw, y = pitch). A component so it can be
/// made user-configurable at runtime for accessibility.
#[derive(Debug, Component, Deref, DerefMut)]
pub struct CameraSensitivity(Vec2);

impl Default for CameraSensitivity {
    fn default() -> Self {
        Self(Vec2::new(0.003, 0.002))
    }
}

/// Marks the camera that renders the world (variable, player-chosen FOV).
#[derive(Debug, Component)]
pub struct WorldModelCamera;

fn spawn_view_model(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let arm = meshes.add(Cuboid::new(0.1, 0.1, 0.5));
    let arm_material = materials.add(Color::from(tailwind::TEAL_200));

    commands.spawn((
        Player,
        CameraSensitivity::default(),
        Transform::from_xyz(0.0, 1.0, 0.0),
        Visibility::default(),
        children![
            // World model camera: no `RenderLayers`, so it renders layer 0.
            (
                WorldModelCamera,
                Camera3d::default(),
                Projection::from(PerspectiveProjection {
                    fov: DEFAULT_WORLD_FOV_DEGREES.to_radians(),
                    ..default()
                }),
            ),
            // View model camera: fixed FOV, drawn on top of the world.
            (
                Camera3d::default(),
                Camera {
                    order: 1,
                    ..default()
                },
                Projection::from(PerspectiveProjection {
                    fov: VIEW_MODEL_FOV_DEGREES.to_radians(),
                    ..default()
                }),
                RenderLayers::layer(VIEW_MODEL_RENDER_LAYER),
            ),
            // The player's right arm, only seen by the view model camera.
            (
                Mesh3d(arm),
                MeshMaterial3d(arm_material),
                Transform::from_xyz(0.2, -0.1, -0.25),
                RenderLayers::layer(VIEW_MODEL_RENDER_LAYER),
                // Free-floating arm: shadows would look wrong.
                NotShadowCaster,
            ),
        ],
    ));
}

fn move_player(
    accumulated_mouse_motion: Res<AccumulatedMouseMotion>,
    player: Single<(&mut Transform, &CameraSensitivity), With<Player>>,
) {
    let (mut transform, sensitivity) = player.into_inner();
    let delta = accumulated_mouse_motion.delta;
    if delta == Vec2::ZERO {
        return;
    }

    // Mouse delta is already the full motion since last frame, so it is
    // NOT scaled by delta time (unlike analog stick input).
    let delta_yaw = -delta.x * sensitivity.x;
    let delta_pitch = -delta.y * sensitivity.y;

    let (yaw, pitch, roll) = transform.rotation.to_euler(EulerRot::YXZ);
    let yaw = yaw + delta_yaw;
    let pitch = (pitch + delta_pitch).clamp(-PITCH_LIMIT, PITCH_LIMIT);

    transform.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
}

fn change_fov(
    input: Res<ButtonInput<KeyCode>>,
    mut world_model_projection: Single<&mut Projection, With<WorldModelCamera>>,
) {
    // Skill rule: no panics in systems, so bail out instead of `unreachable!`.
    let Projection::Perspective(perspective) = world_model_projection.as_mut() else {
        return;
    };

    if input.pressed(KeyCode::ArrowUp) {
        perspective.fov = (perspective.fov - 1.0_f32.to_radians())
            .max(MIN_WORLD_FOV_DEGREES.to_radians());
    }
    if input.pressed(KeyCode::ArrowDown) {
        perspective.fov = (perspective.fov + 1.0_f32.to_radians())
            .min(MAX_WORLD_FOV_DEGREES.to_radians());
    }
}
