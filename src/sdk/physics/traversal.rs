//! Traversal for character bodies: ledge probes ([`TraversalProbe`], [`find_ledge`]) and the mantle motion
//! ([`MantleMotion`], driven in the fixed steps). `Design/Research/04_traversal_and_climbing.md` s4.1 (ledge
//! recipe) and s7.3 (the mantle goes up first, then forward over the lip, so the capsule never drags across the
//! edge). Which move a ledge allows (step-up, low / high mantle) is a game rule: `logic/player/traversal.rs`.
//!
//! The mantle prototype moves the body kinematically along its path (Tnua off, gravity off, velocity zero, the
//! transform set every fixed step), then hands it back to the controller standing on the top.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_rapier3d::parry::shape::{Ball, Capsule};
use bevy_rapier3d::prelude::{GravityScale, QueryFilter, ReadRapierContext, ShapeCastOptions, Velocity};
use bevy_tnua::TnuaToggle;

pub use super::climb::SurfaceKind;
use super::config::{ControllerTuning, TraversalTuning};
use super::controller::{CharacterBody, CharacterMotion};
use super::groups::ground_probe_groups;

/// A shape cast's first contact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeHit {
    /// Distance travelled by the shape's centre to the contact.
    pub distance: f32,
    /// Contact point and outward normal on the hit collider (world).
    pub point: Vec3,
    pub normal: Vec3,
    /// The hit collider's entity.
    pub entity: Entity,
}

/// Scene queries for traversal (solid, non-sensor colliders; character bodies skipped).
#[derive(SystemParam)]
pub struct TraversalProbe<'w, 's> {
    rapier: ReadRapierContext<'w, 's>,
    surfaces: Query<'w, 's, &'static SurfaceKind>,
}

impl TraversalProbe<'_, '_> {
    fn filter() -> QueryFilter<'static> {
        QueryFilter::default().exclude_sensors().groups(ground_probe_groups())
    }

    /// A sphere of `radius` swept from `start` along `direction` for `length`. `None` if clear or degenerate;
    /// a start already inside geometry reports distance 0 (and no usable normal: `Vec3::ZERO`).
    pub fn sweep_sphere(&self, start: Vec3, direction: Vec3, length: f32, radius: f32) -> Option<ShapeHit> {
        let dir = direction.try_normalize()?;
        if !(start.is_finite() && length.is_finite() && length > 0.0 && radius > 0.0) {
            return None;
        }
        let context = self.rapier.single().ok()?;
        let options = ShapeCastOptions {
            compute_impact_geometry_on_penetration: true,
            ..ShapeCastOptions::with_max_time_of_impact(length)
        };
        let (entity, hit) =
            context.cast_shape(start, Quat::IDENTITY, dir, &Ball::new(radius), options, Self::filter())?;
        let (point, normal) = hit.details.map_or((start, Vec3::ZERO), |d| (d.witness1, d.normal1));
        Some(ShapeHit { distance: hit.time_of_impact.clamp(0.0, length), point, normal, entity })
    }

    /// The surface tag of a collider (`None`: untagged).
    pub fn surface(&self, entity: Entity) -> Option<SurfaceKind> {
        self.surfaces.get(entity).ok().copied()
    }

    /// True if a vertical capsule (`radius`, its lowest point at `bottom`, `height` tall) overlaps anything.
    pub fn capsule_blocked(&self, bottom: Vec3, height: f32, radius: f32) -> bool {
        let Ok(context) = self.rapier.single() else { return false };
        let half = (height * 0.5 - radius).max(0.0);
        let capsule = Capsule::new_y(half, radius);
        let centre = bottom + Vec3::Y * (height * 0.5);
        let mut blocked = false;
        context.intersect_shape(centre, Quat::IDENTITY, &capsule, Self::filter(), |_, _| {
            blocked = true;
            false
        });
        blocked
    }
}

/// Room on top of a ledge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedgeRoom {
    Stand,
    Crouch,
}

/// A ledge in front of the body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ledge {
    /// Top height above the feet (m).
    pub height: f32,
    /// Where the feet stand after the move (on the top, set back from the edge).
    pub stand: Vec3,
    /// Horizontal unit normal out of the wall (toward the body).
    pub out: Vec3,
    pub room: LedgeRoom,
}

/// The ledge recipe (s4.1): a wall probe at knee / chest / head height, a top probe down just behind the wall's
/// face, the headroom above the body and the standing room on top. `None` when there is no reachable, walkable
/// top with room.
pub fn find_ledge(probe: &TraversalProbe, feet: Vec3, forward: Vec3, tuning: &ControllerTuning) -> Option<Ledge> {
    let t: &TraversalTuning = &tuning.traversal;
    let fwd = forward.with_y(0.0).try_normalize()?;
    let body_r = tuning.body.radius_m;
    let reach = body_r + t.reach_m;
    // 1. The lowest wall hit (steep, facing the body).
    let wall = t.probe_heights_m.iter().find_map(|&h| {
        let hit = probe.sweep_sphere(feet + Vec3::Y * h, fwd, reach, t.probe_radius_m)?;
        let n = hit.normal;
        (hit.distance > 0.0 && n.y.abs() < 0.5 && (-n.with_y(0.0)).normalize_or_zero().dot(fwd) > 0.7).then_some(hit)
    })?;
    let out = wall.normal.with_y(0.0).normalize_or(-fwd);
    // 2. The top: a sphere down from above the highest band, `top_inset_m` behind the face.
    let start_h = t.high_max_m + 0.5;
    let start = Vec3::new(wall.point.x, feet.y + start_h, wall.point.z) - out * t.top_inset_m;
    let top = probe.sweep_sphere(start, Vec3::NEG_Y, start_h - t.step_min_m, t.top_probe_radius_m)?;
    if top.distance <= 0.0 || top.normal.y < t.max_top_slope_deg.to_radians().cos() {
        return None;
    }
    let height = top.point.y - feet.y;
    if height.is_nan() || height <= t.step_min_m || height > t.high_max_m {
        return None;
    }
    // 3. Headroom straight up from where the body stands.
    let capsule_h = tuning.body.height_m - tuning.body.step_height_m;
    if probe.capsule_blocked(feet + Vec3::Y * (tuning.body.step_height_m + height + 0.05), capsule_h, body_r * 0.9) {
        return None;
    }
    // 4. Standing room on top, set back from the edge.
    let stand = Vec3::new(top.point.x, top.point.y, top.point.z) - out * (body_r + 0.05);
    let room = if !probe.capsule_blocked(stand + Vec3::Y * 0.02, capsule_h + tuning.body.step_height_m, body_r * 0.9) {
        LedgeRoom::Stand
    } else if !probe.capsule_blocked(
        stand + Vec3::Y * 0.02,
        capsule_h + tuning.body.step_height_m - tuning.crouch.sink_m,
        body_r * 0.9,
    ) {
        LedgeRoom::Crouch
    } else {
        return None;
    };
    Some(Ledge { height, stand, out, room })
}

/// A body being moved over a ledge (centre positions; the path rises first, then moves in).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct MantleMotion {
    pub from: Vec3,
    pub to: Vec3,
    pub elapsed_s: f32,
    pub duration_s: f32,
    /// Share of the time spent rising to the top height (then moving in over the lip).
    pub rise_share: f32,
}

impl MantleMotion {
    /// Pure: the centre at `elapsed_s` (smoothstep on each leg of the path).
    pub fn position(&self, elapsed_s: f32) -> Vec3 {
        let u = (elapsed_s / self.duration_s.max(1e-3)).clamp(0.0, 1.0);
        let smooth = |x: f32| x * x * (3.0 - 2.0 * x);
        let corner = Vec3::new(self.from.x, self.to.y, self.from.z);
        let share = self.rise_share.clamp(0.05, 0.95);
        if u < share {
            self.from.lerp(corner, smooth(u / share))
        } else {
            corner.lerp(self.to, smooth((u - share) / (1.0 - share)))
        }
    }
}

/// `FixedUpdate`, after the settle hold: moves mantling bodies along their path; done -> back to the controller.
pub fn drive_mantles(
    time: Res<Time>,
    mut commands: Commands,
    mut bodies: Query<
        (Entity, &mut MantleMotion, &mut Transform, &mut Velocity, &mut GravityScale, &mut CharacterMotion),
        With<CharacterBody>,
    >,
) {
    let dt = time.delta_secs();
    for (entity, mut mantle, mut transform, mut velocity, mut gravity, mut motion) in &mut bodies {
        mantle.elapsed_s += dt;
        let done = mantle.elapsed_s >= mantle.duration_s;
        transform.translation = mantle.position(mantle.elapsed_s);
        *velocity = Velocity::zero();
        if done {
            commands.entity(entity).remove::<MantleMotion>().insert(TnuaToggle::Enabled);
            gravity.0 = 1.0;
            motion.mantling = false;
        } else {
            commands.entity(entity).insert(TnuaToggle::Disabled);
            gravity.0 = 0.0;
            motion.mantling = true;
        }
    }
}
