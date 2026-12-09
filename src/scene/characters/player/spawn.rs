//! Spawns the player when the game starts: the player entity (gameplay input context, feet + yaw, what the
//! camera follows), its physics body (a separate entity, `sdk::physics::controller`), the capsule fallback
//! visual (the size of the camera's target capsule) and, when the rig stage loaded it, the rigged Sentinel
//! (a glTF scene child, raised so its soles are at the player's feet and turned to face the player's
//! forward). The capsule shows until the Sentinel is bound (`sentinel.rs`), and stays if that fails.

use bevy::color::palettes::tailwind;
use bevy::gltf::Gltf;
use bevy::prelude::*;

use crate::events::messages::player::PlayerSpawned;
use crate::logic::character::animation::CharacterAnimation;
use crate::logic::player::Player;
use crate::logic::player::components::{BodyFollow, PlayerBody};
use crate::sdk::animation::config::CharacterTuning;
use crate::sdk::assets::handles::sentinel_rig::SentinelRigAssets;
use crate::sdk::camera::CameraTuning;
use crate::sdk::input::{bindings::spawn_gameplay_actions, gameplay_context};
use crate::sdk::physics::controller::character_body;
use crate::sdk::physics::{CharacterControlConfig, ControllerTuning};
use crate::sdk::schedule::AppState;

/// Placeholder body finish.
const BODY_ROUGHNESS: f32 = 0.55;
const BODY_METALLIC: f32 = 0.4;

/// The capsule fallback visual of a player.
#[derive(Component, Debug, Clone, Copy)]
pub struct FallbackBody;

/// A Sentinel glTF instance spawned for `player` (bound when its scene is ready).
#[derive(Component, Debug, Clone, Copy)]
pub struct SentinelInstance {
    pub player: Entity,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::InGame), spawn_player);
}

/// The model's transform under the player: soles at the player's origin, facing the player's forward.
pub fn model_transform(tuning: &CharacterTuning) -> Transform {
    Transform::from_xyz(0.0, -tuning.model.sole_height_m, 0.0)
        .with_rotation(Quat::from_rotation_y(tuning.model.yaw_deg.to_radians()))
}

fn spawn_player(
    mut commands: Commands,
    camera: Res<CameraTuning>,
    (controller, control, character): (
        Res<ControllerTuning>,
        Option<Res<CharacterControlConfig>>,
        Res<CharacterTuning>,
    ),
    (rig, gltfs): (Option<Res<SentinelRigAssets>>, Res<Assets<Gltf>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut spawned: MessageWriter<PlayerSpawned>,
) {
    let radius = camera.collision.target_radius_m;
    let height = camera.collision.target_height_m;
    let capsule = (
        Name::new("Placeholder body"),
        FallbackBody,
        Mesh3d(meshes.add(Capsule3d::new(radius, (height - 2.0 * radius).max(0.0)))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::from(tailwind::TEAL_600),
            perceptual_roughness: BODY_ROUGHNESS,
            metallic: BODY_METALLIC,
            ..default()
        })),
        // Feet at the player's origin.
        Transform::from_xyz(0.0, height / 2.0, 0.0),
    );
    let scoped = DespawnOnExit(AppState::InGame);
    let feet = Vec3::ZERO;
    let player = commands
        .spawn((
            Name::new("Player"),
            Player,
            CharacterAnimation::default(),
            gameplay_context(),
            Transform::from_translation(feet),
            scoped.clone(),
            children![capsule],
        ))
        .id();
    if let Some(control) = control {
        let body = commands.spawn((character_body(&controller, &control, feet), scoped)).id();
        commands
            .entity(player)
            .insert((PlayerBody(body), BodyFollow { feet_offset_m: controller.body.float_height_m() }));
    } else {
        warn!("player: no character controller configuration (PhysicsPlugin missing); kinematic walk");
    }
    let scene = rig
        .as_deref()
        .and_then(|rig| gltfs.get(&rig.gltf))
        .and_then(|gltf| gltf.default_scene.clone().or_else(|| gltf.scenes.first().cloned()));
    if let Some(scene) = scene {
        commands.spawn((
            Name::new("Sentinel"),
            SentinelInstance { player },
            WorldAssetRoot(scene),
            model_transform(&character),
            ChildOf(player),
        ));
    } else {
        info!("player: the rigged Sentinel is not loaded (stage skipped or failed); showing the capsule");
    }
    spawn_gameplay_actions(&mut commands, player);
    spawned.write(PlayerSpawned { player });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_stands_on_the_feet_and_faces_forward() {
        let tuning = CharacterTuning::fallback();
        let model = model_transform(&tuning);
        // A rest sole point (glTF y = -0.9514) lands at the player's feet.
        let sole = model.transform_point(Vec3::new(0.0, -0.9514, 0.0));
        assert!(sole.length() < 1e-5, "{sole}");
        // The character faces glTF +Z; under the player it faces the player's forward, -Z.
        let forward = model.rotation * Vec3::Z;
        assert!((forward - Vec3::NEG_Z).length() < 1e-5, "{forward}");
        // Its left (+X in glTF) is the player's left (-X when facing -Z).
        assert!((model.rotation * Vec3::X - Vec3::NEG_X).length() < 1e-5);
    }
}
