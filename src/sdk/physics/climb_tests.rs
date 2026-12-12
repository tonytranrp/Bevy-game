//! Headless tests of the climb-surface probe: steepness bands, tags, the untagged rule.

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_rapier3d::prelude::Collider;

use super::climb::{ClimbSurface, SurfaceKind, find_climb_surface, wall_axes, wall_deg};
use super::traversal::TraversalProbe;
use super::{ControllerTuning, PhysicsPlugin};

#[derive(Resource, Default)]
struct Found {
    ran: bool,
    surface: Option<ClimbSurface>,
}

fn ask(probe: TraversalProbe, tuning: Res<ControllerTuning>, mut found: ResMut<Found>) {
    *found = Found { ran: true, surface: find_climb_surface(&probe, Vec3::ZERO, Vec3::NEG_Z, &tuning) };
}

/// A slab whose face toward the origin is `deg` steep (from horizontal) and passes 0.7 m north of the origin at
/// chest height; optionally tagged.
fn probe_wall(deg: f32, tag: Option<SurfaceKind>) -> Option<ClimbSurface> {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .add_plugins(PhysicsPlugin);
    app.finish();
    app.cleanup();
    let rotation = Quat::from_rotation_x((deg - 90.0).to_radians());
    let normal = rotation * Vec3::Z;
    let centre = Vec3::new(0.0, 1.2, -0.7) - normal * 0.5;
    let mut wall = app
        .world_mut()
        .spawn((Collider::cuboid(3.0, 4.0, 0.5), Transform::from_translation(centre).with_rotation(rotation)));
    if let Some(tag) = tag {
        wall.insert(tag);
    }
    app.init_resource::<Found>().add_systems(Update, ask);
    for _ in 0..3 {
        app.update();
    }
    let found = app.world().resource::<Found>();
    assert!(found.ran, "the probe system ran");
    found.surface
}

#[test]
fn steepness_and_tags_decide_what_is_climbable() {
    let vertical = probe_wall(90.0, None).expect("a wall");
    assert!(vertical.climbable && vertical.kind.is_none(), "{vertical:?}");
    assert!((vertical.wall_deg - 90.0).abs() < 1.0 && (vertical.normal - Vec3::Z).length() < 0.02, "{vertical:?}");
    let steep = probe_wall(75.0, None).expect("a wall");
    assert!(steep.climbable && (steep.wall_deg - 75.0).abs() < 1.0, "untagged above 70 deg: {steep:?}");
    let untagged = probe_wall(67.0, None).expect("a wall");
    assert!(!untagged.climbable, "untagged below 70 deg: {untagged:?}");
    let rock = probe_wall(67.0, Some(SurfaceKind::Rock)).expect("a wall");
    assert!(rock.climbable && rock.kind == Some(SurfaceKind::Rock), "tagged rock from 65 deg: {rock:?}");
    let forbidden = probe_wall(90.0, Some(SurfaceKind::NoClimb)).expect("a wall");
    assert!(!forbidden.climbable, "{forbidden:?}");
    assert_eq!(probe_wall(50.0, Some(SurfaceKind::Rock)), None, "a slope, not a wall");
}

#[test]
fn surface_kinds_and_wall_axes() {
    let all = [
        SurfaceKind::Rock,
        SurfaceKind::Dirt,
        SurfaceKind::Wood,
        SurfaceKind::Metal,
        SurfaceKind::Concrete,
        SurfaceKind::Ladder,
        SurfaceKind::Ice,
        SurfaceKind::NoClimb,
    ];
    let climbable: Vec<_> = all.into_iter().filter(|kind| kind.climbable()).collect();
    assert_eq!(climbable, vec![SurfaceKind::Rock, SurfaceKind::Ladder]);
    crate::utils::testing::assert_exact_eq!(wall_deg(Vec3::Z), 90.0);
    // Facing a wall to the north (normal +Z): right = east, up = up.
    let (right, up) = wall_axes(Vec3::Z);
    assert!((right - Vec3::X).length() < 1e-6 && (up - Vec3::Y).length() < 1e-6, "{right} {up}");
    // A 70 deg wall: up runs along the face (perpendicular to the normal).
    let normal = Quat::from_rotation_x((-20f32).to_radians()) * Vec3::Z;
    let (_, up) = wall_axes(normal);
    assert!(up.dot(normal).abs() < 1e-5 && up.y > 0.9, "{up}");
}
