//! Climbing for character bodies (`Design/Research/04_traversal_and_climbing.md` s4.2, s4.4): surface tags
//! ([`SurfaceKind`]), the climb-surface probe ([`find_climb_surface`]) and the climb motion ([`ClimbMotion`],
//! driven in the fixed steps). When to grab, let go, jump off or top out is a game rule
//! (`logic/player/climb.rs`); the body is moved here.
//!
//! Like the mantle, the climb moves the body kinematically (Tnua off, gravity off, velocity zero): each fixed
//! step it moves along the wall at the wanted speed, then re-probes the wall and keeps `wall_gap_m` to it. A
//! wall that is gone is reported (`wall_lost`), not handled.

use bevy::prelude::*;
use bevy_rapier3d::prelude::{GravityScale, Velocity};
use bevy_tnua::TnuaToggle;

use super::config::ControllerTuning;
use super::controller::{CharacterBody, CharacterMotion};
use super::traversal::TraversalProbe;

/// What a collider is made of, for climbing (and later footsteps). Untagged colliders are judged by their
/// steepness alone (`climb.untagged_min_deg`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "tags for props and structures; nothing in the shipped levels is tagged yet")
)]
pub enum SurfaceKind {
    Rock,
    Dirt,
    Wood,
    Metal,
    Concrete,
    Ladder,
    Ice,
    /// Never climbable, however steep.
    NoClimb,
}

impl SurfaceKind {
    /// Rock faces and ladders can be climbed (s4.4).
    pub fn climbable(self) -> bool {
        matches!(self, Self::Rock | Self::Ladder)
    }
}

/// A wall in front of the body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClimbSurface {
    /// Mean contact point and unit normal (out of the wall) of the probes that hit.
    pub point: Vec3,
    pub normal: Vec3,
    /// Steepness (degrees from horizontal; above 90 = overhang).
    pub wall_deg: f32,
    pub kind: Option<SurfaceKind>,
    /// Tagged climbable, or untagged and steep enough.
    pub climbable: bool,
}

/// Pure: the steepness (deg from horizontal) of a face with unit `normal`.
pub fn wall_deg(normal: Vec3) -> f32 {
    normal.y.clamp(-1.0, 1.0).acos().to_degrees()
}

/// The climb-surface recipe (s4.2): sphere sweeps toward `forward` at the probe heights above `feet`; at least two
/// must hit a face that turns toward the body, their normals within `max_normal_spread_deg` of the mean; the mean
/// must be a wall (`min_wall_deg` .. 90 + `max_overhang_deg`). `None` when there is no such wall.
pub fn find_climb_surface(
    probe: &TraversalProbe,
    feet: Vec3,
    forward: Vec3,
    tuning: &ControllerTuning,
) -> Option<ClimbSurface> {
    let c = &tuning.climb;
    let fwd = forward.with_y(0.0).try_normalize()?;
    let reach = tuning.body.radius_m + c.reach_m;
    let hits: Vec<_> = c
        .probe_heights_m
        .iter()
        .filter_map(|&h| probe.sweep_sphere(feet + Vec3::Y * h, fwd, reach, c.probe_radius_m))
        .filter(|hit| hit.distance > 0.0 && hit.normal.is_normalized() && hit.normal.with_y(0.0).dot(fwd) < -0.5)
        .collect();
    if hits.len() < 2 {
        return None;
    }
    let normal = hits.iter().map(|hit| hit.normal).sum::<Vec3>().try_normalize()?;
    let spread = c.max_normal_spread_deg.to_radians();
    if hits.iter().any(|hit| hit.normal.angle_between(normal) > spread) {
        return None;
    }
    let deg = wall_deg(normal);
    if !(c.min_wall_deg..=90.0 + c.max_overhang_deg).contains(&deg) {
        return None;
    }
    let count = crate::utils::math::cast::usize_to_f32(hits.len());
    let point = hits.iter().map(|hit| hit.point).sum::<Vec3>() / count;
    let kind = hits.first().and_then(|hit| probe.surface(hit.entity));
    let climbable = kind.map_or(deg >= c.untagged_min_deg, SurfaceKind::climbable);
    Some(ClimbSurface { point, normal, wall_deg: deg, kind, climbable })
}

/// A body on a wall. Gameplay sets `velocity` (x = to the right along the wall, y = up the wall, m/s); the fixed
/// steps move the body and report `wall_lost`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ClimbMotion {
    /// Unit normal out of the wall (updated from the probes every step).
    pub normal: Vec3,
    pub velocity: Vec2,
    /// The last step found no wall at the body: it stays where it is until gameplay ends the climb.
    pub wall_lost: bool,
}

/// Pure: the directions to the right along the wall and up along it, for a wall with unit `normal` (the body
/// faces the wall).
pub fn wall_axes(normal: Vec3) -> (Vec3, Vec3) {
    let facing = (-normal).with_y(0.0).normalize_or(Vec3::NEG_Z);
    let right = facing.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = (Vec3::Y - normal * normal.y).normalize_or(Vec3::Y);
    (right, up)
}

/// `FixedUpdate`, `CharacterSet::Prepare` (after the mantles): moves climbing bodies along their wall and keeps
/// them `wall_gap_m` off it.
pub fn drive_climbs(
    time: Res<Time>,
    tuning: Res<ControllerTuning>,
    probe: TraversalProbe,
    mut commands: Commands,
    mut bodies: Query<
        (Entity, &mut ClimbMotion, &mut Transform, &mut Velocity, &mut GravityScale, &mut CharacterMotion),
        With<CharacterBody>,
    >,
) {
    let dt = time.delta_secs();
    let (body_r, c) = (tuning.body.radius_m, &tuning.climb);
    for (entity, mut climb, mut transform, mut velocity, mut gravity, mut motion) in &mut bodies {
        commands.entity(entity).insert(TnuaToggle::Disabled);
        *velocity = Velocity::zero();
        gravity.0 = 0.0;
        motion.climbing = true;
        let (right, up) = wall_axes(climb.normal);
        let delta = (right * climb.velocity.x + up * climb.velocity.y) * dt;
        let centre = transform.translation;
        // Blocked (a ceiling, a corner): stay.
        let length = delta.length();
        let free = length <= 1e-6 || probe.sweep_sphere(centre, delta, length, body_r * 0.9).is_none();
        let moved = if free { centre + delta } else { centre };
        // Keep the gap: the wall straight ahead of the centre.
        let reach = body_r + c.wall_gap_m + c.reach_m;
        let wall = probe.sweep_sphere(moved, -climb.normal, reach, c.probe_radius_m).filter(|hit| {
            hit.normal.is_normalized() && (c.min_wall_deg..=90.0 + c.max_overhang_deg).contains(&wall_deg(hit.normal))
        });
        let Some(hit) = wall else {
            climb.wall_lost = true;
            transform.translation = moved;
            continue;
        };
        // The sweep went along the old normal: close (or open) the gap along it, then follow the new face.
        let gap = hit.distance + c.probe_radius_m - body_r;
        transform.translation = moved - climb.normal * (gap - c.wall_gap_m);
        climb.wall_lost = false;
        climb.normal = hit.normal;
    }
}
