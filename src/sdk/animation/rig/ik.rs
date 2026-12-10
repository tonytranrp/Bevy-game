//! Leg IK for the Sentinel's single-axis leg joints, pure maths (no ECS).
//!
//! A leg chain is six hinges, root first: hip flexion, abduction, rotation (one shared pivot), knee, ankle
//! flexion, ankle inversion. [`solve_leg`] moves the chain's end (the ankle) to a target and turns the foot's
//! sole normal toward a wanted up, never leaving any joint's limits:
//!
//! 1. the knee, in closed form: turning the ankle about the knee hinge by `d` changes the hip-to-ankle
//!    distance as `|u|^2 + |v|^2 - 2 (c0 + c1 cos d + c2 sin d)`, so the distance to the target fixes `d`
//!    (two roots; the one nearest the current pose inside the limits wins);
//! 2. hip flexion and abduction by Levenberg-Marquardt on the ankle position (the hip rotation keeps its animated
//!    value);
//! 3. ankle flexion and inversion by the same descent on the sole normal.
//!
//! The ankle flexion pivot is not the inversion pivot (18 mm apart on the Sentinel), so the three steps run
//! for a few passes. Everything is in the frame of the chain's parent (the pelvis).

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::maths::joint_rotation;

/// Index of each hinge in a [`LegChain`].
pub const HIP_FLEX: usize = 0;
pub const HIP_ABD: usize = 1;
/// Hip rotation (index 2) is never moved by the solver: it keeps the clip's value.
pub const KNEE: usize = 3;
pub const ANKLE_FLEX: usize = 4;
pub const ANKLE_INV: usize = 5;

/// CCD sweeps per pass (ankle).
const CCD_SWEEPS: usize = 4;
/// The hip's Levenberg-Marquardt: most steps per pass, stop distance (m), finite-difference step (radians), and
/// the damping's start / floor / give-up values (relative to the Jacobian's scale).
const HIP_STEPS: usize = 40;
const HIP_TOLERANCE_M: f32 = 1e-4;
const POLISH_STEP_RAD: f32 = 1e-3;
const HIP_MU_START: f32 = 1e-3;
const HIP_MU_MIN: f32 = 1e-6;
const HIP_MU_MAX: f32 = 1e4;
/// Below this length (m) a projected vector has no usable direction.
const TINY: f32 = 1e-6;

/// One single-axis joint, in its parent's frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChainJoint {
    /// Local translation (m).
    pub offset: Vec3,
    pub rest: Quat,
    /// Unlocked axis in the joint's local frame, unit length.
    pub axis: Vec3,
    /// Pose angle (radians) about `axis`.
    pub pose: f32,
    /// Pose limits (radians), `min <= max`.
    pub limits: (f32, f32),
}

impl ChainJoint {
    /// The local rotation of the current pose.
    pub fn rotation(&self) -> Quat {
        joint_rotation(self.rest, self.axis, self.pose)
    }

    /// The hinge axis in the parent's frame (the same for every pose).
    fn parent_axis(&self) -> Vec3 {
        self.rest * self.axis
    }

    /// `pose` clamped to the limits (non-finite: the lower limit's side of zero, i.e. 0 clamped).
    pub fn clamp(&self, pose: f32) -> f32 {
        let (lo, hi) = sane_limits(self.limits);
        if pose.is_finite() { pose.clamp(lo, hi) } else { 0.0_f32.clamp(lo, hi) }
    }
}

/// Limits fit for clamping: finite and ordered, else the full turn.
fn sane_limits((lo, hi): (f32, f32)) -> (f32, f32) {
    if lo.is_finite() && hi.is_finite() && lo <= hi { (lo, hi) } else { (-PI, PI) }
}

/// A position and rotation in the chain's parent frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub position: Vec3,
    pub rotation: Quat,
}

impl Frame {
    pub const IDENTITY: Self = Self { position: Vec3::ZERO, rotation: Quat::IDENTITY };
}

/// A leg: six hinges, root first ([`HIP_FLEX`] .. [`ANKLE_INV`]).
pub type LegChain = [ChainJoint; 6];

/// Forward kinematics: every joint's frame (its origin and its rotation after its own pose).
pub fn forward(base: Frame, joints: &LegChain) -> [Frame; 6] {
    let mut out = [base; 6];
    let mut parent = base;
    for (frame, joint) in out.iter_mut().zip(joints) {
        let position = parent.position + parent.rotation * joint.offset;
        let rotation = (parent.rotation * joint.rotation()).normalize();
        *frame = Frame { position, rotation };
        parent = *frame;
    }
    out
}

/// The parent frame's rotation of joint `index` (the base for the first).
fn parent_rotation(frames: &[Frame; 6], index: usize) -> Quat {
    index.checked_sub(1).and_then(|i| frames.get(i)).map_or(Quat::IDENTITY, |frame| frame.rotation)
}

/// The hinge axis of joint `index` in the chain's parent frame.
fn world_axis(frames: &[Frame; 6], joints: &LegChain, index: usize) -> Vec3 {
    let joint = joints.get(index).map_or(Vec3::X, ChainJoint::parent_axis);
    (parent_rotation(frames, index) * joint).normalize_or(Vec3::X)
}

/// Wraps an angle into (-pi, pi].
fn wrap(angle: f32) -> f32 {
    let a = (angle + PI).rem_euclid(TAU) - PI;
    if a <= -PI { a + TAU } else { a }
}

/// The signed angle (about `axis`) that turns `from` onto `to` as seen in the plane normal to `axis`; `None`
/// when either has no direction in that plane.
fn hinge_angle(axis: Vec3, from: Vec3, to: Vec3) -> Option<f32> {
    let from = from - axis * from.dot(axis);
    let to = to - axis * to.dot(axis);
    if from.length() < TINY || to.length() < TINY {
        return None;
    }
    let angle = axis.dot(from.cross(to)).atan2(from.dot(to));
    angle.is_finite().then_some(angle)
}

/// Step 1: the knee pose that puts the ankle at the hip-to-target distance (as close as the limits allow).
fn solve_knee(joints: &mut LegChain, base: Frame, target: Vec3) {
    let frames = forward(base, joints);
    let (hip, knee, end) = (frames[HIP_FLEX].position, frames[KNEE].position, frames[ANKLE_INV].position);
    let axis = world_axis(&frames, joints, KNEE);
    let (u, v) = (hip - knee, end - knee);
    let v_par = axis * v.dot(axis);
    let v_perp = v - v_par;
    let (c0, c1, c2) = (u.dot(v_par), u.dot(v_perp), u.dot(axis.cross(v_perp)));
    let wanted = (target - hip).length();
    let r = c1.hypot(c2);
    if !(r > TINY && wanted.is_finite()) {
        return;
    }
    let rhs = (u.length_squared() + v.length_squared() - wanted * wanted) * 0.5 - c0;
    let phi = c2.atan2(c1);
    let spread = (rhs / r).clamp(-1.0, 1.0).acos();
    let distance_after = |delta: f32| {
        let (sin, cos) = delta.sin_cos();
        let turned = v_par + v_perp * cos + axis.cross(v_perp) * sin;
        ((knee + turned - hip).length() - wanted).abs()
    };
    let current = joints[KNEE].pose;
    let best = [phi + spread, phi - spread]
        .into_iter()
        .map(|delta| {
            let pose = joints[KNEE].clamp(current + wrap(delta));
            (distance_after(pose - current), (pose - current).abs(), pose)
        })
        .filter(|(error, _, pose)| error.is_finite() && pose.is_finite())
        .min_by(|a, b| (a.0 + a.1 * 1e-4).total_cmp(&(b.0 + b.1 * 1e-4)));
    if let Some((_, _, pose)) = best {
        joints[KNEE].pose = pose;
    }
}

/// Steps 2 and 3: one CCD sweep over `order`, turning `effector(frames)` (relative to each pivot when
/// `about_pivot`) toward `goal`.
fn ccd_sweep(
    joints: &mut LegChain,
    base: Frame,
    order: &[usize],
    about_pivot: bool,
    effector: impl Fn(&[Frame; 6]) -> Vec3,
    goal: Vec3,
) {
    for &index in order {
        let frames = forward(base, joints);
        let Some(frame) = frames.get(index) else { continue };
        let axis = world_axis(&frames, joints, index);
        let (from, to) = if about_pivot {
            (effector(&frames) - frame.position, goal - frame.position)
        } else {
            (effector(&frames), goal)
        };
        if let (Some(angle), Some(joint)) = (hinge_angle(axis, from, to), joints.get_mut(index)) {
            joint.pose = joint.clamp(joint.pose + angle);
        }
    }
}

/// Hip flexion + abduction by Levenberg-Marquardt on the ankle position (numeric Jacobian, 2 x 2 normal
/// equations, damping scaled to the Jacobian and adapted per step, a step only taken when it brings the ankle
/// closer, each pose clamped to its limits). CCD was tried first: with strongly coupled hinges (a large abduction
/// with a turned hip) it drove abduction into its limit and stalled 27 mm short.
fn solve_hip(joints: &mut LegChain, base: Frame, target: Vec3) {
    let end = |j: &LegChain| forward(base, j)[ANKLE_INV].position;
    let mut mu = HIP_MU_START;
    for _ in 0..HIP_STEPS {
        let here = end(joints);
        let error = here - target;
        let distance = error.length();
        if distance.is_nan() || distance <= HIP_TOLERANCE_M {
            return;
        }
        let column = |index: usize| {
            let mut probe = *joints;
            if let Some(joint) = probe.get_mut(index) {
                joint.pose += POLISH_STEP_RAD;
            }
            (end(&probe) - here) / POLISH_STEP_RAD
        };
        let (a, b) = (column(HIP_FLEX), column(HIP_ABD));
        let (aa, ab, bb) = (a.dot(a), a.dot(b), b.dot(b));
        let lambda = mu * (aa + bb) * 0.5 + 1e-9;
        let (da, db) = (aa + lambda, bb + lambda);
        let det = da * db - ab * ab;
        let (ra, rb) = (-a.dot(error), -b.dot(error));
        let (d_flex, d_abd) = ((ra * db - rb * ab) / det, (da * rb - ab * ra) / det);
        if !(det.is_finite() && d_flex.is_finite() && d_abd.is_finite()) {
            return;
        }
        let mut trial = *joints;
        trial[HIP_FLEX].pose = trial[HIP_FLEX].clamp(trial[HIP_FLEX].pose + d_flex);
        trial[HIP_ABD].pose = trial[HIP_ABD].clamp(trial[HIP_ABD].pose + d_abd);
        if (end(&trial) - target).length() < distance {
            *joints = trial;
            mu = (mu / 3.0).max(HIP_MU_MIN);
        } else {
            mu *= 4.0;
            if mu > HIP_MU_MAX {
                return;
            }
        }
    }
}

/// Where the foot should be: the ankle's target and, optionally, the sole normal it should have (the up
/// vector in the last bone's local frame, and the wanted up in the chain's parent frame).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LegGoal {
    pub ankle: Vec3,
    pub sole: Option<(Vec3, Vec3)>,
}

/// Solves a leg (see the module doc). Non-finite goals leave the chain as it is; poses always end inside
/// their limits (a pose already outside is first clamped in).
pub fn solve_leg(joints: &LegChain, base: Frame, goal: LegGoal, passes: usize) -> LegChain {
    let mut out = *joints;
    for joint in &mut out {
        joint.pose = joint.clamp(joint.pose);
    }
    if !(goal.ankle.is_finite() && base.position.is_finite() && base.rotation.is_finite()) {
        return out;
    }
    let sole = goal.sole.and_then(|(local, wanted)| Some((local.try_normalize()?, wanted.try_normalize()?)));
    for _ in 0..passes.max(1) {
        solve_knee(&mut out, base, goal.ankle);
        solve_hip(&mut out, base, goal.ankle);
        if let Some((local, wanted)) = sole {
            for _ in 0..CCD_SWEEPS {
                ccd_sweep(&mut out, base, &[ANKLE_INV, ANKLE_FLEX], false, |f| f[ANKLE_INV].rotation * local, wanted);
            }
        }
    }
    out
}

/// The distance (m) between the chain's end and `target`.
pub fn ankle_error(joints: &LegChain, base: Frame, target: Vec3) -> f32 {
    (forward(base, joints)[ANKLE_INV].position - target).length()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const HIP_ROT: usize = 2;

    /// A leg shaped like the Sentinel's (hip pivot at the origin, thigh 0.30 m, shin 0.49 m, the ankle
    /// inversion pivot 18 mm off the flexion pivot), every hinge with the real joint's range.
    fn leg(poses: [f32; 6]) -> LegChain {
        let joint = |offset: Vec3, axis: Vec3, (lo, hi): (f32, f32), pose: f32| ChainJoint {
            offset,
            rest: Quat::IDENTITY,
            axis,
            pose,
            limits: (lo.to_radians(), hi.to_radians()),
        };
        [
            joint(Vec3::ZERO, Vec3::X, (-120.0, 20.0), poses[0]),
            joint(Vec3::ZERO, Vec3::NEG_Z, (-45.0, 25.0), poses[1]),
            joint(Vec3::ZERO, Vec3::NEG_Y, (-45.0, 40.0), poses[2]),
            joint(Vec3::new(0.05, -0.30, 0.01), Vec3::X, (-5.0, 140.0), poses[3]),
            joint(Vec3::new(0.04, -0.49, -0.06), Vec3::X, (-50.0, 50.0), poses[4]),
            joint(Vec3::new(0.0, -0.013, 0.013), Vec3::Z, (-20.0, 30.0), poses[5]),
        ]
    }

    fn deg(values: [f32; 6]) -> [f32; 6] {
        values.map(f32::to_radians)
    }

    fn foot_up(joints: &LegChain) -> Vec3 {
        forward(Frame::IDENTITY, joints)[ANKLE_INV].rotation * Vec3::Y
    }

    #[test]
    fn wrap_and_hinge_angle() {
        assert!((wrap(3.0 * PI / 2.0) + PI / 2.0).abs() < 1e-5);
        assert!((wrap(-PI) - PI).abs() < 1e-5);
        let angle = hinge_angle(Vec3::Y, Vec3::X, Vec3::NEG_Z).expect("in plane");
        assert!((angle - PI / 2.0).abs() < 1e-5, "{angle}");
        assert_eq!(hinge_angle(Vec3::Y, Vec3::Y, Vec3::X), None, "along the axis: no direction");
    }

    #[test]
    fn raising_the_foot_bends_the_knee_and_keeps_the_sole_level() {
        let animated = leg(deg([-10.0, 0.0, 0.0, 15.0, 5.0, 0.0]));
        let start = forward(Frame::IDENTITY, &animated)[ANKLE_INV].position;
        let target = start + Vec3::Y * 0.15;
        let goal = LegGoal { ankle: target, sole: Some((Vec3::Y, Vec3::Y)) };
        let solved = solve_leg(&animated, Frame::IDENTITY, goal, 3);
        let error = ankle_error(&solved, Frame::IDENTITY, target);
        assert!(error < 1e-3, "ankle {error} m off");
        assert!(solved[KNEE].pose > animated[KNEE].pose + 0.2, "the knee bends more");
        assert!(foot_up(&solved).angle_between(Vec3::Y) < 2f32.to_radians(), "sole level: {}", foot_up(&solved));
        crate::utils::testing::assert_exact_eq!(
            solved[HIP_ROT].pose,
            animated[HIP_ROT].pose,
            "the hip rotation keeps the clip's value"
        );
    }

    #[test]
    fn a_tilted_ground_tilts_the_sole_within_the_ankle_limits() {
        let animated = leg(deg([-5.0, 0.0, 0.0, 10.0, 5.0, 0.0]));
        let target = forward(Frame::IDENTITY, &animated)[ANKLE_INV].position;
        // Uphill in front (+Z): the sole normal leans back toward -Z... about X by 20 degrees.
        let wanted = Quat::from_rotation_x(20f32.to_radians()) * Vec3::Y;
        let solved = solve_leg(&animated, Frame::IDENTITY, LegGoal { ankle: target, sole: Some((Vec3::Y, wanted)) }, 3);
        assert!(foot_up(&solved).angle_between(wanted) < 1f32.to_radians(), "{}", foot_up(&solved));
        assert!(ankle_error(&solved, Frame::IDENTITY, target) < 2e-3);
        // A slope beyond the ankle's range stops at the limit.
        let steep = Quat::from_rotation_x(80f32.to_radians()) * Vec3::Y;
        let solved = solve_leg(&animated, Frame::IDENTITY, LegGoal { ankle: target, sole: Some((Vec3::Y, steep)) }, 3);
        for joint in &solved {
            assert!(joint.pose >= joint.limits.0 - 1e-6 && joint.pose <= joint.limits.1 + 1e-6);
        }
    }

    #[test]
    fn unreachable_and_bad_goals() {
        let animated = leg(deg([0.0, 0.0, 0.0, 30.0, 0.0, 0.0]));
        // Too far: the knee straightens to its limit and the leg points at the target.
        let far = Vec3::new(0.0, -3.0, 0.5);
        let solved = solve_leg(&animated, Frame::IDENTITY, LegGoal { ankle: far, sole: None }, 3);
        assert!((solved[KNEE].pose - (-5f32).to_radians()).abs() < 0.05, "{}", solved[KNEE].pose.to_degrees());
        let end = forward(Frame::IDENTITY, &solved)[ANKLE_INV].position;
        assert!(end.normalize().angle_between(far.normalize()) < 3f32.to_radians());
        // NaN goals change nothing.
        let nan = solve_leg(&animated, Frame::IDENTITY, LegGoal { ankle: Vec3::NAN, sole: None }, 3);
        assert_eq!(nan, animated);
    }

    fn pose_in(limits: (f32, f32)) -> impl Strategy<Value = f32> {
        let (lo, hi) = (limits.0.to_radians(), limits.1.to_radians());
        lo..=hi
    }

    proptest! {
        /// Reach: a target made by the chain itself (from poses inside the limits) is reached from a start up
        /// to 20 degrees away on every joint the solver moves.
        #[test]
        fn reaches_reachable_targets(
            flex in pose_in((-60.0, 10.0)), abd in pose_in((-20.0, 15.0)), rot in pose_in((-20.0, 20.0)),
            knee in pose_in((5.0, 100.0)), ankle in pose_in((-10.0, 30.0)), inv in pose_in((-10.0, 15.0)),
            jitter in proptest::array::uniform6(-20.0f32..20.0),
        ) {
            let truth = leg([flex, abd, rot, knee, ankle, inv]);
            let frames = forward(Frame::IDENTITY, &truth);
            let target = frames[ANKLE_INV].position;
            let up = frames[ANKLE_INV].rotation * Vec3::Y;
            let mut start = truth;
            for (index, (joint, jitter)) in start.iter_mut().zip(jitter).enumerate() {
                if index != HIP_ROT {
                    joint.pose = joint.clamp(joint.pose + jitter.to_radians());
                }
            }
            let solved = solve_leg(&start, Frame::IDENTITY, LegGoal { ankle: target, sole: Some((Vec3::Y, up)) }, 4);
            let error = ankle_error(&solved, Frame::IDENTITY, target);
            prop_assert!(error < 3e-3, "ankle {error} m off");
            for joint in &solved {
                prop_assert!(joint.pose >= joint.limits.0 - 1e-6 && joint.pose <= joint.limits.1 + 1e-6);
            }
        }

        /// Any input (huge, tiny, NaN, infinite targets; any base): finite poses inside the limits.
        #[test]
        fn never_nan_never_outside_the_limits(
            poses in proptest::array::uniform6(-4.0f32..4.0),
            tx in prop_oneof![-50.0f32..50.0, Just(f32::NAN), Just(f32::INFINITY)],
            ty in -50.0f32..50.0, tz in -50.0f32..50.0,
            ux in -1.0f32..1.0, uy in -1.0f32..1.0, uz in -1.0f32..1.0,
            yaw in -PI..PI, bx in -100.0f32..100.0,
        ) {
            let base = Frame { position: Vec3::new(bx, 1.0, -bx), rotation: Quat::from_rotation_y(yaw) };
            let goal = LegGoal { ankle: Vec3::new(tx, ty, tz), sole: Some((Vec3::Y, Vec3::new(ux, uy, uz))) };
            let solved = solve_leg(&leg(poses), base, goal, 3);
            for joint in &solved {
                prop_assert!(joint.pose.is_finite());
                prop_assert!(joint.pose >= joint.limits.0 - 1e-6 && joint.pose <= joint.limits.1 + 1e-6);
            }
        }
    }
}
