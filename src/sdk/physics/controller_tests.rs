//! Headless physics tests of the character controller: Rapier + Tnua in `FixedUpdate` at the configured
//! 60 Hz, stepped with `TimeUpdateStrategy::ManualDuration` of exactly one fixed step per update (no sleeps,
//! deterministic). Each test builds a tiny world from constants (ground boxes, ramps, steps, heightfields).

use std::time::Duration;

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_rapier3d::prelude::{Collider, Velocity};
use proptest::prelude::*;

use super::controller::{BodyTrack, CharacterBodies, CharacterCommand, CharacterMotion, SettleHold, character_body};
use super::{CharacterControlConfig, ControllerTuning, PhysicsPlugin};
use crate::sdk::terrain::collider::heightfield_collider;
use crate::sdk::terrain::{Heightmap, HeightmapLayout};

fn tuning() -> ControllerTuning {
    ControllerTuning::fallback()
}

fn app() -> App {
    app_with_frame(1.0)
}

/// `frame_steps` fixed steps' worth of time per update (2 = two steps per frame, 0.5 = a step every other one).
fn app_with_frame(frame_steps: f64) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(frame_steps / 60.0)))
        .add_plugins(PhysicsPlugin);
    app.finish();
    app.cleanup();
    app.update();
    app
}

/// A flat ground box whose top is at y = 0.
fn ground(app: &mut App) {
    app.world_mut().spawn((Collider::cuboid(60.0, 0.5, 60.0), Transform::from_xyz(0.0, -0.5, 0.0)));
}

fn spawn_body(app: &mut App, feet: Vec3) -> Entity {
    let config = app.world().resource::<CharacterControlConfig>().clone();
    let tuning = app.world().resource::<ControllerTuning>().clone();
    app.world_mut().spawn(character_body(&tuning, &config, feet)).id()
}

fn steps(app: &mut App, seconds: f32) {
    let n = (seconds * 60.0).round();
    for _ in 0..crate::utils::math::cast::f32_to_u32_saturating(n) {
        app.update();
    }
}

fn centre(app: &App, body: Entity) -> Vec3 {
    app.world().get::<Transform>(body).map_or(Vec3::NAN, |t| t.translation)
}

fn feet(app: &App, body: Entity) -> Vec3 {
    centre(app, body) - Vec3::Y * tuning().body.float_height_m()
}

fn motion(app: &App, body: Entity) -> CharacterMotion {
    app.world().get::<CharacterMotion>(body).copied().unwrap_or_default()
}

fn command(app: &mut App, body: Entity, command: CharacterCommand) {
    if let Some(mut current) = app.world_mut().get_mut::<CharacterCommand>(body) {
        *current = command;
    }
}

fn walking(velocity: Vec3) -> CharacterCommand {
    CharacterCommand { velocity, ..default() }
}

#[test]
fn standing_on_flat_ground_settles_and_does_not_drift() {
    let mut app = app();
    ground(&mut app);
    let body = spawn_body(&mut app, Vec3::new(1.0, 0.0, 2.0));
    steps(&mut app, 1.0);
    assert!(app.world().get::<SettleHold>(body).is_none(), "ground found: the hold is released");
    let start = feet(&app, body);
    assert!(start.y.abs() < 0.02, "the feet stand on the ground: {start}");
    steps(&mut app, 5.0);
    let end = feet(&app, body);
    assert!((end - start).length() < 1e-3, "no drift over 5 s: {start} -> {end}");
    let m = motion(&app, body);
    assert!(m.grounded && !m.held, "{m:?}");
    assert_eq!(m.landings, 0, "spawned at the float height: no landing");
}

#[test]
fn walking_reaches_walk_speed_within_the_acceleration_time() {
    let t = tuning();
    let mut app = app();
    ground(&mut app);
    let body = spawn_body(&mut app, Vec3::ZERO);
    steps(&mut app, 1.0);
    command(&mut app, body, walking(Vec3::X * t.walk.walk_speed_mps));
    let limit = t.walk.walk_speed_mps / t.walk.acceleration_mps2 + 0.1;
    let mut reached = None;
    for frame in 0..120 {
        app.update();
        let speed = motion(&app, body).velocity.with_y(0.0).length();
        if speed >= 0.98 * t.walk.walk_speed_mps {
            reached = Some(crate::utils::math::cast::u32_to_f32(frame + 1) / 60.0);
            break;
        }
    }
    let reached = reached.expect("walk speed reached");
    assert!(reached <= limit, "reached walk speed after {reached} s, limit {limit} s");
    steps(&mut app, 1.0);
    let speed = motion(&app, body).velocity.with_y(0.0).length();
    assert!((speed - t.walk.walk_speed_mps).abs() < 0.05, "holds walk speed: {speed}");
}

/// A ramp rising toward +X at `angle_deg`, its surface through the origin.
fn ramp(app: &mut App, angle_deg: f32) {
    let angle = angle_deg.to_radians();
    let rotation = Quat::from_rotation_z(angle);
    // The box's top face passes through the origin: its centre is half a thickness below, along its normal.
    let centre = rotation * Vec3::new(0.0, -0.5, 0.0);
    app.world_mut()
        .spawn((Collider::cuboid(30.0, 0.5, 6.0), Transform::from_translation(centre).with_rotation(rotation)));
}

fn climb(angle_deg: f32) -> f32 {
    let mut app = app();
    ramp(&mut app, angle_deg);
    let start_x: f32 = -2.0;
    let surface = start_x * angle_deg.to_radians().tan();
    let body = spawn_body(&mut app, Vec3::new(start_x, surface + 0.05, 0.0));
    steps(&mut app, 1.0);
    let before = feet(&app, body).y;
    command(&mut app, body, walking(Vec3::X * tuning().walk.run_speed_mps));
    steps(&mut app, 2.0);
    feet(&app, body).y - before
}

#[test]
fn a_25_degree_slope_is_climbable_and_a_55_degree_one_is_not() {
    let gentle = climb(25.0);
    assert!(gentle > 2.0, "climbed {gentle} m up 25 degrees in 2 s");
    let steep = climb(55.0);
    assert!(steep < 0.5, "climbed {steep} m up 55 degrees (max slope 45)");
}

/// A box of `height` from x = 1 to x = 3 across the walk path.
fn walk_into_step(height: f32) -> Vec3 {
    let mut app = app();
    ground(&mut app);
    app.world_mut().spawn((Collider::cuboid(1.0, height / 2.0, 3.0), Transform::from_xyz(2.0, height / 2.0, 0.0)));
    let body = spawn_body(&mut app, Vec3::new(-1.0, 0.0, 0.0));
    steps(&mut app, 1.0);
    command(&mut app, body, walking(Vec3::X * 2.0));
    steps(&mut app, 1.5);
    feet(&app, body)
}

#[test]
fn steps_below_the_step_height_are_climbed_taller_ones_block() {
    let low = walk_into_step(0.2);
    assert!(low.x > 1.2 && (low.y - 0.2).abs() < 0.08, "on top of the 0.2 m step: {low}");
    let high = walk_into_step(0.6);
    assert!(high.x < 1.0 - tuning().body.radius_m + 0.05, "stopped by the 0.6 m step: {high}");
    assert!(high.y.abs() < 0.08, "still on the ground: {high}");
}

#[test]
fn a_held_jump_reaches_the_configured_height_and_lands_once() {
    let t = tuning();
    let mut app = app();
    ground(&mut app);
    let body = spawn_body(&mut app, Vec3::ZERO);
    steps(&mut app, 1.0);
    let standing = centre(&app, body).y;
    let landings_before = motion(&app, body).landings;
    command(&mut app, body, CharacterCommand { jump_held: true, jump_pressed: true, ..default() });
    let mut apex = standing;
    for _ in 0..240 {
        app.update();
        apex = apex.max(centre(&app, body).y);
    }
    let height = apex - standing;
    assert!(
        (height - t.jump.height_m).abs() <= 0.05 * t.jump.height_m,
        "apex {height} m, configured {} m",
        t.jump.height_m
    );
    let m = motion(&app, body);
    assert_eq!(m.jumps, 1, "{m:?}");
    assert_eq!(m.landings, landings_before + 1, "exactly one landing: {m:?}");
    assert!(m.last_landing_speed > 1.0, "{m:?}");
    // Still holding the button on the ground: no second jump (a new press is needed).
    steps(&mut app, 1.0);
    assert_eq!(motion(&app, body).jumps, 1);
}

/// Frames running two fixed steps or none: one jump and one landing are counted, the apex is unchanged,
/// and the body never sinks into the ground.
#[test]
fn jump_and_landing_counts_survive_uneven_frames() {
    let t = tuning();
    for (frame_steps, frames) in [(2.0, 150), (0.5, 600)] {
        let mut app = app_with_frame(frame_steps);
        ground(&mut app);
        let body = spawn_body(&mut app, Vec3::ZERO);
        for _ in 0..frames / 4 {
            app.update();
        }
        let standing = centre(&app, body).y;
        command(&mut app, body, CharacterCommand { jump_held: true, jump_pressed: true, ..default() });
        let mut apex = standing;
        for _ in 0..frames {
            app.update();
            let c = centre(&app, body).y;
            apex = apex.max(c);
            // The landing dip compresses the spring; the capsule bottom must never enter the ground.
            let bottom = c - (t.body.float_height_m() - t.body.step_height_m);
            assert!(bottom > -0.02, "{frame_steps} steps/frame: capsule bottom at {bottom}");
        }
        let m = motion(&app, body);
        assert_eq!((m.jumps, m.landings), (1, 1), "{frame_steps} steps/frame: {m:?}");
        assert!(
            ((apex - standing) - t.jump.height_m).abs() <= 0.05 * t.jump.height_m,
            "{frame_steps} steps/frame: apex {}",
            apex - standing
        );
    }
}

#[test]
fn a_tap_shortly_before_touching_down_still_jumps_and_a_press_while_held_does_not() {
    let mut app = app();
    ground(&mut app);
    let body = spawn_body(&mut app, Vec3::new(0.0, 4.0, 0.0));
    // Held (ground found) is released on the first step; it falls 4 m (about 0.5 s with the free-fall gravity).
    // Fall until the feet are 0.3 m above the ground (a few frames before touching down).
    for _ in 0..120 {
        if feet(&app, body).y < 0.3 {
            break;
        }
        steps(&mut app, 1.0 / 60.0);
    }
    assert!(!motion(&app, body).grounded, "still in the air for the tap");
    // One-frame tap while still in the air, well inside the 0.12 s buffer before landing.
    // The press is consumed by the next fixed step (the controller keeps feeding it for the buffer time).
    command(&mut app, body, CharacterCommand { jump_pressed: true, ..default() });
    steps(&mut app, 2.0);
    assert_eq!(motion(&app, body).jumps, 1, "the buffered tap jumped after landing");

    // A press during the settle hold is dropped.
    let mut held_app = self::app();
    let held = spawn_body(&mut held_app, Vec3::new(0.0, 3.0, 0.0));
    command(&mut held_app, held, CharacterCommand { jump_pressed: true, jump_held: false, ..default() });
    steps(&mut held_app, 0.5);
    ground(&mut held_app);
    steps(&mut held_app, 2.5);
    assert_eq!(motion(&held_app, held).jumps, 0, "no jump from a press made while held");
}

#[test]
fn placement_teleports_and_zeroes_everything() {
    let mut app = app();
    ground(&mut app);
    let body = spawn_body(&mut app, Vec3::ZERO);
    steps(&mut app, 1.0);
    command(
        &mut app,
        body,
        CharacterCommand { velocity: Vec3::X * 7.0, jump_held: true, jump_pressed: true, ..default() },
    );
    steps(&mut app, 0.3);
    assert!(motion(&app, body).velocity.length() > 1.0);
    let target = Vec3::new(10.0, 0.0, -5.0);
    let placed =
        app.world_mut().run_system_once(move |mut bodies: CharacterBodies| bodies.place(body, target)).expect("system");
    assert!(placed);
    let float = tuning().body.float_height_m();
    assert_eq!(app.world().get::<Velocity>(body).map(|v| (v.linear, v.angular)), Some((Vec3::ZERO, Vec3::ZERO)));
    assert_eq!(app.world().get::<BodyTrack>(body), Some(&BodyTrack::snap(target + Vec3::Y * float)));
    assert_eq!(app.world().get::<CharacterCommand>(body), Some(&CharacterCommand::default()), "no carried jump");
    assert!(motion(&app, body).held, "held until ground is found under the new spot");
    steps(&mut app, 1.0);
    let now = feet(&app, body);
    assert!((now - target).length() < 0.03, "standing at the target: {now}");
    assert!(motion(&app, body).velocity.length() < 0.05);
    let not_a_body = app.world_mut().spawn_empty().id();
    assert!(
        !app.world_mut()
            .run_system_once(move |mut bodies: CharacterBodies| bodies.place(not_a_body, target))
            .expect("system")
    );
}

#[test]
fn without_ground_the_body_is_held_until_the_timeout() {
    let t = tuning();
    let mut app = app();
    let body = spawn_body(&mut app, Vec3::new(0.0, 5.0, 0.0));
    steps(&mut app, t.settle.timeout_s * 0.5);
    assert!((feet(&app, body).y - 5.0).abs() < 1e-4, "held still while no ground exists");
    // Ground appears (an async terrain finished): released, falls and lands.
    ground(&mut app);
    steps(&mut app, 3.0);
    assert!(feet(&app, body).y.abs() < 0.03, "{}", feet(&app, body));
}

/// A bumpy heightfield (sum of sines, seeded), 64 m across.
fn bumpy(seed: u32) -> Heightmap {
    let samples = 65;
    let layout = HeightmapLayout { samples, size_m: 64.0, height_min_m: -2.0, height_max_m: 2.0 };
    let s = crate::utils::math::cast::u32_to_f32(seed % 97) * 0.37;
    let heights = (0..samples * samples)
        .map(|i| {
            let (col, row) =
                (crate::utils::math::cast::u32_to_f32(i % samples), crate::utils::math::cast::u32_to_f32(i / samples));
            0.6 * (col * 0.31 + s).sin() + 0.4 * (row * 0.23 + 2.0 * s).cos() + 0.15 * ((col + row) * 0.9 + s).sin()
        })
        .collect();
    Heightmap::new(layout, heights).expect("heightmap")
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 3, ..ProptestConfig::default() })]
    #[test]
    fn sprinting_over_bumps_never_ends_below_the_surface(seed in 0u32..10_000) {
        let t = tuning();
        let map = bumpy(seed);
        let mut app = app();
        app.world_mut().spawn((heightfield_collider(&map, None).expect("collider"), Transform::default()));
        let start = Vec2::new(-20.0, -20.0);
        let ground_at = |xz: Vec2| map.height_at_local(xz);
        let body = spawn_body(&mut app, start.extend(0.0).xzy().with_y(ground_at(start).unwrap_or(0.0) + 0.05));
        steps(&mut app, 0.5);
        command(&mut app, body, walking(Vec3::new(1.0, 0.0, 1.0).normalize() * t.walk.sprint_speed_mps));
        let bottom_offset = t.body.float_height_m() - t.body.step_height_m;
        for _ in 0..600 {
            app.update();
            let c = centre(&app, body);
            if let Some(surface) = ground_at(c.xz()) {
                prop_assert!(c.y - bottom_offset >= surface - 0.05, "capsule bottom {} below the surface {surface} at {c}", c.y - bottom_offset);
            }
            if c.x > 28.0 || c.z > 28.0 {
                command(&mut app, body, walking(Vec3::new(-1.0, 0.0, -1.0).normalize() * t.walk.sprint_speed_mps));
            } else if c.x < -28.0 || c.z < -28.0 {
                command(&mut app, body, walking(Vec3::new(1.0, 0.0, 1.0).normalize() * t.walk.sprint_speed_mps));
            }
        }
    }
}

/// Safety (COORD, `04_traversal_and_climbing.md`): a 60 m drop onto a 0.1 m thin slab. The fall speed is capped
/// at `physics.max_fall_speed_mps` (25 m/s = 0.42 m per step, more than the slab is thick) and CCD keeps
/// the body from tunnelling: it lands on the slab, not below it.
#[test]
fn long_falls_are_capped_and_never_tunnel_through_thin_ground() {
    let mut app = app();
    app.world_mut().spawn((Collider::cuboid(10.0, 0.05, 10.0), Transform::from_xyz(0.0, -0.05, 0.0)));
    let body = spawn_body(&mut app, Vec3::new(0.0, 60.0, 0.0));
    // The settle probe (60 m from the body centre) does not reach the slab: end the hold now, then free fall.
    app.world_mut().entity_mut(body).insert(SettleHold { remaining_s: 0.0 });
    let mut fastest = 0.0_f32;
    for _ in 0..(60 * 6) {
        app.update();
        let v = app.world().get::<Velocity>(body).map_or(0.0, |v| -v.linear.y);
        fastest = fastest.max(v);
    }
    let cap = tuning().physics.max_fall_speed_mps;
    assert!(fastest > cap - 1.0, "the fall reached the cap: {fastest}");
    assert!(fastest <= cap + 1e-3, "never faster than the cap: {fastest}");
    let landed = feet(&app, body);
    assert!(landed.y > -0.05 && landed.y < 0.3, "standing on the slab, not through it: {landed}");
    assert!(motion(&app, body).grounded && motion(&app, body).landings >= 1);
}

#[test]
fn capped_fall_only_touches_fast_downward_speeds() {
    use super::controller::capped_fall;
    assert_eq!(capped_fall(Vec3::new(1.0, -30.0, 2.0), 25.0), Vec3::new(1.0, -25.0, 2.0));
    assert_eq!(capped_fall(Vec3::new(1.0, -10.0, 2.0), 25.0), Vec3::new(1.0, -10.0, 2.0));
    assert_eq!(capped_fall(Vec3::new(0.0, 40.0, 0.0), 25.0), Vec3::new(0.0, 40.0, 0.0), "rising is untouched");
}
