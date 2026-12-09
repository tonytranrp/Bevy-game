//! Spawns the game camera when a player appears: the real `Camera3d` built by `game_camera(profile)`
//! with its brain, rig input and effects, plus the player's virtual cameras (orbit, aim, fixed spot; dev
//! free fly in dev builds). The camera gets `SkyCamera` (atmosphere, exposure, fog) as soon as a `Sky`
//! exists; without a sky (the plain demo level) the sky's physical exposure would turn the point-lit
//! level black.

use bevy::prelude::*;

use crate::logic::camera::mode_rules::priority;
use crate::logic::player::Player;
#[cfg(feature = "dev")]
use crate::sdk::camera::modes::dev_free::DevFreeState;
use crate::sdk::camera::modes::fixed::FixedShot;
use crate::sdk::camera::modes::{OrbitState, aim::AimState};
use crate::sdk::camera::systems::wanted_profile;
use crate::sdk::camera::{
    BlendSpec, CameraBrain, CameraEffects, CameraFollow, CameraMode, CameraTuning, GameCamera, RigInput, VirtualCamera,
    game_camera,
};
use crate::sdk::schedule::AppState;
use crate::sdk::settings::{AccessibilitySettings, CameraSettings};
use crate::sdk::sky::{Sky, SkyCamera};

/// The game camera of a player (on the player entity).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerCamera(pub Entity);

pub fn plugin(app: &mut App) {
    app.add_observer(spawn_player_camera).add_systems(Update, attach_sky_camera.run_if(in_state(AppState::InGame)));
}

/// Observer: a new player gets its camera.
fn spawn_player_camera(
    add: On<Add<Player>>,
    mut commands: Commands,
    tuning: Res<CameraTuning>,
    settings: Res<CameraSettings>,
    accessibility: Res<AccessibilitySettings>,
    transforms: Query<&Transform>,
) {
    let player = add.event().entity;
    let target = transforms.get(player).copied().unwrap_or_default();
    let profile = wanted_profile(&tuning, &settings, &accessibility);
    let yaw = crate::sdk::camera::pose::yaw_pitch_of(target.rotation * Vec3::NEG_Z).0;
    let scoped = DespawnOnExit(AppState::InGame);
    let camera = commands
        .spawn((
            Name::new("Game camera"),
            game_camera(profile.kind, &profile.profile, settings.view.fov_deg, tuning.lens.near_m, tuning.lens.far_m),
            CameraBrain::default(),
            RigInput { target, ..default() },
            CameraEffects::default(),
            CameraFollow(player),
            Transform::from_translation(
                target.translation + Vec3::new(0.0, tuning.orbit.pivot_height_m, tuning.orbit.distance_m.default),
            ),
            scoped.clone(),
        ))
        .id();
    let orbit = OrbitState::new(
        yaw,
        tuning.orbit.start_pitch_deg.to_radians(),
        settings.view.default_distance_m,
        settings.view.shoulder,
    );
    let aim_blend = BlendSpec { duration_s: tuning.aim.blend_s, ease: tuning.blends.curve };
    commands.spawn((
        Name::new("Virtual camera: orbit"),
        VirtualCamera::new(camera, CameraMode::ThirdPersonOrbit(orbit), priority::ORBIT, true),
        scoped.clone(),
    ));
    commands.spawn((
        Name::new("Virtual camera: aim"),
        VirtualCamera::new(camera, CameraMode::Aim(AimState::new(yaw, 0.0)), priority::AIM, false)
            .with_blend_in(aim_blend),
        scoped.clone(),
    ));
    // Until a spot is requested: the first config spot, else the orbit's default view of the target.
    let spot = tuning.spots.first().map_or_else(
        || FixedShot {
            position: target.translation + Vec3::new(0.0, tuning.orbit.pivot_height_m, tuning.orbit.distance_m.default),
            yaw_deg: 0.0,
            pitch_deg: tuning.orbit.start_pitch_deg,
        },
        |spot| FixedShot::from_spot(spot, None),
    );
    commands.spawn((
        Name::new("Virtual camera: fixed spot"),
        VirtualCamera::new(camera, CameraMode::Fixed(spot), priority::FIXED, false),
        scoped.clone(),
    ));
    #[cfg(feature = "dev")]
    commands.spawn((
        Name::new("Virtual camera: dev free"),
        VirtualCamera::new(
            camera,
            CameraMode::DevFree(DevFreeState { position: target.translation, yaw, pitch: 0.0 }),
            priority::DEV_FREE,
            false,
        ),
        scoped,
    ));
    commands.entity(player).insert(PlayerCamera(camera));
}

/// The game camera shows the sky once one exists.
fn attach_sky_camera(
    mut commands: Commands,
    skies: Query<(), With<Sky>>,
    cameras: Query<Entity, (With<GameCamera>, Without<SkyCamera>)>,
) {
    if skies.is_empty() {
        return;
    }
    for camera in &cameras {
        commands.entity(camera).insert(SkyCamera);
    }
}

#[cfg(test)]
mod tests {
    use bevy::anti_alias::taa::TemporalAntiAliasing;

    use super::*;
    use crate::sdk::camera::{CameraModeKind, CameraPlugin};
    use crate::sdk::settings::GameSettingsPlugin;

    #[test]
    fn a_player_gets_a_game_camera_and_its_virtual_cameras() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .add_plugins((crate::sdk::schedule::SchedulePlugin, GameSettingsPlugin, CameraPlugin))
            .add_plugins(plugin);
        let player = app.world_mut().spawn((Player, Transform::from_xyz(3.0, 0.0, 4.0))).id();
        app.update();
        let camera = app.world().get::<PlayerCamera>(player).expect("player camera").0;
        let world = app.world_mut();
        assert!(world.get::<GameCamera>(camera).is_some() && world.get::<CameraBrain>(camera).is_some());
        assert!(world.get::<TemporalAntiAliasing>(camera).is_some(), "High profile by default");
        assert_eq!(world.get::<CameraFollow>(camera), Some(&CameraFollow(player)));
        let mut kinds: Vec<CameraModeKind> = world
            .query::<&VirtualCamera>()
            .iter(world)
            .filter(|c| c.brain == camera)
            .map(VirtualCamera::kind)
            .collect();
        kinds.sort_by_key(|kind| format!("{kind:?}"));
        let mut expected = vec![CameraModeKind::Aim, CameraModeKind::Fixed, CameraModeKind::ThirdPersonOrbit];
        if cfg!(feature = "dev") {
            expected.push(CameraModeKind::DevFree);
        }
        expected.sort_by_key(|kind| format!("{kind:?}"));
        assert_eq!(kinds, expected);
        assert!(world.get::<SkyCamera>(camera).is_none(), "no sky, no sky camera");
    }

    #[test]
    fn the_game_camera_shows_the_sky_once_one_exists() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .add_plugins((crate::sdk::schedule::SchedulePlugin, GameSettingsPlugin, CameraPlugin))
            .add_plugins(plugin);
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::InGame);
        app.update();
        app.world_mut().spawn((Player, Transform::default()));
        app.update();
        let mut cameras = app.world_mut().query_filtered::<Entity, With<GameCamera>>();
        let camera = cameras.single(app.world()).expect("one game camera");
        app.world_mut().spawn(Sky);
        app.update();
        assert!(app.world().get::<SkyCamera>(camera).is_some());
    }
}
