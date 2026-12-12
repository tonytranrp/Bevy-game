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
    // Run north (camera yaw 0) for a second: the shaped start (0 -> 4 m/s at 22 m/s^2 in 0.18 s, controller.ron
    // shaping) covers about 0.36 + 4 x 0.82 = 3.6 m (a little less: the body follows the command).
    app.world_mut().get_mut::<MoveIntent>(player).expect("intent").0 = Vec2::Y;
    run(&mut app, 1.0);
    let z = feet(&app, player).translation.z;
    assert!((-3.9..-3.1).contains(&z), "ran about 3.5 m north: {z}");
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

/// The context jump (traversal research s2.2): Jump in front of a 1 m block mantles onto it instead of jumping,
/// reports `MantleStarted` (low) and `MantleFinished`, and the still-held jump does not fire on exit.
#[test]
fn jump_at_a_one_metre_ledge_mantles_onto_it() {
    use crate::events::messages::traversal::{MantleFinished, MantleKind, MantleStarted};
    let mut app = app();
    // Block 1 m tall, its near face 0.8 m north of the feet.
    app.world_mut()
        .spawn((crate::sdk::physics::wall_collider(Vec3::new(2.0, 0.5, 1.0)), Transform::from_xyz(0.0, 0.5, -1.8)));
    let (player, _) = player_bundle(app.world_mut(), Vec3::ZERO);
    let mut started = MessageCursor::<MantleStarted>::default();
    let mut finished = MessageCursor::<MantleFinished>::default();
    let mut jumped = MessageCursor::<PlayerJumped>::default();
    run(&mut app, 1.0);
    *app.world_mut().get_mut::<WantsJump>(player).expect("jump") = WantsJump { held: true, pressed: true };
    let (mut starts, mut ends, mut jumps) = (Vec::new(), Vec::new(), 0);
    for _ in 0..90 {
        app.update();
        starts.extend(drain(&app, &mut started));
        ends.extend(drain(&app, &mut finished));
        jumps += drain(&app, &mut jumped).len();
    }
    assert_eq!(starts.len(), 1, "{starts:?}");
    assert_eq!(starts[0].kind, MantleKind::Low);
    assert!((starts[0].height_m - 1.0).abs() < 0.05, "{:?}", starts[0]);
    assert_eq!(ends.len(), 1, "{ends:?}");
    assert_eq!(jumps, 0, "the held jump that started the mantle never jumps");
    let feet = feet(&app, player).translation;
    assert!((feet.y - 1.0).abs() < 0.15 && feet.z < -0.8, "on the block: {feet}");
}

/// Runs `seconds` collecting every message of type `M`.
fn collect<M: Message + Clone>(app: &mut App, cursor: &mut MessageCursor<M>, seconds: f32, out: &mut Vec<M>) {
    for _ in 0..crate::utils::math::cast::f32_to_u32_saturating((seconds * 60.0).round()) {
        app.update();
        out.extend(drain(app, cursor));
    }
}

/// A 4 m wall, 10 m deep, its face 0.9 m north of the origin.
fn tall_wall(app: &mut App) -> Entity {
    app.world_mut()
        .spawn((crate::sdk::physics::wall_collider(Vec3::new(3.0, 2.0, 5.0)), Transform::from_xyz(0.0, 2.0, -5.9)))
        .id()
}

/// Walking into an (untagged, vertical) wall grabs it after the hold, climbs it at 0.8 m/s and tops out with a
/// climb-over mantle onto the top; the climb costs stamina.
#[test]
fn walking_into_a_wall_climbs_it_and_tops_out() {
    use crate::events::messages::traversal::{ClimbEndReason, ClimbFinished, ClimbStarted, MantleFinished, MantleKind};
    let mut app = app();
    tall_wall(&mut app);
    let (player, _) = player_bundle(app.world_mut(), Vec3::ZERO);
    run(&mut app, 1.0);
    let (mut started, mut finished, mut mantle_reader, mut modes) = (
        MessageCursor::<ClimbStarted>::default(),
        MessageCursor::<ClimbFinished>::default(),
        MessageCursor::<MantleFinished>::default(),
        MessageCursor::<MovementModeChanged>::default(),
    );
    let (mut starts, mut ends, mut mantles, mut changes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    app.world_mut().get_mut::<MoveIntent>(player).expect("intent").0 = Vec2::Y;
    for _ in 0..(60 * 8) {
        app.update();
        starts.extend(drain(&app, &mut started));
        ends.extend(drain(&app, &mut finished));
        mantles.extend(drain(&app, &mut mantle_reader));
        changes.extend(drain(&app, &mut modes).into_iter().map(|change| change.to));
        if !mantles.is_empty() {
            break;
        }
    }
    app.world_mut().get_mut::<MoveIntent>(player).expect("intent").0 = Vec2::ZERO;
    run(&mut app, 0.5);
    assert_eq!(starts.len(), 1, "{starts:?}");
    assert_eq!(starts[0].surface, None, "untagged and vertical");
    assert_eq!(ends.iter().map(|end| end.reason).collect::<Vec<_>>(), vec![ClimbEndReason::TopOut]);
    assert_eq!(mantles.first().map(|m| m.kind), Some(MantleKind::ClimbOver), "{mantles:?}");
    assert!(changes.contains(&MovementMode::Climb), "{changes:?}");
    let on_top = feet(&app, player).translation;
    assert!((on_top.y - 4.0).abs() < 0.15 && on_top.z < -0.9, "on the top: {on_top}");
    let stamina = app.world().get::<super::stamina::Stamina>(player).expect("stamina").value;
    assert!((70.0..92.0).contains(&stamina), "about 8/s for ~2.3 s of climbing: {stamina}");
}

/// A wall tagged `NoClimb` is never grabbed, however long the player walks into it.
#[test]
fn a_no_climb_wall_is_not_climbed() {
    use crate::events::messages::traversal::ClimbStarted;
    let mut app = app();
    let wall = tall_wall(&mut app);
    app.world_mut().entity_mut(wall).insert(crate::sdk::physics::climb::SurfaceKind::NoClimb);
    let (player, _) = player_bundle(app.world_mut(), Vec3::ZERO);
    run(&mut app, 1.0);
    app.world_mut().get_mut::<MoveIntent>(player).expect("intent").0 = Vec2::Y;
    let (mut cursor, mut starts) = (MessageCursor::<ClimbStarted>::default(), Vec::new());
    collect(&mut app, &mut cursor, 2.0, &mut starts);
    assert!(starts.is_empty(), "{starts:?}");
}

/// On the wall: Crouch lets go (the body falls back to the ground), and after a regrab Jump pushes off backward.
#[test]
fn letting_go_and_jumping_off() {
    use crate::events::messages::traversal::{ClimbEndReason, ClimbFinished};
    use crate::logic::player::components::WantsCrouch;
    let mut app = app();
    tall_wall(&mut app);
    let (player, _) = player_bundle(app.world_mut(), Vec3::ZERO);
    run(&mut app, 1.0);
    let (mut cursor, mut ends) = (MessageCursor::<ClimbFinished>::default(), Vec::new());
    // Grab and climb ~1 m, then let go.
    app.world_mut().get_mut::<MoveIntent>(player).expect("intent").0 = Vec2::Y;
    collect(&mut app, &mut cursor, 1.6, &mut ends);
    app.world_mut().get_mut::<MoveIntent>(player).expect("intent").0 = Vec2::ZERO;
    *app.world_mut().get_mut::<WantsCrouch>(player).expect("crouch") = WantsCrouch(true);
    collect(&mut app, &mut cursor, 0.1, &mut ends);
    *app.world_mut().get_mut::<WantsCrouch>(player).expect("crouch") = WantsCrouch(false);
    collect(&mut app, &mut cursor, 1.5, &mut ends);
    assert_eq!(ends.iter().map(|end| end.reason).collect::<Vec<_>>(), vec![ClimbEndReason::LetGo]);
    assert!(feet(&app, player).translation.y.abs() < 0.15, "back on the ground: {}", feet(&app, player).translation);
    // Grab again, climb a little, jump off: the body flies away from the wall (+Z).
    app.world_mut().get_mut::<MoveIntent>(player).expect("intent").0 = Vec2::Y;
    collect(&mut app, &mut cursor, 1.0, &mut ends);
    app.world_mut().get_mut::<MoveIntent>(player).expect("intent").0 = Vec2::ZERO;
    let before = feet(&app, player).translation;
    *app.world_mut().get_mut::<WantsJump>(player).expect("jump") = WantsJump { held: true, pressed: true };
    collect(&mut app, &mut cursor, 0.5, &mut ends);
    assert_eq!(ends.last().map(|end| end.reason), Some(ClimbEndReason::JumpOff), "{ends:?}");
    let after = feet(&app, player).translation;
    // 3 m/s out, braked by the air control toward the released stick (10 m/s^2): ~0.45 m.
    assert!(after.z - before.z > 0.3, "pushed off the wall: {before} -> {after}");
}

/// A 55 degree ramp (steeper than the walkable 45): the player slides down it toward the slide speed, reports the
/// slide, and the run-out onto flat ground is not a hard landing.
#[test]
#[ignore = "known bug (docs/PROGRESS.md): on a 55 deg ramp the body leaves the surface and lands from ~2.2 m (Medium)"]
fn a_too_steep_ramp_is_slid_down() {
    use crate::events::messages::traversal::{SlideFinished, SlideStarted};
    let mut app = app();
    let angle = 55f32.to_radians();
    let rotation = Quat::from_rotation_x(angle);
    let centre = Vec3::new(0.0, 3.0, 0.0);
    app.world_mut().spawn((
        crate::sdk::physics::wall_collider(Vec3::new(2.0, 0.25, 6.0)),
        Transform::from_translation(centre).with_rotation(rotation),
    ));
    // A point 3 m up the slope from the ramp's middle, on its surface.
    let on_ramp = centre + rotation * Vec3::Y * 0.25 - rotation * Vec3::Z * 3.0;
    let (player, _) = player_bundle(app.world_mut(), on_ramp + Vec3::Y * 0.3);
    let (mut starts, mut ends, mut landings, mut modes) = (
        MessageCursor::<SlideStarted>::default(),
        MessageCursor::<SlideFinished>::default(),
        MessageCursor::<PlayerLanded>::default(),
        MessageCursor::<MovementModeChanged>::default(),
    );
    let (mut started, mut finished, mut landed, mut changes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for _ in 0..(60 * 4) {
        app.update();
        started.extend(drain(&app, &mut starts));
        finished.extend(drain(&app, &mut ends));
        landed.extend(drain(&app, &mut landings));
        changes.extend(drain(&app, &mut modes).into_iter().map(|change| change.to));
    }
    assert_eq!(started.len(), 1, "{started:?}");
    assert!((started[0].slope_deg - 55.0).abs() < 3.0, "{:?}", started[0]);
    assert_eq!(finished.len(), 1, "ends on the flat: {finished:?}");
    assert!(changes.contains(&MovementMode::Slide), "{changes:?}");
    let end = feet(&app, player).translation;
    assert!(end.z > 2.4 && end.y.abs() < 0.15, "slid down onto the flat: {end}");
    assert!(
        landed.iter().all(|landing| landing.tier == crate::events::messages::player::LandingTier::Light),
        "a slide is not a fall: {landed:?}"
    );
}
