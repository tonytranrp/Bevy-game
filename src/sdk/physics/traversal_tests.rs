//! Headless tests of the ledge probe and the mantle motion (Rapier + Tnua at 60 Hz, one fixed step per update).

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_rapier3d::prelude::Collider;

use super::controller::{CharacterMotion, character_body};
use super::traversal::{Ledge, LedgeRoom, MantleMotion, TraversalProbe, find_ledge};
use super::{CharacterBodies, CharacterControlConfig, ControllerTuning, PhysicsPlugin};

/// The probe's answer once the system ran.
#[derive(Resource, Default)]
struct Found {
    ran: bool,
    ledge: Option<Ledge>,
}

#[derive(Resource)]
struct Ask {
    feet: Vec3,
    forward: Vec3,
}

fn ask(probe: TraversalProbe, tuning: Res<ControllerTuning>, ask: Res<Ask>, mut found: ResMut<Found>) {
    *found = Found { ran: true, ledge: find_ledge(&probe, ask.feet, ask.forward, &tuning) };
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .add_plugins(PhysicsPlugin);
    app.finish();
    app.cleanup();
    // Ground with its top at y = 0.
    app.world_mut().spawn((Collider::cuboid(30.0, 0.5, 30.0), Transform::from_xyz(0.0, -0.5, 0.0)));
    app
}

/// A box `height` tall, 2 m deep, its near face 0.8 m in front of the origin (toward -Z).
fn block(app: &mut App, height: f32) {
    app.world_mut().spawn((Collider::cuboid(2.0, height / 2.0, 1.0), Transform::from_xyz(0.0, height / 2.0, -1.8)));
}

fn probe_at(app: &mut App, feet: Vec3) -> Option<Ledge> {
    app.insert_resource(Ask { feet, forward: Vec3::NEG_Z }).init_resource::<Found>().add_systems(Update, ask);
    for _ in 0..3 {
        app.update();
    }
    let found = app.world().resource::<Found>();
    assert!(found.ran, "the probe system ran");
    found.ledge
}

#[test]
fn a_one_metre_block_is_a_ledge_with_room() {
    let mut app = app();
    block(&mut app, 1.0);
    let ledge = probe_at(&mut app, Vec3::ZERO).expect("a ledge");
    assert!((ledge.height - 1.0).abs() < 0.03, "{ledge:?}");
    assert_eq!(ledge.room, LedgeRoom::Stand);
    assert!(ledge.stand.z < -0.8 && (ledge.stand.y - 1.0).abs() < 0.03, "on top, behind the face: {ledge:?}");
    assert!((ledge.out - Vec3::Z).length() < 0.05, "{ledge:?}");
}

#[test]
fn too_high_too_far_or_no_headroom_is_no_ledge() {
    let mut high = app();
    block(&mut high, 3.0);
    assert_eq!(probe_at(&mut high, Vec3::ZERO), None, "3 m: out of reach");
    let mut far = app();
    block(&mut far, 1.0);
    assert_eq!(probe_at(&mut far, Vec3::new(0.0, 0.0, 2.0)), None, "2.8 m away");
    let mut low_roof = app();
    block(&mut low_roof, 1.0);
    // A ceiling 2.4 m up over the robot: no room to rise to 1 m + 1.8 m.
    low_roof.world_mut().spawn((Collider::cuboid(3.0, 0.1, 3.0), Transform::from_xyz(0.0, 2.5, 0.0)));
    assert_eq!(probe_at(&mut low_roof, Vec3::ZERO), None, "headroom");
}

#[test]
fn a_mantle_carries_the_body_onto_the_top() {
    let mut app = app();
    block(&mut app, 1.0);
    let config = app.world().resource::<CharacterControlConfig>().clone();
    let tuning = app.world().resource::<ControllerTuning>().clone();
    let body = app.world_mut().spawn(character_body(&tuning, &config, Vec3::ZERO)).id();
    for _ in 0..60 {
        app.update();
    }
    let ledge = probe_at(&mut app, Vec3::ZERO).expect("ledge");
    let started = app
        .world_mut()
        .run_system_once(move |mut bodies: CharacterBodies| bodies.start_mantle(body, ledge.stand, 0.55))
        .expect("system");
    assert!(started);
    let mut rose_first = false;
    for frame in 0..30 {
        app.update();
        let at = app.world().get::<Transform>(body).expect("body").translation;
        if frame == 15 {
            // Half way through: up, not yet over the lip.
            rose_first = at.y > 1.0 && at.z > -0.9;
        }
    }
    assert!(rose_first, "the path rises before it moves in");
    for _ in 0..60 {
        app.update();
    }
    assert!(app.world().get::<MantleMotion>(body).is_none(), "done");
    let motion = *app.world().get::<CharacterMotion>(body).expect("motion");
    let centre = app.world().get::<Transform>(body).expect("body").translation;
    let feet = centre.y - tuning.body.float_height_m();
    assert!(motion.grounded && !motion.mantling, "{motion:?}");
    assert!((feet - 1.0).abs() < 0.1 && centre.z < -0.8, "standing on the block: centre {centre}");
}

use bevy::ecs::system::RunSystemOnce;
