//! The leg rig maths, ported from the verified reference `tools/part-viewer/leg_rig.html` (`localAxis`,
//! `jointQuat`, `readBack`, `helperQuat`, `linkSwing`). Pure functions: no ECS, no assets.
//!
//! Units: a *pose* angle is the bone's rotation about its unlocked axis in radians (what the clips key);
//! the *anatomical* angle in the rig JSON is `pose / anat_sign` in degrees. Helper bones follow their
//! source in pose units (`helper = k * source`), and the knee link table is keyed by the knee's pose angle
//! in degrees (the knee's `anat_sign` is +1, so pose = anatomical there).

use bevy::prelude::*;

/// Blender (x, y, z) -> glTF / Bevy (x, z, -y) (the rig JSON's `*_blender` vectors).
pub fn blender_to_gltf(v: Vec3) -> Vec3 {
    Vec3::new(v.x, v.z, -v.y)
}

/// A bone's unlocked axis in its local frame: `inverse(rest_world_rotation) * world_axis`, normalised.
/// `rest_world_rotation` is the bone's rest rotation relative to the rig root (the product of its chain's
/// rest local rotations). `None` for a zero or non-finite axis.
pub fn local_axis(rest_world_rotation: Quat, world_axis: Vec3) -> Option<Vec3> {
    let axis = world_axis.try_normalize()?;
    (rest_world_rotation.inverse() * axis).try_normalize()
}

/// The rotation of a chain's rest pose relative to its root: the product of the rest local rotations,
/// root first.
pub fn chain_rotation(rest_locals_root_first: impl IntoIterator<Item = Quat>) -> Quat {
    rest_locals_root_first.into_iter().fold(Quat::IDENTITY, |acc, local| (acc * local).normalize())
}

/// A single-axis joint: `rest_local * axis_angle(axis_local, pose_rad)`.
pub fn joint_rotation(rest_local: Quat, axis_local: Vec3, pose_rad: f32) -> Quat {
    (rest_local * Quat::from_axis_angle(axis_local, pose_rad)).normalize()
}

/// Reads a single-axis joint's pose angle (radians, in (-pi, pi]) back from its local rotation:
/// `d = rest_local^-1 * rotation`, with `d` and `-d` treated as the same rotation (the sign fix), then
/// `2 * atan2(dot(d.xyz, axis), d.w)`. Any rotation off the axis is ignored (the swing part).
pub fn read_back(rest_local: Quat, axis_local: Vec3, rotation: Quat) -> f32 {
    let mut d = rest_local.inverse() * rotation;
    if d.w < 0.0 {
        d = -d;
    }
    2.0 * d.xyz().dot(axis_local).atan2(d.w)
}

/// A helper bone's pose angle: `k` times its source joint's pose angle (pose units, both radians).
pub fn helper_pose(k: f32, source_pose_rad: f32) -> f32 {
    k * source_pose_rad
}

/// The angle (radians) of the rotation between `a` and `b`, precise near zero (`2 atan2(|v|, |w|)` of the
/// relative rotation; `Quat::angle_between` loses ~3e-4 rad to `acos` near 1). Tests only.
#[cfg(test)]
pub fn rotation_angle(a: Quat, b: Quat) -> f32 {
    let d = a.inverse() * b;
    2.0 * d.xyz().length().atan2(d.w.abs())
}

/// Why a link table is unusable.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum LinkTableError {
    /// Fewer than two entries.
    #[error("the link table needs at least two entries, it has {0}")]
    TooShort(usize),
    /// A key or value is NaN or infinite.
    #[error("the link table has a non-finite entry at knee {0} deg")]
    NotFinite(f32),
    /// Keys are not strictly increasing (after sorting: a duplicate key).
    #[error("the link table has duplicate knee keys at {0} deg")]
    DuplicateKey(f32),
}

/// The knee link follower: link swing (degrees) as a piecewise-linear function of the knee's pose angle
/// (degrees), clamped to the table's ends (as `linkSwing` in `leg_rig.html`).
#[derive(Debug, Clone, PartialEq)]
pub struct LinkTable {
    keys: Vec<f32>,
    values: Vec<f32>,
}

impl LinkTable {
    /// Builds a table from `(knee_deg, swing_deg)` pairs in any order; keys must be distinct and finite.
    pub fn new(mut pairs: Vec<(f32, f32)>) -> Result<Self, LinkTableError> {
        if pairs.len() < 2 {
            return Err(LinkTableError::TooShort(pairs.len()));
        }
        if let Some(&(key, _)) = pairs.iter().find(|(key, value)| !key.is_finite() || !value.is_finite()) {
            return Err(LinkTableError::NotFinite(key));
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let Some(pair) = pairs.windows(2).find(|pair| matches!(pair, [a, b] if b.0 <= a.0)) {
            return Err(LinkTableError::DuplicateKey(pair.first().map_or(0.0, |entry| entry.0)));
        }
        let (keys, values) = pairs.into_iter().unzip();
        Ok(Self { keys, values })
    }

    /// The knee keys (degrees), strictly increasing.
    #[cfg(test)]
    pub fn keys(&self) -> &[f32] {
        &self.keys
    }

    /// The swing (degrees) for a knee pose angle (degrees); NaN input gives the first entry's swing.
    pub fn swing_deg(&self, knee_deg: f32) -> f32 {
        let (Some(&first_key), Some(&last_key), Some(&first_value)) =
            (self.keys.first(), self.keys.last(), self.values.first())
        else {
            return 0.0;
        };
        if knee_deg.is_nan() || knee_deg <= first_key {
            return first_value;
        }
        let x = knee_deg.min(last_key);
        // First key >= x; x > first_key, so the index is at least 1.
        let upper = self.keys.partition_point(|&key| key < x);
        let (Some(&k0), Some(&k1), Some(&v0), Some(&v1)) = (
            self.keys.get(upper.wrapping_sub(1)),
            self.keys.get(upper),
            self.values.get(upper.wrapping_sub(1)),
            self.values.get(upper),
        ) else {
            return self.values.last().copied().unwrap_or(first_value);
        };
        v0 + (x - k0) / (k1 - k0) * (v1 - v0)
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use proptest::prelude::*;

    use super::*;

    fn angle_deg(a: Quat, b: Quat) -> f32 {
        rotation_angle(a, b).to_degrees()
    }

    #[test]
    fn blender_axes_map_to_gltf() {
        assert_eq!(blender_to_gltf(Vec3::new(1.0, 2.0, 3.0)), Vec3::new(1.0, 3.0, -2.0));
        // Blender -Y (the character's forward) is glTF +Z.
        assert_eq!(blender_to_gltf(Vec3::NEG_Y), Vec3::Z);
    }

    #[test]
    fn local_axis_undoes_the_rest_rotation() {
        let rest = Quat::from_rotation_z(0.7) * Quat::from_rotation_x(-0.3);
        let local = Vec3::new(0.3, -0.5, 0.81).normalize();
        let world = rest * local;
        let got = local_axis(rest, world * 3.0).expect("axis");
        assert!((got - local).length() < 1e-5, "{got} vs {local}");
        assert_eq!(local_axis(rest, Vec3::ZERO), None);
        assert_eq!(local_axis(rest, Vec3::NAN), None);
    }

    #[test]
    fn chain_rotation_multiplies_root_first() {
        let a = Quat::from_rotation_y(0.4);
        let b = Quat::from_rotation_x(1.1);
        assert!(angle_deg(chain_rotation([a, b]), a * b) < 1e-4);
        assert_eq!(chain_rotation([]), Quat::IDENTITY);
    }

    #[test]
    fn read_back_applies_the_sign_fix() {
        // A rest rotation near 180 degrees (like the hips) makes `d` come out with w < 0 for some poses.
        let rest = Quat::from_xyzw(0.999_902_9, 0.0, 0.0, 0.013_935_94).normalize();
        let axis = Vec3::X;
        for pose in [-2.0_f32, -0.5, 0.0, 0.4, 1.9, 3.0] {
            let q = joint_rotation(rest, axis, pose);
            assert!((read_back(rest, axis, q) - pose).abs() < 1e-4, "{pose}");
            assert!((read_back(rest, axis, -q) - pose).abs() < 1e-4, "-q is the same rotation: {pose}");
        }
    }

    #[test]
    fn link_table_lookup() {
        let table = LinkTable::new(vec![(10.0, 20.0), (0.0, 0.0), (2.0, 8.0)]).expect("valid");
        assert_eq!(table.keys(), &[0.0, 2.0, 10.0]);
        assert!((table.swing_deg(1.0) - 4.0).abs() < 1e-6);
        assert!((table.swing_deg(6.0) - 14.0).abs() < 1e-6);
        crate::utils::testing::assert_exact_eq!(table.swing_deg(2.0), 8.0, "exact at a key");
        crate::utils::testing::assert_exact_eq!(table.swing_deg(-30.0), 0.0, "clamped below");
        crate::utils::testing::assert_exact_eq!(table.swing_deg(500.0), 20.0, "clamped above");
        crate::utils::testing::assert_exact_eq!(table.swing_deg(f32::NAN), 0.0);
    }

    #[test]
    fn link_table_rejects_bad_input() {
        assert_eq!(LinkTable::new(vec![(0.0, 1.0)]), Err(LinkTableError::TooShort(1)));
        assert!(matches!(LinkTable::new(vec![(0.0, 1.0), (f32::NAN, 2.0)]), Err(LinkTableError::NotFinite(_))));
        assert!(matches!(LinkTable::new(vec![(0.0, f32::NAN), (1.0, 2.0)]), Err(LinkTableError::NotFinite(_))));
        assert!(matches!(LinkTable::new(vec![(0.0, 1.0), (f32::INFINITY, 2.0)]), Err(LinkTableError::NotFinite(_))));
        assert_eq!(LinkTable::new(vec![(1.0, 1.0), (1.0, 2.0), (3.0, 4.0)]), Err(LinkTableError::DuplicateKey(1.0)));
    }

    proptest! {
        #[test]
        fn read_back_inverts_joint_rotation(
            rx in -PI..PI, ry in -PI..PI, rz in -PI..PI,
            ax in -1.0f32..1.0, ay in -1.0f32..1.0, az in -1.0f32..1.0,
            pose_deg in -175.0f32..175.0,
        ) {
            let axis = Vec3::new(ax, ay, az);
            prop_assume!(axis.length() > 0.1);
            let axis = axis.normalize();
            let rest = Quat::from_euler(EulerRot::XYZ, rx, ry, rz);
            let pose = pose_deg.to_radians();
            let back = read_back(rest, axis, joint_rotation(rest, axis, pose)).to_degrees();
            prop_assert!((back - pose_deg).abs() < 1e-3, "{back} vs {pose_deg}");
        }

        #[test]
        fn helper_pose_is_exactly_k_times_the_source(k in 0.0f32..=1.0, source in -3.0f32..3.0) {
            // Through the joint maths: the helper's rotation is the source's angle scaled by k exactly.
            let helper = joint_rotation(Quat::IDENTITY, Vec3::X, helper_pose(k, source));
            let (_, angle) = helper.to_axis_angle();
            prop_assert!((angle - (k * source).abs()).abs() < 1e-4, "{angle} vs {}", k * source);
        }

        #[test]
        fn link_lookup_is_monotonic_continuous_and_clamped(
            steps in proptest::collection::vec((0.5f32..5.0, 0.0f32..6.0), 2..40),
            a in -20.0f32..220.0, b in -20.0f32..220.0,
        ) {
            // Monotonic data (like the real table): increasing keys and non-decreasing swings.
            let mut key = -5.0;
            let mut value = 0.0;
            let pairs: Vec<(f32, f32)> = steps.iter().map(|&(dk, dv)| { key += dk; value += dv; (key, value) }).collect();
            let table = LinkTable::new(pairs.clone()).expect("valid");
            let (lo, hi) = (a.min(b), a.max(b));
            prop_assert!(table.swing_deg(lo) <= table.swing_deg(hi) + 1e-4, "monotonic");
            let first = pairs.first().map_or(0.0, |p| p.1);
            let last = pairs.last().map_or(0.0, |p| p.1);
            prop_assert!(table.swing_deg(lo) >= first - 1e-4 && table.swing_deg(hi) <= last + 1e-4, "clamped to the ends");
            // Continuity: the largest slope bounds the change over a small step.
            let max_slope = steps.iter().map(|&(dk, dv)| dv / dk).fold(0.0f32, f32::max);
            let step = 1e-3;
            prop_assert!((table.swing_deg(a + step) - table.swing_deg(a)).abs() <= max_slope * step + 1e-3);
        }
    }
}
