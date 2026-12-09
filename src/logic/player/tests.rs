//! Headless app tests of the player rules with the real controller (Rapier + Tnua, fixed steps): the
//! `PlacePlayerRequested` handler (contract C1: transform, zeroed motion, controller reset, yaw only,
//! `PlayerPlaced`, an order in the spawn frame, an order for a non-player), walking through the controller,
//! and the jump / landing / mode facts.

use std::time::Duration;

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};

use super::PlayerPlugin;
use super::components::{BodyFollow, MoveIntent, Player, PlayerBody, WantsJump};
use crate::events::EventsPlugin;
use crate::events::messages::player::{
    MovementMode, MovementModeChanged, PlacePlayerRequested, PlayerJumped, PlayerLanded, PlayerPlaced,
};
use crate::sdk::physics::controller::character_body;
use crate::sdk::physics::{BodyTrack, CharacterControlConfig, CharacterMotion, ControllerTuning, PhysicsPlugin};
use crate::sdk::schedule::{AppState, SchedulePlugin};

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((TaskPoolPlugin::default(), StatesPlugin, TimePlugin, TransformPlugin, AssetPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .add_plugins((SchedulePlugin, EventsPlugin, PhysicsPlugin, PlayerPlugin));
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::InGame);
    app.world_mut()
        .spawn((crate::sdk::physics::wall_collider(Vec3::new(60.0, 0.5, 60.0)), Transform::from_xyz(0.0, -0.5, 0.0)));
    app.update();
    app
}

/// The player + body pair the scene spawns.
fn player_bundle(world: &mut World, feet: Vec3) -> (Entity, Entity) {
    let config = world.resource::<CharacterControlConfig>().clone();
    let tuning = world.resource::<ControllerTuning>().clone();
    let body = world.spawn(character_body(&tuning, &config, feet)).id();
    let player = world
        .spawn((
            Player,
            PlayerBody(body),
            BodyFollow { feet_offset_m: tuning.body.float_height_m() },
            Transform::from_translation(feet),
        ))
        .id();
    (player, body)
}

fn run(app: &mut App, seconds: f32) {
    for _ in 0..crate::utils::math::cast::f32_to_u32_saturating((seconds * 60.0).round()) {
        app.update();
    }
}

fn send<M: Message>(app: &mut App, message: M) {
    app.world_mut().resource_mut::<Messages<M>>().write(message);
}

fn drain<M: Message + Clone>(app: &App, cursor: &mut MessageCursor<M>) -> Vec<M> {
    cursor.read(app.world().resource::<Messages<M>>()).cloned().collect()
}

fn feet(app: &App, player: Entity) -> Transform {
    app.world().get::<Transform>(player).copied().unwrap_or_default()
}

#[test]
fn placement_moves_the_player_and_its_body_and_reports_once() {
    let mut app = app();
    let (player, body) = player_bundle(app.world_mut(), Vec3::ZERO);
    run(&mut app, 1.0);
    app.world_mut().get_mut::<MoveIntent>(player).expect("intent").0 = Vec2::Y;
    run(&mut app, 0.5);
    let mut placed = MessageCursor::<PlayerPlaced>::default();
    let target = Vec3::new(8.0, 0.0, -3.0);
    let tilted = Quat::from_rotation_y(1.2) * Quat::from_rotation_x(0.5);
    app.world_mut().get_mut::<MoveIntent>(player).expect("intent").0 = Vec2::ZERO;
    send(&mut app, PlacePlayerRequested { player, at: Transform::from_translation(target).with_rotation(tilted) });
    app.update();
    let facts = drain(&app, &mut placed);
    assert_eq!(facts.len(), 1, "{facts:?}");
    let at = facts[0].at;
    assert_eq!(facts[0].player, player);
    assert_eq!(at.translation, target);
    assert!((at.rotation - Quat::from_rotation_y(1.2)).length() < 1e-5, "yaw only: {}", at.rotation);
    let shown = feet(&app, player);
    assert!(
        (shown.translation - target).length() < 1e-3 && (shown.rotation - at.rotation).length() < 1e-6,
        "{shown:?}"
    );
    let float = app.world().resource::<ControllerTuning>().body.float_height_m();
    let track = app.world().get::<BodyTrack>(body).copied().expect("track");
    assert!((track.current - (target + Vec3::Y * float)).length() < 0.02, "the body moved with it: {track:?}");
    run(&mut app, 1.0);
    let settled = feet(&app, player).translation;
    assert!((settled - target).length() < 0.03, "still there after a second: {settled}");
    assert!(app.world().get::<CharacterMotion>(body).is_some_and(|m| m.velocity.length() < 0.05 && m.grounded));
    assert!(drain(&app, &mut placed).is_empty(), "exactly once");
}

/// Spawns the pair with commands and orders a placement in the same `Update`.
#[derive(Resource)]
struct SpawnAndPlace(Vec3);

fn spawn_and_place(
    mut commands: Commands,
    order: Option<Res<SpawnAndPlace>>,
    config: Res<CharacterControlConfig>,
    tuning: Res<ControllerTuning>,
    mut orders: MessageWriter<PlacePlayerRequested>,
) {
    let Some(order) = order else { return };
    let body = commands.spawn(character_body(&tuning, &config, Vec3::ZERO)).id();
    let player =
        commands.spawn((Player, PlayerBody(body), BodyFollow { feet_offset_m: 1.0 }, Transform::default())).id();
    orders.write(PlacePlayerRequested { player, at: Transform::from_translation(order.0) });
    commands.remove_resource::<SpawnAndPlace>();
}

#[test]
fn an_order_in_the_spawn_frame_is_handled() {
    let mut app = app();
    app.add_systems(Update, spawn_and_place);
    let mut placed = MessageCursor::<PlayerPlaced>::default();
    app.world_mut().insert_resource(SpawnAndPlace(Vec3::new(-4.0, 0.0, 6.0)));
    app.update();
    let facts = drain(&app, &mut placed);
    assert_eq!(facts.len(), 1, "handled the same frame: {facts:?}");
    assert_eq!(feet(&app, facts[0].player).translation, Vec3::new(-4.0, 0.0, 6.0));
}

#[test]
fn orders_for_non_players_are_ignored() {
    let mut app = app();
    let stranger = app.world_mut().spawn(Transform::from_xyz(1.0, 2.0, 3.0)).id();
    let mut placed = MessageCursor::<PlayerPlaced>::default();
    send(&mut app, PlacePlayerRequested { player: stranger, at: Transform::from_xyz(9.0, 9.0, 9.0) });
    let gone = app.world_mut().spawn_empty().id();
    app.world_mut().despawn(gone);
    send(&mut app, PlacePlayerRequested { player: gone, at: Transform::IDENTITY });
    app.update();
    assert!(drain(&app, &mut placed).is_empty());
    assert_eq!(
        app.world().get::<Transform>(stranger).map(|t| t.translation),
        Some(Vec3::new(1.0, 2.0, 3.0)),
        "untouched"
    );
}

#[test]
fn walking_jumping_and_landing_through_the_controller() {
    let mut app = app();
    let (player, _) = player_bundle(app.world_mut(), Vec3::ZERO);
    let mut modes = MessageCursor::<MovementModeChanged>::default();
    let mut jumped = MessageCursor::<PlayerJumped>::default();
    let mut landed = MessageCursor::<PlayerLanded>::default();
    run(&mut app, 1.0);
    let _ = drain(&app, &mut landed);
    // Run north (camera yaw 0) for a second: the shaped start (0 -> 4 m/s at 3.6 m/s^2, controller.ron
    // shaping) covers about 0.5 x 3.6 x 1^2 = 1.8 m.
    app.world_mut().get_mut::<MoveIntent>(player).expect("intent").0 = Vec2::Y;
    run(&mut app, 1.0);
    let z = feet(&app, player).translation.z;
    assert!((-2.3..-1.3).contains(&z), "ran about 1.8 m north: {z}");
    // Jump while walking: one jump, one landing, the air mode in between.
    // Messages live two updates: collect them every frame.
    let (mut jumps, mut landings, mut changes) = (Vec::new(), Vec::new(), Vec::new());
    *app.world_mut().get_mut::<WantsJump>(player).expect("jump") = WantsJump { held: true, pressed: true };
    for frame in 0..126 {
        if frame == 6 {
            app.world_mut().get_mut::<WantsJump>(player).expect("jump").held = false;
        }
        app.update();
        jumps.extend(drain(&app, &mut jumped));
        landings.extend(drain(&app, &mut landed));
        changes.extend(drain(&app, &mut modes).iter().map(|change| change.to));
    }
    assert_eq!(jumps.len(), 1);
    assert_eq!(landings.len(), 1, "{landings:?}");
    assert!(landings[0].impact_speed > 1.0);
    assert!(changes.contains(&MovementMode::Run) && changes.contains(&MovementMode::Air), "{changes:?}");
    assert_eq!(changes.last(), Some(&MovementMode::Run), "back to running: {changes:?}");
}
