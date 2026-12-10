//! Head look-at (gaze): a rigid head node turned toward a world point about its own origin (the Sentinel's
//! `Body_Head` sits on the neck at its origin), layered after the clips, the foot IK and the followers.
//!
//! Eye-head coordination from `Design/Research/02_human_vision_and_camera.md` s8.2 (the visor stands in for
//! the eyes, so the head does what eyes + head do for a human):
//! - targets within `visor_zone_deg` of the head's rest forward move nothing (the visor's share);
//! - beyond it the head turns `head_share` x (angle - zone) (Stahl's 0.77 slope), clamped to the comfortable
//!   neck range (yaw +/-60, pitch -40 / +35 deg);
//! - a target further than `release_deg` off the body's forward is dropped (the head returns forward) and
//!   only taken again below `acquire_deg` (hysteresis);
//! - the head moves on critically damped springs (alert / aim / idle half-lives chosen by the caller).
//!
//! The world point (and which half-life) is chosen by the character's rules (`logic/character/gaze.rs`);
//! this module only turns the head. Pure maths first, then [`aim_heads`] (`PostUpdate`, [`RigStage::Gaze`]).

use bevy::prelude::*;
use serde::Deserialize;

use super::rig::follow::RigStage;
use crate::sdk::camera::modifiers::smoothing::SpringF32;

/// Deepest `ChildOf` chain walked when composing a world transform.
const MAX_DEPTH: usize = 64;

/// `character.ron` `gaze`: limits and timings of the head look-at.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct GazeTuning {
    pub enabled: bool,
    /// Within this angle of the head's forward only the visor would move (no head turn).
    pub visor_zone_deg: f32,
    /// Head share of the angle beyond the visor zone.
    pub head_share: f32,
    /// Comfortable head range: yaw either side, pitch down and up.
    pub yaw_limit_deg: f32,
    pub pitch_down_deg: f32,
    pub pitch_up_deg: f32,
    /// A target is taken below `acquire_deg` off the body's forward and dropped beyond `release_deg`.
    pub acquire_deg: f32,
    pub release_deg: f32,
    /// A new target is looked at this long after it is chosen (visor latency + head start).
    pub latency_s: f32,
    /// Spring half-lives: aiming, alert orienting (points of interest, the camera), idle glances.
    pub aim_half_life_s: f32,
    pub alert_half_life_s: f32,
    pub idle_half_life_s: f32,
    /// Points of interest: within this range and this angle of the body's forward, looked at this high
    /// above their origin.
    pub poi_range_m: f32,
    pub poi_cone_deg: f32,
    pub poi_height_m: f32,
    /// Idle glances: every `.0..=.1` s, dwelling `.0..=.1` s, `.0..=.1` deg to a side.
    pub glance_every_s: (f32, f32),
    pub glance_dwell_s: (f32, f32),
    pub glance_yaw_deg: (f32, f32),
    /// Looking back at a camera in front of the face: at most this long, then away.
    pub camera_stare_s: f32,
    /// The camera counts as "in front" within this angle of the body's forward (seen from the body).
    pub camera_front_deg: f32,
    /// The camera's aim leads the head once it is this far off the body's forward.
    pub follow_aim_deg: f32,
    /// While moving the head rests on a point this far ahead on the ground.
    pub walk_fixation_m: f32,
    /// Distances (m) of the points the head looks at: along the aim while aiming, along the camera's view when it
    /// leads the head, and to the side on an idle glance.
    pub aim_point_m: f32,
    pub follow_aim_point_m: f32,
    pub glance_point_m: f32,
    /// Height of the visor above the feet (m), where the rules look from.
    pub eye_height_m: f32,
    /// The look-at fades out between these planar speeds (fast turns while sprinting).
    pub sprint_fade_mps: (f32, f32),
}

impl GazeTuning {
    /// The built-in values (kept equal to `character.ron` by its test).
    pub fn fallback() -> Self {
        Self {
            enabled: true,
            visor_zone_deg: 12.0,
            head_share: 0.8,
            yaw_limit_deg: 60.0,
            pitch_down_deg: 40.0,
            pitch_up_deg: 35.0,
            acquire_deg: 80.0,
            release_deg: 90.0,
            latency_s: 0.15,
            aim_half_life_s: 0.06,
            alert_half_life_s: 0.1,
            idle_half_life_s: 0.3,
            poi_range_m: 25.0,
            poi_cone_deg: 60.0,
            poi_height_m: 0.8,
            glance_every_s: (3.0, 8.0),
            glance_dwell_s: (0.5, 2.0),
            glance_yaw_deg: (10.0, 40.0),
            camera_stare_s: 2.5,
            camera_front_deg: 50.0,
            follow_aim_deg: 20.0,
            walk_fixation_m: 6.0,
            aim_point_m: 30.0,
            follow_aim_point_m: 10.0,
            glance_point_m: 5.0,
            eye_height_m: 1.75,
            sprint_fade_mps: (5.0, 6.5),
        }
    }

    /// Every rule violation, as text (empty = valid).
    pub fn problems(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        let positive = [
            self.head_share,
            self.yaw_limit_deg,
            self.pitch_down_deg,
            self.pitch_up_deg,
            self.aim_half_life_s,
            self.alert_half_life_s,
            self.idle_half_life_s,
            self.poi_range_m,
            self.camera_stare_s,
            self.walk_fixation_m,
            self.aim_point_m,
            self.follow_aim_point_m,
            self.glance_point_m,
            self.eye_height_m,
        ];
        if positive.iter().any(|v| !(v.is_finite() && *v > 0.0)) {
            out.push("gaze: shares, limits, half-lives and distances must be > 0");
        }
        if !(0.0..=1.0).contains(&self.head_share) {
            out.push("gaze.head_share: 0..=1");
        }
        if !(self.acquire_deg.is_finite() && self.acquire_deg > 0.0 && self.release_deg >= self.acquire_deg) {
            out.push("gaze: 0 < acquire_deg <= release_deg");
        }
        for (a, b) in [self.glance_every_s, self.glance_dwell_s, self.glance_yaw_deg, self.sprint_fade_mps] {
            if !(a.is_finite() && b.is_finite() && a >= 0.0 && b > a) {
                out.push("gaze: ranges need 0 <= min < max");
            }
        }
        for v in [self.visor_zone_deg, self.latency_s, self.poi_cone_deg, self.poi_height_m, self.camera_front_deg] {
            if !(v.is_finite() && v >= 0.0) {
                out.push("gaze: zones, latency, cones and heights must be >= 0");
            }
        }
        out
    }
}

/// Pure: yaw and pitch (radians) of a direction in the head's parent frame, forward = +Z, left = +X, up = +Y
/// (the glTF character's frame). Yaw > 0 turns toward +X.
pub fn yaw_pitch_local(direction: Vec3) -> Option<(f32, f32)> {
    let d = direction.try_normalize()?;
    Some((d.x.atan2(d.z), d.y.clamp(-1.0, 1.0).asin()))
}

/// Pure: the head's share of a gaze angle (radians): nothing inside the visor zone, then `share` x the rest,
/// clamped to `limit`.
pub fn head_share(angle: f32, zone_rad: f32, share: f32, (lo, hi): (f32, f32)) -> f32 {
    if !angle.is_finite() {
        return 0.0;
    }
    let beyond = (angle.abs() - zone_rad).max(0.0) * angle.signum() * share;
    beyond.clamp(lo, hi)
}

/// Pure: the head's wanted (yaw, pitch) for a direction in its parent frame.
pub fn head_angles(direction: Vec3, tuning: &GazeTuning) -> (f32, f32) {
    let Some((yaw, pitch)) = yaw_pitch_local(direction) else { return (0.0, 0.0) };
    let zone = tuning.visor_zone_deg.to_radians();
    let yaw_limit = tuning.yaw_limit_deg.to_radians();
    (
        head_share(yaw, zone, tuning.head_share, (-yaw_limit, yaw_limit)),
        head_share(
            pitch,
            zone,
            tuning.head_share,
            (-tuning.pitch_down_deg.to_radians(), tuning.pitch_up_deg.to_radians()),
        ),
    )
}

/// Pure: the head's local rotation for (yaw, pitch): yaw about the parent's up, then pitch about the turned
/// head's left axis (+X; a positive pitch looks up, i.e. turns +Z toward +Y).
pub fn head_rotation(rest: Quat, yaw: f32, pitch: f32) -> Quat {
    (Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch) * rest).normalize()
}

/// A head that looks at things (on the character's bound instance).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct HeadLook {
    pub tuning: GazeTuning,
    /// The head node and its rest local rotation.
    pub head: Entity,
    pub rest: Quat,
    /// The world point to look at (`None`: forward) and the spring half-life to get there; written by the
    /// character's rules every frame.
    pub target: Option<Vec3>,
    pub half_life_s: f32,
    /// 0..1, how much of the look-at shows.
    pub weight: f32,
    pub yaw: SpringF32,
    pub pitch: SpringF32,
}

impl HeadLook {
    pub fn new(tuning: GazeTuning, head: Entity, rest: Quat) -> Self {
        Self {
            tuning,
            head,
            rest,
            target: None,
            half_life_s: tuning.idle_half_life_s,
            weight: 1.0,
            yaw: SpringF32::default(),
            pitch: SpringF32::default(),
        }
    }
}

/// Schedules [`aim_heads`].
pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, aim_heads.in_set(RigStage::Gaze));
}

fn world_of(entity: Entity, parents: &Query<&ChildOf>, transforms: &Query<&mut Transform>) -> Option<Transform> {
    let mut world = *transforms.get(entity).ok()?;
    let mut current = entity;
    for _ in 0..MAX_DEPTH {
        let Ok(child_of) = parents.get(current) else { return Some(world) };
        current = child_of.parent();
        world = transforms.get(current).ok()?.mul_transform(world);
    }
    None
}

/// `PostUpdate`, [`RigStage::Gaze`]: turns every [`HeadLook`]'s head toward its target.
pub fn aim_heads(
    time: Res<Time>,
    mut looks: Query<&mut HeadLook>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
) {
    let dt = time.delta_secs();
    for mut look in &mut looks {
        let tuning = look.tuning;
        let Some(parent) = parents.get(look.head).ok().map(ChildOf::parent) else { continue };
        let (Some(parent_world), Ok(head_local)) = (world_of(parent, &parents, &transforms), transforms.get(look.head))
        else {
            continue;
        };
        let head_position = parent_world.transform_point(head_local.translation);
        let weight = if tuning.enabled { look.weight.clamp(0.0, 1.0) } else { 0.0 };
        let (yaw_goal, pitch_goal) = look
            .target
            .filter(|target| target.is_finite())
            .map(|target| parent_world.rotation.inverse() * (target - head_position))
            .map_or((0.0, 0.0), |local| head_angles(local, &tuning));
        let half_life = look.half_life_s;
        let yaw = look.yaw.step(yaw_goal * weight, half_life, dt);
        let pitch = look.pitch.step(pitch_goal * weight, half_life, dt);
        let rotation = head_rotation(look.rest, yaw, pitch);
        if let Ok(mut transform) = transforms.get_mut(look.head)
            && transform.rotation != rotation
        {
            transform.rotation = rotation;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn angles_in_the_character_frame() {
        let (yaw, pitch) = yaw_pitch_local(Vec3::X).expect("dir");
        assert!((yaw - FRAC_PI_2).abs() < 1e-6 && pitch.abs() < 1e-6, "left is +yaw");
        let (_, pitch) = yaw_pitch_local(Vec3::new(0.0, 1.0, 1.0)).expect("dir");
        assert!((pitch - FRAC_PI_2 / 2.0).abs() < 1e-6);
        assert_eq!(yaw_pitch_local(Vec3::ZERO), None);
    }

    #[test]
    fn visor_zone_share_and_limits() {
        let t = GazeTuning::fallback();
        let deg = |d: f32| d.to_radians();
        let share = |a: f32| head_share(deg(a), deg(12.0), 0.8, (deg(-60.0), deg(60.0))).to_degrees();
        crate::utils::testing::assert_exact_eq!(share(10.0), 0.0, "inside the visor zone");
        assert!((share(42.0) - 24.0).abs() < 1e-4, "0.8 x (42 - 12)");
        assert!((share(-42.0) + 24.0).abs() < 1e-4);
        assert!((share(150.0) - 60.0).abs() < 1e-4, "clamped");
        crate::utils::testing::assert_exact_eq!(share(f32::NAN), 0.0);
        // Looking up 80 degrees: pitch capped at +35.
        let (_, pitch) = head_angles(Vec3::new(0.0, 80f32.to_radians().tan(), 1.0), &t);
        assert!((pitch.to_degrees() - 35.0).abs() < 1e-3);
        let (_, pitch) = head_angles(Vec3::new(0.0, -10.0, 1.0), &t);
        assert!((pitch.to_degrees() + 40.0).abs() < 1e-3);
        assert!(t.problems().is_empty(), "{:?}", t.problems());
    }

    #[test]
    fn head_rotation_points_forward_at_the_angles() {
        let q = head_rotation(Quat::IDENTITY, 0.5, 0.3);
        let forward = q * Vec3::Z;
        let (yaw, pitch) = yaw_pitch_local(forward).expect("dir");
        assert!((yaw - 0.5).abs() < 1e-5 && (pitch - 0.3).abs() < 1e-5, "{yaw} {pitch}");
    }

    proptest! {
        #[test]
        fn head_angles_stay_in_the_limits(x in -10.0f32..10.0, y in -10.0f32..10.0, z in -10.0f32..10.0) {
            let t = GazeTuning::fallback();
            let (yaw, pitch) = head_angles(Vec3::new(x, y, z), &t);
            prop_assert!(yaw.abs() <= t.yaw_limit_deg.to_radians() + 1e-5);
            prop_assert!(pitch >= -t.pitch_down_deg.to_radians() - 1e-5 && pitch <= t.pitch_up_deg.to_radians() + 1e-5);
        }
    }

    /// A head under a parent turned 180 degrees (like the model under the player) looks at a target to the
    /// player's right: after the spring settles, the head's world forward points at it (within the visor
    /// zone's remainder), and the rotation happens about the head's own origin.
    #[test]
    fn heads_turn_toward_targets_in_an_app() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)))
            .configure_sets(PostUpdate, RigStage::Gaze)
            .add_plugins(plugin);
        let model =
            app.world_mut().spawn(Transform::from_xyz(0.0, 1.0, 0.0).with_rotation(Quat::from_rotation_y(PI))).id();
        let head = app.world_mut().spawn((Transform::from_xyz(0.0, 0.66, 0.0), ChildOf(model))).id();
        let mut look = HeadLook::new(GazeTuning::fallback(), head, Quat::IDENTITY);
        // The model faces world -Z; a target 40 degrees to its right (world +X side).
        let eye = Vec3::new(0.0, 1.66, 0.0);
        let target = eye + Quat::from_rotation_y(-40f32.to_radians()) * Vec3::NEG_Z * 5.0;
        look.target = Some(target);
        look.half_life_s = 0.1;
        let holder = app.world_mut().spawn(look).id();
        for _ in 0..90 {
            app.update();
        }
        let global = app.world().get::<GlobalTransform>(head).expect("head").compute_transform();
        assert!((global.translation - eye).length() < 1e-4, "turns about its own origin");
        let forward = global.rotation * Vec3::Z;
        let off = forward.angle_between(target - eye).to_degrees();
        // 40 deg: the head turns 0.8 x 28 = 22.4 deg; 17.6 deg remain for the visor.
        assert!((off - 17.6).abs() < 0.3, "{off}");
        assert!(forward.x > 0.0, "toward world +X (the model's right)");
        // No target: back to rest.
        app.world_mut().get_mut::<HeadLook>(holder).expect("look").target = None;
        for _ in 0..90 {
            app.update();
        }
        let global = app.world().get::<GlobalTransform>(head).expect("head").compute_transform();
        assert!((global.rotation * Vec3::Z).angle_between(Vec3::NEG_Z) < 1e-3);
    }

    use std::f32::consts::PI;
}
