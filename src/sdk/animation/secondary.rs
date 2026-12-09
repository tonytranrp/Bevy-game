//! Procedural secondary motion of the whole body, layered on the clips before the foot IK:
//!
//! - **lean**: the body tilts into its acceleration like a person who has to keep the ground force through the
//!   centre of mass: `pitch = k atan(a_forward / g)` (forward when speeding up, back when braking),
//!   `roll = k atan(a_side / g)` into a turn (`a_side = v^2 / r`, so `tan(roll) = v^2 / (g r)` for k = 1), with k and the clamps
//!   from `Design/Research/01_human_locomotion.md` s12.3 (0.7, 15 deg pitch, 20 deg roll), smoothed by springs;
//! - **landing dip**: a landing pushes the pelvis down by its impact speed times `dip_per_mps` (at most `max_dip_m`)
//!   and a spring brings it back (a heavy body sinking into its knees).
//!
//! Both act on the Root bone (it carries the pelvis, torso, head and arms): the lean turns it about the feet
//! (the soles stay where they are, the body tilts over them), the dip lowers it. The foot IK runs next and puts
//! the feet back on the ground. Armour plates: the rig has no loose plates (the shoulder plates follow the
//! shoulder by rule), so there is no follow-through layer; rigid armour does not wobble (research s10).

use bevy::prelude::*;
use serde::Deserialize;

use super::rig::RigBinding;
use super::rig::follow::RigStage;
use crate::sdk::camera::modifiers::smoothing::SpringF32;

/// Gravity used for the lean angles (m/s^2).
const G: f32 = 9.81;
/// Deepest `ChildOf` chain walked when composing a world transform.
const MAX_DEPTH: usize = 64;

/// `character.ron` `secondary`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct SecondaryTuning {
    pub enabled: bool,
    /// Share of the physical lean angle shown.
    pub lean_share: f32,
    pub max_pitch_deg: f32,
    pub max_roll_deg: f32,
    /// Spring half-life of the lean.
    pub lean_half_life_s: f32,
    /// The landing dip: metres per m/s of impact speed, at most `max_dip_m`, recovering with this half-life.
    pub dip_per_mps: f32,
    pub max_dip_m: f32,
    pub dip_half_life_s: f32,
}

impl SecondaryTuning {
    /// The built-in values (kept equal to `character.ron` by its test).
    pub fn fallback() -> Self {
        Self {
            enabled: true,
            lean_share: 0.7,
            max_pitch_deg: 15.0,
            max_roll_deg: 20.0,
            lean_half_life_s: 0.12,
            dip_per_mps: 0.012,
            max_dip_m: 0.08,
            dip_half_life_s: 0.12,
        }
    }

    /// Every rule violation (empty = valid).
    pub fn problems(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if !(0.0..=1.0).contains(&self.lean_share) {
            out.push("secondary.lean_share: 0..=1");
        }
        for v in [self.max_pitch_deg, self.max_roll_deg] {
            if !(v.is_finite() && (0.0..=45.0).contains(&v)) {
                out.push("secondary: lean limits 0..=45 deg");
            }
        }
        for v in [self.lean_half_life_s, self.dip_half_life_s] {
            if !(v.is_finite() && v > 0.0) {
                out.push("secondary: half-lives > 0");
            }
        }
        if !(self.dip_per_mps.is_finite()
            && self.dip_per_mps >= 0.0
            && self.max_dip_m.is_finite()
            && self.max_dip_m >= 0.0)
        {
            out.push("secondary: dip_per_mps and max_dip_m >= 0");
        }
        out
    }
}

/// Pure: the lean (pitch forward +, roll toward the body's right +; radians) for a planar acceleration (world
/// m/s^2) of a body facing `forward` (horizontal unit).
pub fn lean_angles(accel: Vec3, forward: Vec3, tuning: &SecondaryTuning) -> (f32, f32) {
    let forward = forward.with_y(0.0).normalize_or(Vec3::NEG_Z);
    let right = forward.cross(Vec3::Y);
    let a = if accel.is_finite() { accel.with_y(0.0) } else { Vec3::ZERO };
    let k = tuning.lean_share;
    let pitch =
        (k * (a.dot(forward) / G).atan()).clamp(-tuning.max_pitch_deg.to_radians(), tuning.max_pitch_deg.to_radians());
    let roll =
        (k * (a.dot(right) / G).atan()).clamp(-tuning.max_roll_deg.to_radians(), tuning.max_roll_deg.to_radians());
    (pitch, roll)
}

/// Pure: the dip (m, >= 0) for a landing at `impact_mps`.
pub fn landing_dip(impact_mps: f32, tuning: &SecondaryTuning) -> f32 {
    if impact_mps.is_finite() { (impact_mps.max(0.0) * tuning.dip_per_mps).min(tuning.max_dip_m) } else { 0.0 }
}

/// Secondary motion state of one bound character (on its instance, next to the [`RigBinding`]).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct BodyLean {
    pub tuning: SecondaryTuning,
    /// Height of the model's rest soles in the rig's top frame (the lean's pivot height).
    pub sole_height_m: f32,
    /// Written every frame by the character's presentation: planar acceleration (world), facing, weight
    /// (0 in the air), and a landing's impact speed (consumed).
    pub accel: Vec3,
    pub forward: Vec3,
    pub weight: f32,
    pub landing: Option<f32>,
    pub pitch: SpringF32,
    pub roll: SpringF32,
    pub dip: SpringF32,
}

impl BodyLean {
    pub fn new(tuning: SecondaryTuning, sole_height_m: f32) -> Self {
        Self {
            tuning,
            sole_height_m,
            accel: Vec3::ZERO,
            forward: Vec3::NEG_Z,
            weight: 1.0,
            landing: None,
            pitch: SpringF32::default(),
            roll: SpringF32::default(),
            dip: SpringF32::default(),
        }
    }
}

/// Schedules [`lean_bodies`].
pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, lean_bodies.in_set(RigStage::Lean));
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

/// `PostUpdate`, [`RigStage::Lean`]: tilts and dips every bound body.
pub fn lean_bodies(
    time: Res<Time>,
    mut bodies: Query<(&RigBinding, &mut BodyLean)>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
) {
    let dt = time.delta_secs();
    for (binding, mut lean) in &mut bodies {
        let tuning = lean.tuning;
        if !tuning.enabled {
            continue;
        }
        let weight = lean.weight.clamp(0.0, 1.0);
        let (pitch_goal, roll_goal) = lean_angles(lean.accel, lean.forward, &tuning);
        let pitch = lean.pitch.step(pitch_goal * weight, tuning.lean_half_life_s, dt);
        let roll = lean.roll.step(roll_goal * weight, tuning.lean_half_life_s, dt);
        if let Some(impact) = lean.landing.take() {
            // An impulse: the spring starts at the dip and swings back up.
            lean.dip.value = lean.dip.value.max(landing_dip(impact, &tuning));
        }
        let dip = lean.dip.step(0.0, tuning.dip_half_life_s, dt).max(0.0);
        let root = binding.root.0;
        let Some(rig_parent) = parents.get(root).ok().map(ChildOf::parent) else { continue };
        let Some(rig_world) = world_of(rig_parent, &parents, &transforms) else { continue };
        let forward = lean.forward.with_y(0.0).normalize_or(Vec3::NEG_Z);
        let right = forward.cross(Vec3::Y);
        // World tilt: pitch forward = turn about the right axis toward forward; roll right = about forward.
        let tilt = Quat::from_axis_angle(right, -pitch) * Quat::from_axis_angle(forward, roll);
        let pivot = rig_world.transform_point(Vec3::Y * lean.sole_height_m);
        let Ok(mut root_transform) = transforms.get_mut(root) else { continue };
        if pitch.abs() < 1e-6 && roll.abs() < 1e-6 && dip < 1e-6 {
            continue;
        }
        // The Root in world space, turned about the feet, lowered by the dip, back into its parent's frame.
        let world_root = rig_world.mul_transform(*root_transform);
        let turned_translation = pivot + tilt * (world_root.translation - pivot) - Vec3::Y * dip;
        let turned_rotation = tilt * world_root.rotation;
        let inverse = rig_world.rotation.inverse();
        let scale = rig_world.scale.max(Vec3::splat(1e-6));
        root_transform.translation = inverse * (turned_translation - rig_world.translation) / scale;
        root_transform.rotation = (inverse * turned_rotation).normalize();
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn lean_follows_acceleration_and_turns() {
        let t = SecondaryTuning::fallback();
        // Speeding up at 3.6 m/s^2 (the run start): 0.7 x atan(3.6 / 9.81) = 14.1 deg forward.
        let (pitch, roll) = lean_angles(Vec3::NEG_Z * 3.6, Vec3::NEG_Z, &t);
        assert!((pitch.to_degrees() - 14.08).abs() < 0.05, "{}", pitch.to_degrees());
        assert!(roll.abs() < 1e-6);
        // Braking hard: clamped at 15 deg back.
        let (pitch, _) = lean_angles(Vec3::Z * 20.0, Vec3::NEG_Z, &t);
        assert!((pitch.to_degrees() + 15.0).abs() < 1e-3);
        // Turning right at 4 m/s on a 4 m radius: a = 4 m/s^2 toward the centre (the right): tan = v^2 / (g r).
        let (_, roll) = lean_angles(Vec3::X * 4.0, Vec3::NEG_Z, &t);
        let physical = (16.0f32 / (9.81 * 4.0)).atan();
        assert!((roll - 0.7 * physical).abs() < 1e-4, "{} vs 0.7 x {}", roll.to_degrees(), physical.to_degrees());
        assert_eq!(lean_angles(Vec3::NAN, Vec3::NEG_Z, &t), (0.0, 0.0));
        assert!(t.problems().is_empty());
    }

    #[test]
    fn landing_dip_scales_with_impact() {
        let t = SecondaryTuning::fallback();
        assert!((landing_dip(4.0, &t) - 0.048).abs() < 1e-6);
        crate::utils::testing::assert_exact_eq!(landing_dip(30.0, &t), t.max_dip_m);
        crate::utils::testing::assert_exact_eq!(landing_dip(f32::NAN, &t), 0.0);
        crate::utils::testing::assert_exact_eq!(landing_dip(-3.0, &t), 0.0);
    }

    proptest! {
        #[test]
        fn lean_stays_in_its_limits(ax in -100.0f32..100.0, az in -100.0f32..100.0, yaw in -3.2f32..3.2) {
            let t = SecondaryTuning::fallback();
            let forward = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
            let (pitch, roll) = lean_angles(Vec3::new(ax, 0.0, az), forward, &t);
            prop_assert!(pitch.abs() <= t.max_pitch_deg.to_radians() + 1e-5);
            prop_assert!(roll.abs() <= t.max_roll_deg.to_radians() + 1e-5);
        }
    }

    /// A model under a parent turned 180 degrees (like the game's) leaning forward keeps its soles' point and
    /// tips its Root forward.
    #[test]
    fn leaning_turns_the_root_about_the_feet() {
        use bevy::time::TimeUpdateStrategy;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(1.0 / 60.0)))
            .configure_sets(PostUpdate, RigStage::Lean)
            .add_plugins(plugin);
        let player = app.world_mut().spawn(Transform::from_xyz(3.0, 1.0, 0.0)).id();
        let instance = app
            .world_mut()
            .spawn((
                Transform::from_xyz(0.0, 0.95, 0.0).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
                ChildOf(player),
            ))
            .id();
        let rig = app.world_mut().spawn((Transform::IDENTITY, ChildOf(instance))).id();
        let root = app.world_mut().spawn((Transform::IDENTITY, ChildOf(rig))).id();
        let head = app.world_mut().spawn((Transform::from_xyz(0.0, 0.8, 0.0), ChildOf(root))).id();
        let mut lean = BodyLean::new(SecondaryTuning::fallback(), -0.95);
        lean.accel = Vec3::NEG_Z * 3.6;
        lean.forward = Vec3::NEG_Z;
        app.world_mut().spawn((RigBinding { legs: Vec::new(), root: (root, Vec3::ZERO), root_rest_blend: 0.0 }, lean));
        // The lean writes Root every frame from its current value: reset it like the clips do.
        app.add_systems(
            PostUpdate,
            (move |mut q: Query<&mut Transform>| {
                if let Ok(mut t) = q.get_mut(root) {
                    *t = Transform::IDENTITY;
                }
            })
            .before(RigStage::Lean),
        );
        for _ in 0..90 {
            app.update();
        }
        let head_at = app.world().get::<GlobalTransform>(head).expect("head").translation();
        // The head (1.75 m above the feet at (3, 1, 0)) moved forward (-Z) by ~ 1.75 sin(14.1 deg) = 0.43 m.
        assert!((head_at.z + 0.43).abs() < 0.03, "{head_at}");
        let feet_at =
            app.world().get::<GlobalTransform>(root).expect("root").transform_point(Vec3::new(0.0, -0.95, 0.0));
        assert!((feet_at - Vec3::new(3.0, 1.0, 0.0)).length() < 1e-3, "the soles stay: {feet_at}");
    }
}
