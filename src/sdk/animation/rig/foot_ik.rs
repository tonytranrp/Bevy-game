//! Foot IK and pelvis height on uneven ground, applied live after the clips (see `ik.rs` for the solver).
//!
//! The clips are authored on flat ground: the *feet plane* is where the model's rest soles are (the player's
//! feet). Every frame, per bound character with a [`FootIk`]:
//!
//! 1. forward kinematics of each leg from the animated local transforms (propagation has not run yet);
//! 2. one ray straight down at each animated ankle ([`GroundProbe`]); the foot's offset is the ground's height
//!    there relative to the feet plane (plus the lift of a sole tilted to a slope), clamped;
//! 3. the pelvis (the Root bone, so the whole body) drops by the lower foot's offset; relative to it every
//!    foot target is then at or above the animated ankle, i.e. reachable by bending the knee;
//! 4. each leg is solved toward animated ankle + offset, the sole turned to the ground's normal by how planted
//!    the clip has that foot (its animated sole height, `contact_m`);
//! 5. offsets and the pelvis drop go through critically damped springs toward their values scaled by
//!    [`FootIk::weight`] (written by the character's presentation: 1 on the ground, 0 in the air); the sole
//!    tilt is scaled by it too. Weight 0 with settled springs leaves the clip pose untouched.
//!
//! Runs in [`RigStage::FootIk`]: after the root height cancel and before the helper / knee link followers,
//! which re-derive the helpers from the solved main joints.

use bevy::prelude::*;

use super::binding::{BoundIkChain, BoundLeg, RigBinding};
use super::follow::RigStage;
use super::ik::{ANKLE_INV, ChainJoint, Frame, LegChain, LegGoal, ankle_error, forward, solve_leg};
use super::maths::{joint_rotation, read_back};
use crate::sdk::animation::config::FootIkTuning;
use crate::sdk::camera::modifiers::smoothing::SpringF32;
use crate::sdk::physics::GroundProbe;

/// Below this weight and with settled springs the clip pose is left untouched.
const IDLE_WEIGHT: f32 = 1e-4;
/// Deepest `ChildOf` chain walked when composing a world transform.
const MAX_DEPTH: usize = 64;

/// What the foot IK did last frame, per leg (left, right as bound) — for logs and tests.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FootIkReport {
    /// Ground height under each foot (world y), if a ray hit.
    pub ground: [Option<f32>; 2],
    /// Smoothed foot offsets and pelvis drop (m, weighted).
    pub offsets: [f32; 2],
    pub pelvis_drop: f32,
    /// 0..1 how planted each foot is in the clip.
    pub planted: [f32; 2],
    /// Distance between each solved ankle and its target (m).
    pub ankle_error_m: [f32; 2],
}

/// Foot IK state of one bound character (on the same entity as its [`RigBinding`]).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct FootIk {
    pub tuning: FootIkTuning,
    /// Height of the model's rest soles in the rig's top frame (m), i.e. where the clips' ground is.
    pub sole_height_m: f32,
    /// 0..1, how much of the IK applies (0 in the air).
    pub weight: f32,
    pub feet: [SpringF32; 2],
    pub pelvis: SpringF32,
    pub report: FootIkReport,
}

impl FootIk {
    pub fn new(tuning: FootIkTuning, sole_height_m: f32) -> Self {
        Self {
            tuning,
            sole_height_m,
            weight: 1.0,
            feet: [SpringF32::default(); 2],
            pelvis: SpringF32::default(),
            report: FootIkReport::default(),
        }
    }

    fn settled(&self) -> bool {
        self.weight <= IDLE_WEIGHT
            && self.pelvis.value.abs() < 1e-5
            && self.feet.iter().all(|spring| spring.value.abs() < 1e-5)
    }
}

/// Schedules [`solve_feet`].
pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, solve_feet.in_set(RigStage::FootIk));
}

/// Pure: 0 at or below `a`, 1 at or above `b`.
fn ramp(x: f32, (a, b): (f32, f32)) -> f32 {
    if x.is_nan() || x <= a {
        0.0
    } else if x >= b {
        1.0
    } else {
        (x - a) / (b - a)
    }
}

/// Pure: the rotation that tilts world up onto `normal`, at most `max_rad`.
pub fn ground_tilt(normal: Vec3, max_rad: f32) -> Quat {
    let Some(normal) = normal.try_normalize().filter(|n| n.y > 0.0) else { return Quat::IDENTITY };
    let full = Quat::from_rotation_arc(Vec3::Y, normal);
    let angle = normal.angle_between(Vec3::Y);
    if angle <= max_rad || angle <= f32::EPSILON {
        full
    } else {
        Quat::IDENTITY.slerp(full, (max_rad / angle).clamp(0.0, 1.0))
    }
}

/// Pure: a foot's raw offset from the feet plane: ground height there minus the plane, plus the lift of a sole
/// lying on a tilted ground (the ankle stays `ankle_height` above it along the normal), clamped.
pub fn foot_offset(ground_y: f32, plane_y: f32, tilted_up: Vec3, ankle_height: f32, tuning: &FootIkTuning) -> f32 {
    let lift = if tilted_up.y > 0.1 { ankle_height * (1.0 / tilted_up.y - 1.0) } else { 0.0 };
    let offset = ground_y - plane_y + lift;
    if offset.is_finite() { offset.clamp(-tuning.max_drop_m, tuning.max_raise_m) } else { 0.0 }
}

/// Pure: the pelvis drop for two foot offsets (never up, at most `max_pelvis_drop_m`).
pub fn pelvis_drop(offsets: [f32; 2], tuning: &FootIkTuning) -> f32 {
    offsets.into_iter().fold(0.0_f32, f32::min).max(-tuning.max_pelvis_drop_m)
}

/// The world transform of `entity`, composed from local transforms up its `ChildOf` chain.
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

/// A leg's chain as the clips left it this frame (local transforms -> poses), limits widened to include the
/// animated pose (the IK never snaps a clip pose back into range).
fn animated_chain(
    leg: &BoundLeg,
    ik: &BoundIkChain,
    transforms: &Query<&mut Transform>,
) -> Option<(LegChain, [Entity; 6])> {
    let mut chain =
        [ChainJoint { offset: Vec3::ZERO, rest: Quat::IDENTITY, axis: Vec3::X, pose: 0.0, limits: (0.0, 0.0) }; 6];
    let mut entities = [Entity::PLACEHOLDER; 6];
    for ((slot, entity), &index) in chain.iter_mut().zip(entities.iter_mut()).zip(&ik.joints) {
        let bone = leg.joints.get(index)?;
        let (lo, hi) = leg.limits.get(index).copied()?;
        let local = transforms.get(bone.entity).ok()?;
        let pose = read_back(bone.rest_local, bone.axis_local, local.rotation);
        *slot = ChainJoint {
            offset: local.translation,
            rest: bone.rest_local,
            axis: bone.axis_local,
            pose,
            limits: (lo.min(pose), hi.max(pose)),
        };
        *entity = bone.entity;
    }
    Some((chain, entities))
}

fn frame_of(transform: &Transform) -> Frame {
    Frame { position: transform.translation, rotation: transform.rotation }
}

/// One leg's measurements before solving.
struct LegSample {
    chain: LegChain,
    entities: [Entity; 6],
    ankle: Vec3,
    sole_up: Vec3,
    foot_up_local: Vec3,
    planted: f32,
    offset: f32,
    tilt: Quat,
    ground: Option<f32>,
}

/// `PostUpdate`, [`RigStage::FootIk`]: solves every bound character's feet (see the module doc).
pub fn solve_feet(
    time: Res<Time>,
    probe: GroundProbe,
    mut rigs: Query<(&RigBinding, &mut FootIk)>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
) {
    let dt = time.delta_secs();
    for (binding, mut ik) in &mut rigs {
        if !ik.tuning.enabled || ik.settled() {
            continue;
        }
        let tuning = ik.tuning;
        let weight = ik.weight.clamp(0.0, 1.0);
        let root = binding.root.0;
        let Some(rig_parent) = parents.get(root).ok().map(ChildOf::parent) else { continue };
        let Some(rig_world) = world_of(rig_parent, &parents, &transforms) else { continue };
        let plane_y = rig_world.transform_point(Vec3::Y * ik.sole_height_m).y;

        let mut samples: Vec<LegSample> = Vec::with_capacity(2);
        for leg in &binding.legs {
            let Some(chain_info) = leg.ik else { continue };
            let Some((chain, entities)) = animated_chain(leg, &chain_info, &transforms) else { continue };
            let Some(pelvis) = parents.get(entities[0]).ok().map(ChildOf::parent) else { continue };
            let Some(pelvis_world) = world_of(pelvis, &parents, &transforms) else { continue };
            let frames = forward(frame_of(&pelvis_world), &chain);
            let ankle = frames[ANKLE_INV].position;
            let sole_up = frames[ANKLE_INV].rotation * chain_info.foot_up_local;
            let ankle_height = chain_info.ankle_rest_y - ik.sole_height_m;
            let planted = 1.0 - ramp(ankle.y - plane_y - ankle_height, tuning.contact_m);
            let origin = Vec3::new(ankle.x, plane_y + tuning.ray_up_m, ankle.z);
            let hit = probe.down(origin, tuning.ray_up_m + tuning.ray_down_m);
            let tilt = hit.map_or(Quat::IDENTITY, |hit| ground_tilt(hit.normal, tuning.max_tilt_deg.to_radians()));
            let tilted_up = Quat::IDENTITY.slerp(tilt, planted) * Vec3::Y;
            let offset = hit.map_or(0.0, |hit| foot_offset(hit.point.y, plane_y, tilted_up, ankle_height, &tuning));
            samples.push(LegSample {
                chain,
                entities,
                ankle,
                sole_up,
                foot_up_local: chain_info.foot_up_local,
                planted,
                offset,
                tilt,
                ground: hit.map(|hit| hit.point.y),
            });
        }
        let mut raw = [0.0_f32; 2];
        for (slot, sample) in raw.iter_mut().zip(&samples) {
            *slot = sample.offset * weight;
        }
        let drop_goal = pelvis_drop(raw, &tuning);
        let drop = ik.pelvis.step(drop_goal, tuning.pelvis_half_life_s, dt);
        let mut offsets = [0.0_f32; 2];
        for ((spring, offset), goal) in ik.feet.iter_mut().zip(offsets.iter_mut()).zip(raw) {
            *offset = spring.step(goal, tuning.foot_half_life_s, dt);
        }

        // The pelvis: the Root bone carries the whole body; a world drop in its parent's frame.
        if let Ok(mut root_transform) = transforms.get_mut(root) {
            let scale = rig_world.scale.max(Vec3::splat(1e-6));
            root_transform.translation += (rig_world.rotation.inverse() * (Vec3::Y * drop)) / scale;
        }
        let mut report = FootIkReport { pelvis_drop: drop, offsets, ..default() };
        for (side, sample) in samples.iter().enumerate() {
            let Some(pelvis) = parents.get(sample.entities[0]).ok().map(ChildOf::parent) else { continue };
            let Some(pelvis_world) = world_of(pelvis, &parents, &transforms) else { continue };
            let base = frame_of(&pelvis_world);
            let offset = offsets.get(side).copied().unwrap_or(0.0);
            let target = sample.ankle + Vec3::Y * offset;
            let wanted_up = Quat::IDENTITY.slerp(sample.tilt, sample.planted * weight) * sample.sole_up;
            // Solve in the pelvis frame.
            let inverse = base.rotation.inverse();
            let local_target = inverse * (target - base.position);
            let goal = LegGoal { ankle: local_target, sole: Some((sample.foot_up_local, inverse * wanted_up)) };
            let solved = solve_leg(&sample.chain, Frame::IDENTITY, goal, usize::try_from(tuning.passes).unwrap_or(1));
            // The weight is already in the (smoothed) offsets and the tilt: with both at zero the solve gives
            // back the clip's pose, so leaving the air blends in without a pop.
            for (joint, entity) in solved.iter().zip(sample.entities) {
                if let Ok(mut transform) = transforms.get_mut(entity) {
                    transform.rotation = joint_rotation(joint.rest, joint.axis, joint.pose);
                }
            }
            if let (Some(error), Some(ground), Some(planted)) =
                (report.ankle_error_m.get_mut(side), report.ground.get_mut(side), report.planted.get_mut(side))
            {
                *error = ankle_error(&solved, Frame::IDENTITY, local_target);
                *ground = sample.ground;
                *planted = sample.planted;
            }
        }
        ik.report = report;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tuning() -> FootIkTuning {
        crate::sdk::animation::config::CharacterTuning::fallback().foot_ik
    }

    #[test]
    fn offsets_and_pelvis() {
        let t = tuning();
        assert!((foot_offset(1.2, 1.0, Vec3::Y, 0.13, &t) - 0.2).abs() < 1e-5);
        assert!((foot_offset(0.0, 1.0, Vec3::Y, 0.13, &t) + t.max_drop_m).abs() < 1e-6, "clamped");
        // A sole on a 25 degree slope: the ankle sits h (1/cos - 1) higher above the hit under it.
        let up = Quat::from_rotation_x(25f32.to_radians()) * Vec3::Y;
        let lift = foot_offset(1.0, 1.0, up, 0.13, &t);
        assert!((lift - 0.13 * (1.0 / 25f32.to_radians().cos() - 1.0)).abs() < 1e-5, "{lift}");
        crate::utils::testing::assert_exact_eq!(foot_offset(f32::NAN, 1.0, Vec3::Y, 0.13, &t), 0.0);
        crate::utils::testing::assert_exact_eq!(pelvis_drop([0.1, 0.05], &t), 0.0, "never up");
        crate::utils::testing::assert_exact_eq!(pelvis_drop([0.1, -0.2], &t), -0.2);
        crate::utils::testing::assert_exact_eq!(pelvis_drop([-1.0, 0.0], &t), -t.max_pelvis_drop_m);
    }

    #[test]
    fn ground_tilt_is_clamped() {
        let n = Quat::from_rotation_z(0.3) * Vec3::Y;
        assert!((ground_tilt(n, 1.0) * Vec3::Y - n).length() < 1e-5);
        let clamped = ground_tilt(n, 0.1) * Vec3::Y;
        assert!((clamped.angle_between(Vec3::Y) - 0.1).abs() < 1e-4);
        assert_eq!(ground_tilt(Vec3::NEG_Y, 1.0), Quat::IDENTITY, "an upside-down normal is ignored");
        assert_eq!(ground_tilt(Vec3::NAN, 1.0), Quat::IDENTITY);
    }

    #[test]
    fn ramp_is_clamped_and_nan_safe() {
        crate::utils::testing::assert_exact_eq!(ramp(0.0, (0.03, 0.1)), 0.0);
        crate::utils::testing::assert_exact_eq!(ramp(0.2, (0.03, 0.1)), 1.0);
        crate::utils::testing::assert_exact_eq!(ramp(f32::NAN, (0.03, 0.1)), 0.0);
    }
}
