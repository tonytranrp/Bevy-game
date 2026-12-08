//! Headless app tests of the camera rules + the `sdk/camera` pipeline: each order -> its fact or
//! refusal (exactly once), cuts reset springs and TAA history, profile switches, pause freezes, travel
//! cuts, aim blends and strafe facing, and the "every camera order has exactly one handler" check.

use std::time::Duration;

use bevy::anti_alias::smaa::Smaa;
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};

use super::CameraRulesPlugin;
use super::mode_rules::priority;
use crate::events::messages::camera::*;
use crate::events::messages::world::LocalTeleportCompleted;
use crate::events::{EventCatalog, EventKind, EventsPlugin};
use crate::logic::player::components::{CameraIntent, LookIntent, MoveIntent};
use crate::logic::player::{Player, PlayerPlugin};
use crate::sdk::camera::modes::fixed::FixedShot;
use crate::sdk::camera::modes::{OrbitState, ShoulderSide, aim::AimState};
use crate::sdk::camera::{
    CameraBrain, CameraEffects, CameraFollow, CameraMode, CameraModeKind, CameraPlugin, CameraTuning, RenderProfileKind, RigInput,
    VirtualCamera, game_camera,
};
use crate::sdk::schedule::{AppState, GameState, SchedulePlugin};
use crate::sdk::settings::{CameraSettings, GameSettingsPlugin};
use crate::sdk::world::ids::TeleportPointId;

const FRAME: Duration = Duration::from_millis(16);

/// A 4 x 3 x 1 m static wall (Rapier collider through the `sdk/physics` re-export).
fn bevy_rapier3d_free_wall() -> impl Bundle {
    crate::sdk::physics::wall_collider(Vec3::new(2.0, 1.5, 0.5))
}

struct Rig {
    player: Entity,
    camera: Entity,
    orbit: Entity,
}

fn camera_app() -> App {
    camera_app_with(false)
}

/// The camera rules + toolkit on a minimal app (in `InGame`, playing); `physics` adds Rapier.
fn camera_app_with(physics: bool) -> App {
    let mut app = App::new();
    app.add_plugins((TaskPoolPlugin::default(), StatesPlugin, TimePlugin, TransformPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
        .add_plugins((SchedulePlugin, EventsPlugin, GameSettingsPlugin, CameraPlugin, PlayerPlugin, CameraRulesPlugin));
    if physics {
        app.add_plugins((AssetPlugin::default(), crate::sdk::physics::PhysicsPlugin));
    }
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::InGame);
    app.update();
    app
}

/// What `scene/camera/spawn.rs` spawns, without the scene layer: player, real camera, orbit / aim / fixed.
fn spawn_rig(app: &mut App) -> Rig {
    let tuning = app.world().resource::<CameraTuning>().clone();
    let world = app.world_mut();
    let player = world.spawn((Player, Transform::default())).id();
    let profile = tuning.profiles.get(RenderProfileKind::High);
    let camera = world
        .spawn((
            game_camera(RenderProfileKind::High, profile, tuning.fov.default_deg, tuning.lens.near_m, tuning.lens.far_m),
            CameraBrain::default(),
            RigInput::default(),
            CameraEffects::default(),
            CameraFollow(player),
            Transform::default(),
        ))
        .id();
    let orbit = world
        .spawn(VirtualCamera::new(camera, CameraMode::ThirdPersonOrbit(OrbitState::new(0.0, tuning.orbit.start_pitch_deg.to_radians(), tuning.orbit.distance_m.default, ShoulderSide::Right)), priority::ORBIT, true))
        .id();
    world.spawn(VirtualCamera::new(camera, CameraMode::Aim(AimState::new(0.0, 0.0)), priority::AIM, false));
    world.spawn(VirtualCamera::new(camera, CameraMode::Fixed(FixedShot { position: Vec3::ZERO, yaw_deg: 0.0, pitch_deg: 0.0 }), priority::FIXED, false));
    Rig { player, camera, orbit }
}

fn send<M: Message>(app: &mut App, message: M) {
    app.world_mut().resource_mut::<Messages<M>>().write(message);
}

fn drain<M: Message + Clone>(app: &App, cursor: &mut MessageCursor<M>) -> Vec<M> {
    cursor.read(app.world().resource::<Messages<M>>()).cloned().collect()
}

fn camera_transform(app: &App, rig: &Rig) -> Transform {
    *app.world().get::<Transform>(rig.camera).expect("camera transform")
}

fn ready() -> (App, Rig) {
    let mut app = camera_app();
    let rig = spawn_rig(&mut app);
    for _ in 0..3 {
        app.update();
    }
    (app, rig)
}

#[test]
fn the_orbit_follows_the_player_from_behind() {
    let (mut app, rig) = ready();
    let brain = app.world().get::<CameraBrain>(rig.camera).expect("brain");
    assert_eq!(brain.live, Some(rig.orbit));
    assert_eq!(brain.live_kind, Some(CameraModeKind::ThirdPersonOrbit));
    let at = camera_transform(&app, &rig);
    assert!(at.translation.z > 1.0 && at.translation.y > 1.0, "behind and above: {}", at.translation);
    // Walk north: the camera follows.
    app.world_mut().get_mut::<MoveIntent>(rig.player).expect("intent").0 = Vec2::Y;
    for _ in 0..60 {
        app.update();
    }
    let player_z = app.world().get::<Transform>(rig.player).expect("player").translation.z;
    assert!(player_z < -2.0, "the player walked north: {player_z}");
    let followed = camera_transform(&app, &rig);
    assert!((followed.translation.z - player_z) > 1.0, "still behind: camera {}, player {player_z}", followed.translation.z);
}

#[test]
fn look_turns_the_camera_not_the_body() {
    let (mut app, rig) = ready();
    let before = camera_transform(&app, &rig);
    app.world_mut().get_mut::<LookIntent>(rig.player).expect("look").0 = Vec2::new(200.0, 0.0);
    app.update();
    app.world_mut().get_mut::<LookIntent>(rig.player).expect("look").0 = Vec2::ZERO;
    for _ in 0..10 {
        app.update();
    }
    let after = camera_transform(&app, &rig);
    assert!(after.rotation.angle_between(before.rotation) > 0.3, "the camera turned");
    let body = app.world().get::<Transform>(rig.player).expect("player");
    assert!(body.rotation.angle_between(Quat::IDENTITY) < 1e-4, "standing still, the body keeps its heading");
}

#[test]
fn aim_blends_in_and_strafes_the_body() {
    let (mut app, rig) = ready();
    let mut changed = MessageCursor::<CameraModeChanged>::default();
    let mut finished = MessageCursor::<CameraBlendFinished>::default();
    // Turn the camera, then aim: the body turns to the camera direction.
    app.world_mut().get_mut::<LookIntent>(rig.player).expect("look").0 = Vec2::new(300.0, 0.0);
    app.update();
    app.world_mut().get_mut::<LookIntent>(rig.player).expect("look").0 = Vec2::ZERO;
    let before = camera_transform(&app, &rig);
    app.world_mut().get_mut::<CameraIntent>(rig.player).expect("intent").aim = true;
    app.update();
    app.update();
    assert_eq!(drain(&app, &mut changed), vec![CameraModeChanged { from: Some(CameraModeKind::ThirdPersonOrbit), to: CameraModeKind::Aim }]);
    let mid = camera_transform(&app, &rig);
    assert!((mid.translation - before.translation).length() < 1.5, "blending, no jump");
    // Messages live two updates: collect them every frame.
    let mut done = Vec::new();
    for _ in 0..40 {
        app.update();
        done.extend(drain(&app, &mut finished));
    }
    assert_eq!(done, vec![CameraBlendFinished { to: CameraModeKind::Aim }]);
    let camera_yaw = crate::sdk::camera::pose::yaw_pitch_of(camera_transform(&app, &rig).rotation * Vec3::NEG_Z).0;
    let body_yaw = crate::sdk::camera::pose::yaw_pitch_of(app.world().get::<Transform>(rig.player).expect("player").rotation * Vec3::NEG_Z).0;
    assert!(crate::sdk::camera::pose::angle_delta(body_yaw, camera_yaw).abs() < 0.05, "strafe: body {body_yaw} camera {camera_yaw}");
    // Release: back to the orbit.
    app.world_mut().get_mut::<CameraIntent>(rig.player).expect("intent").aim = false;
    app.update();
    app.update();
    assert_eq!(drain(&app, &mut changed), vec![CameraModeChanged { from: Some(CameraModeKind::Aim), to: CameraModeKind::ThirdPersonOrbit }]);
}

#[test]
fn cut_resets_springs_and_taa_history() {
    let (mut app, rig) = ready();
    let mut cuts = MessageCursor::<CameraCutHappened>::default();
    app.update();
    app.world_mut().get_mut::<TemporalAntiAliasing>(rig.camera).expect("TAA on High").reset = false;
    // Teleport the player far away and cut: the camera is behind it at once (no follow lag).
    app.world_mut().get_mut::<Transform>(rig.player).expect("player").translation = Vec3::new(100.0, 0.0, 0.0);
    send(&mut app, CameraCutRequested);
    app.update();
    assert_eq!(drain(&app, &mut cuts), vec![CameraCutHappened]);
    assert!(app.world().get::<TemporalAntiAliasing>(rig.camera).expect("TAA").reset, "history reset");
    let camera = camera_transform(&app, &rig);
    assert!((camera.translation.x - 100.0).abs() < 1.0, "snapped to the new place: {}", camera.translation);
    // Without a cut (and after the post-cut settle) the springs lag behind a jump.
    for _ in 0..30 {
        app.update();
    }
    app.world_mut().get_mut::<Transform>(rig.player).expect("player").translation = Vec3::new(200.0, 0.0, 0.0);
    app.update();
    let lagging = camera_transform(&app, &rig);
    assert!(lagging.translation.x < 190.0, "smoothed follow lags: {}", lagging.translation);
}

#[test]
fn teleport_completed_cuts() {
    let (mut app, _rig) = ready();
    let mut cuts = MessageCursor::<CameraCutHappened>::default();
    let point = TeleportPointId::try_from("pad_a".to_owned()).expect("id");
    send(&mut app, LocalTeleportCompleted { point, at: Transform::from_xyz(5.0, 0.0, 5.0) });
    app.update();
    app.update();
    assert_eq!(drain(&app, &mut cuts).len(), 1);
}

#[test]
fn pause_freezes_the_camera() {
    let (mut app, rig) = ready();
    app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::Paused);
    app.update();
    let frozen = camera_transform(&app, &rig);
    app.world_mut().get_mut::<LookIntent>(rig.player).expect("look").0 = Vec2::new(500.0, 100.0);
    app.world_mut().get_mut::<Transform>(rig.player).expect("player").translation = Vec3::new(30.0, 0.0, 0.0);
    send(&mut app, CameraShakeRequested { trauma: 1.0 });
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(camera_transform(&app, &rig), frozen, "nothing moves while paused");
    app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::Playing);
    for _ in 0..3 {
        app.update();
    }
    assert_ne!(camera_transform(&app, &rig), frozen, "and it moves again");
}

#[test]
fn profile_order_switches_the_camera_components() {
    let (mut app, rig) = ready();
    assert!(app.world().get::<TemporalAntiAliasing>(rig.camera).is_some());
    send(&mut app, CameraProfileRequested { profile: RenderProfileKind::Low });
    app.update();
    app.update();
    assert_eq!(app.world().resource::<CameraSettings>().graphics.profile, RenderProfileKind::Low);
    assert!(app.world().get::<TemporalAntiAliasing>(rig.camera).is_none());
    assert!(app.world().get::<Smaa>(rig.camera).is_some(), "Low = SMAA");
}

#[test]
fn shake_and_impulse_orders_move_the_view_and_decay() {
    let (mut app, rig) = ready();
    send(&mut app, CameraShakeRequested { trauma: 0.4 });
    send(&mut app, CameraImpulseRequested { yaw_deg: 2.0, pitch_deg: 0.0 });
    app.update();
    let effects = *app.world().get::<CameraEffects>(rig.camera).expect("effects");
    assert!(effects.shake.trauma > 0.3 && effects.shake.trauma <= 0.4, "added once: {}", effects.shake.trauma);
    assert!(effects.shake.impulse.x > 0.0);
    for _ in 0..120 {
        app.update();
    }
    let effects = *app.world().get::<CameraEffects>(rig.camera).expect("effects");
    assert!(effects.shake.trauma.abs() < 1e-6 && effects.shake.impulse == Vec2::ZERO, "decayed to zero");
}

#[test]
fn fixed_mode_request_and_refusals() {
    let (mut app, rig) = ready();
    let mut refused = MessageCursor::<CameraRequestRefused>::default();
    let spots = app.world().resource::<CameraTuning>().spots.len();
    send(&mut app, CameraModeRequested { mode: CameraModeKind::Fixed, spot: Some(2) });
    for _ in 0..40 {
        app.update();
    }
    assert_eq!(app.world().get::<CameraBrain>(rig.camera).expect("brain").live_kind, Some(CameraModeKind::Fixed));
    let spot = app.world().resource::<CameraTuning>().spots.get(2).cloned().expect("spot 2");
    let at = camera_transform(&app, &rig);
    assert!((at.translation.x - spot.position[0]).abs() < 1e-3 && (at.translation.z - spot.position[2]).abs() < 1e-3);
    // Back to the orbit.
    send(&mut app, CameraModeRequested { mode: CameraModeKind::ThirdPersonOrbit, spot: None });
    app.update();
    app.update();
    assert_eq!(app.world().get::<CameraBrain>(rig.camera).expect("brain").live_kind, Some(CameraModeKind::ThirdPersonOrbit));
    // A bad spot is refused, once.
    send(&mut app, CameraModeRequested { mode: CameraModeKind::Fixed, spot: Some(spots + 3) });
    app.update();
    let refusals = drain(&app, &mut refused);
    assert_eq!(refusals.len(), 1, "{refusals:?}");
    assert_eq!(refusals.first().map(|r| r.request), Some("CameraModeRequested"));
}

/// Each order, sent once: exactly one fact or refusal (a second handler would answer twice).
#[test]
fn each_order_gets_exactly_one_answer() {
    let (mut app, rig) = ready();
    let mut refused = MessageCursor::<CameraRequestRefused>::default();
    let mut cuts = MessageCursor::<CameraCutHappened>::default();
    let mut changed = MessageCursor::<CameraModeChanged>::default();
    let step = |app: &mut App| {
        app.update();
        app.update();
    };

    send(&mut app, CameraInteractionRequested { kind: "pick_up".to_owned(), target: rig.player });
    step(&mut app);
    let r = drain(&app, &mut refused);
    assert!(r.len() == 1 && r.iter().all(|r| r.request == "CameraInteractionRequested" && r.reason.contains("Phase 2")), "{r:?}");
    send(&mut app, CameraInteractionRequested { kind: "juggle".to_owned(), target: rig.player });
    step(&mut app);
    let r = drain(&app, &mut refused);
    assert!(r.len() == 1 && r.iter().all(|r| r.reason.contains("unknown")), "{r:?}");

    send(&mut app, CinematicRequested { track: "dam_repair".to_owned() });
    step(&mut app);
    assert_eq!(drain(&app, &mut refused).iter().filter(|r| r.request == "CinematicRequested").count(), 1);

    send(&mut app, CameraPresetRequested { preset: "lab_interior".to_owned() });
    step(&mut app);
    let r = drain(&app, &mut refused);
    assert!(r.len() == 1 && r.iter().all(|r| r.request == "CameraPresetRequested" && r.reason.contains("Phase 2")), "{r:?}");
    send(&mut app, CameraPresetRequested { preset: "nowhere".to_owned() });
    step(&mut app);
    assert!(drain(&app, &mut refused).iter().all(|r| r.reason.contains("unknown camera preset")));

    send(&mut app, PhotoModeRequested { enter: true });
    step(&mut app);
    assert_eq!(drain(&app, &mut refused).iter().filter(|r| r.request == "PhotoModeRequested").count(), 1);

    send(&mut app, CameraShakeRequested { trauma: f32::NAN });
    send(&mut app, CameraImpulseRequested { yaw_deg: f32::INFINITY, pitch_deg: 0.0 });
    step(&mut app);
    let r = drain(&app, &mut refused);
    assert_eq!(r.len(), 2, "{r:?}");

    send(&mut app, CameraModeRequested { mode: CameraModeKind::Inspect, spot: None });
    step(&mut app);
    assert_eq!(drain(&app, &mut refused).len(), 1);

    send(&mut app, CameraCutRequested);
    step(&mut app);
    assert_eq!(drain(&app, &mut cuts).len(), 1);

    send(&mut app, CameraModeRequested { mode: CameraModeKind::Aim, spot: None });
    step(&mut app);
    assert_eq!(drain(&app, &mut changed).len(), 1);
    assert!(drain(&app, &mut refused).is_empty());
}

#[test]
fn orders_sent_while_paused_are_answered() {
    let (mut app, rig) = ready();
    let mut refused = MessageCursor::<CameraRequestRefused>::default();
    app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::Paused);
    app.update();
    send(&mut app, CameraProfileRequested { profile: RenderProfileKind::Low });
    send(&mut app, PhotoModeRequested { enter: true });
    let mut refusals = Vec::new();
    for _ in 0..5 {
        app.update();
        refusals.extend(drain(&app, &mut refused));
    }
    assert_eq!(app.world().resource::<CameraSettings>().graphics.profile, RenderProfileKind::Low, "applied while paused");
    assert!(app.world().get::<Smaa>(rig.camera).is_some());
    assert_eq!(refusals.len(), 1, "refused while paused: {refusals:?}");
}

#[test]
fn walking_sideways_does_not_spin_the_camera() {
    let (mut app, rig) = ready();
    let yaw_of = |app: &App| crate::sdk::camera::pose::yaw_pitch_of(camera_transform(app, &rig).rotation * Vec3::NEG_Z).0;
    let start = yaw_of(&app);
    // Hold "right" for 5 s without the mouse (past the auto-recenter delay).
    app.world_mut().get_mut::<MoveIntent>(rig.player).expect("intent").0 = Vec2::X;
    for _ in 0..300 {
        app.update();
    }
    let turned = crate::sdk::camera::pose::angle_delta(start, yaw_of(&app)).abs();
    assert!(turned < 0.05, "the camera stayed put: turned {turned} rad");
    // The body faces its walk direction (east = yaw -90).
    let body = crate::sdk::camera::pose::yaw_pitch_of(app.world().get::<Transform>(rig.player).expect("player").rotation * Vec3::NEG_Z).0;
    assert!((body + std::f32::consts::FRAC_PI_2).abs() < 0.05, "body yaw {body}");
}

#[test]
fn player_view_follows_the_camera_pose() {
    let (mut app, rig) = ready();
    app.update();
    let pose = app.world().get::<CameraBrain>(rig.camera).and_then(|brain| brain.output).expect("pose");
    let view = *app.world().get::<crate::logic::player::components::PlayerView>(rig.player).expect("view");
    assert!((view.eye - pose.position).length() < 1e-5);
    assert!((view.aim - pose.forward()).length() < 1e-5);
}

#[test]
fn profile_overrides_and_tuning_changes_reach_the_camera() {
    let (mut app, rig) = ready();
    app.world_mut().insert_resource(bevy::light::DirectionalLightShadowMap { size: 512 });
    app.world_mut().resource_mut::<CameraSettings>().graphics.aa_override = Some(crate::sdk::camera::render::AntiAliasing::Fxaa);
    app.update();
    app.update();
    assert!(app.world().get::<bevy::anti_alias::fxaa::Fxaa>(rig.camera).is_some(), "AA override");
    let high = app.world().resource::<CameraTuning>().profiles.high.shadow_map_size;
    assert_eq!(app.world().resource::<bevy::light::DirectionalLightShadowMap>().size, usize::try_from(high).expect("fits"));
    // A live-reloaded far plane reaches the projection.
    app.world_mut().resource_mut::<CameraTuning>().lens.far_m = 3000.0;
    app.update();
    let Some(Projection::Perspective(perspective)) = app.world().get::<Projection>(rig.camera) else { panic!("perspective") };
    assert!((perspective.far - 3000.0).abs() < 1e-3);
}

#[test]
fn a_real_wall_pulls_the_camera_in_and_reports_obstruction() {
    let mut app = camera_app_with(true);
    let rig = spawn_rig(&mut app);
    // A wall 1.2 m behind the player (camera looks north, behind = +Z).
    app.world_mut().spawn((bevy_rapier3d_free_wall(), Transform::from_xyz(0.0, 1.5, 1.7)));
    let mut obstructed = MessageCursor::<CameraObstructed>::default();
    let mut facts = Vec::new();
    for _ in 0..30 {
        app.update();
        facts.extend(drain(&app, &mut obstructed));
    }
    let lens = camera_transform(&app, &rig).translation;
    assert!(lens.z < 1.7 - 0.5, "in front of the wall: {lens}");
    assert_eq!(facts.first().map(|f| f.obstructed), Some(true), "{facts:?}");
}

#[test]
fn every_camera_order_has_exactly_one_handler() {
    const HANDLERS: &[(&str, &str)] = &[
        ("CameraModeRequested", "logic::camera::orders::handle_mode_requests"),
        ("CameraCutRequested", "logic::camera::orders::handle_cut_requests"),
        ("CameraShakeRequested", "logic::camera::orders::handle_shake_requests"),
        ("CameraImpulseRequested", "logic::camera::orders::handle_impulse_requests"),
        ("CameraInteractionRequested", "logic::camera::orders::handle_interaction_requests"),
        ("CinematicRequested", "logic::camera::orders::handle_cinematic_requests"),
        ("CameraPresetRequested", "logic::camera::orders::handle_preset_requests"),
        ("CameraProfileRequested", "logic::camera::orders::handle_profile_requests"),
        ("PhotoModeRequested", "logic::camera::orders::handle_photo_requests"),
    ];
    let mut app = App::new();
    app.add_plugins(EventsPlugin);
    let catalog = app.world().resource::<EventCatalog>();
    let mut orders: Vec<&str> = catalog
        .entries
        .iter()
        .filter(|entry| entry.area == "camera" && entry.name.ends_with("Requested"))
        .inspect(|entry| assert_eq!(entry.kind, EventKind::Message))
        .map(|entry| entry.name)
        .collect();
    orders.sort_unstable();
    let mut listed: Vec<&str> = HANDLERS.iter().map(|(order, _)| *order).collect();
    listed.sort_unstable();
    assert_eq!(orders, listed);
    // The handler systems are each scheduled once (names need Bevy's `debug` feature, on with `dev`).
    #[cfg(feature = "dev")]
    {
        let mut app = camera_app();
        app.update();
        let schedule = app.get_schedule(Update).expect("Update");
        let names: Vec<String> = schedule.systems().expect("initialised").map(|(_, system)| system.name().to_string()).collect();
        for (order, handler) in HANDLERS {
            let function = handler.rsplit("::").next().unwrap_or(handler);
            let count = names.iter().filter(|name| name.ends_with(function)).count();
            assert_eq!(count, 1, "{order}: {handler} scheduled {count} times");
        }
    }
}
