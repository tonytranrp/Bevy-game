//! Boom collision (REAL): a sphere of `collision.radius_m` is swept from the pivot to the wanted lens
//! position against `CAMERA_BLOCKER` colliders (terrain heightfield, static props; the sweep itself is
//! `sdk/physics::CameraProbe`). The boom pulls in fast when blocked and eases back out slowly
//! (separate half-lives, plus hysteresis so contact jitter does not make it chatter), never shorter
//! than `near_limit_m`. Afterwards [`keep_outside_capsule`] keeps the lens out of the target's capsule.

use bevy::prelude::*;

use crate::sdk::camera::config::CollisionTuning;

/// Pure: exponential approach of `current` to `goal`, with `half_life_s` (0 = snap).
pub fn approach(current: f32, goal: f32, half_life_s: f32, dt: f32) -> f32 {
    if !(half_life_s.is_finite() && half_life_s > 0.0 && current.is_finite()) {
        return goal;
    }
    let keep = 0.5f32.powf(dt.max(0.0) / half_life_s);
    goal + (current - goal) * keep
}

/// Pure: the clear boom length for a wanted length `wanted_m` and the first sweep hit (distance of the
/// sphere centre from the pivot at contact), never below the near limit (nor above the wanted length).
pub fn clear_length(wanted_m: f32, hit_m: Option<f32>, tuning: &CollisionTuning) -> f32 {
    let wanted = wanted_m.max(0.0);
    let clear = hit_m.filter(|h| h.is_finite()).map_or(wanted, |h| h.clamp(0.0, wanted));
    clear.max(tuning.near_limit_m.min(wanted))
}

/// The collided boom length of one virtual camera.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BoomState {
    pub length_m: f32,
    pub initialized: bool,
}

impl BoomState {
    /// One frame: moves toward `clear_m` (fast in, slow out with hysteresis), capped at `wanted_m`.
    /// `snap` (first frame, cut) jumps straight there.
    pub fn step(&mut self, clear_m: f32, wanted_m: f32, tuning: &CollisionTuning, dt: f32, snap: bool) -> f32 {
        if snap || !self.initialized || !self.length_m.is_finite() {
            self.length_m = clear_m;
            self.initialized = true;
        } else if clear_m < self.length_m {
            self.length_m = approach(self.length_m, clear_m, tuning.pull_in_half_life_s, dt);
        } else if clear_m > self.length_m + tuning.hysteresis_m {
            self.length_m = approach(self.length_m, clear_m, tuning.ease_out_half_life_s, dt);
        }
        self.length_m = self.length_m.min(wanted_m.max(0.0)).max(0.0);
        self.length_m
    }
}

/// Pure: moves `position` horizontally out of the upright capsule standing on `feet` (radius `radius_m`
/// plus `margin_m`, height `height_m`). A point straight above/below the axis inside the capsule is
/// pushed along `fallback` (flattened; e.g. the camera's backward direction). Moving only
/// horizontally keeps the result outside the whole capsule whatever the height, so the terrain clamp
/// that runs afterwards (which only raises the lens) cannot put it back inside.
pub fn keep_outside_capsule(
    position: Vec3,
    feet: Vec3,
    height_m: f32,
    radius_m: f32,
    margin_m: f32,
    fallback: Vec3,
) -> Vec3 {
    let r = radius_m.max(0.0) + margin_m.max(0.0);
    // The capsule spans feet.y .. feet.y + height; its round ends reach r beyond the axis segment.
    let bottom = feet.y;
    let top = feet.y + height_m.max(0.0);
    if position.y < bottom - r || position.y > top + r {
        return position;
    }
    let flat = Vec2::new(position.x - feet.x, position.z - feet.z);
    let distance = flat.length();
    if distance >= r {
        return position;
    }
    let direction = if distance > 1e-5 {
        flat / distance
    } else {
        Vec2::new(fallback.x, fallback.z).try_normalize().unwrap_or(Vec2::Y)
    };
    let out = direction * r;
    Vec3::new(feet.x + out.x, position.y, feet.z + out.y)
}

/// Pure: true if `point` is inside the upright capsule (radius, height) standing on `feet`.
#[cfg(test)]
pub fn inside_capsule(point: Vec3, feet: Vec3, height_m: f32, radius_m: f32) -> bool {
    let a = feet + Vec3::Y * radius_m;
    let b = feet + Vec3::Y * (height_m - radius_m).max(radius_m);
    let ab = b - a;
    let t = if ab.length_squared() > 0.0 { ((point - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    (point - (a + ab * t)).length() < radius_m
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::sdk::camera::config::CameraTuning;
    use crate::utils::testing::assert_exact_eq;

    fn tuning() -> CollisionTuning {
        CameraTuning::fallback().collision
    }

    #[test]
    fn clear_length_rules() {
        let t = tuning();
        assert_exact_eq!(clear_length(4.0, None, &t), 4.0);
        assert_exact_eq!(clear_length(4.0, Some(2.0), &t), 2.0);
        assert_exact_eq!(clear_length(4.0, Some(0.1), &t), t.near_limit_m, "near limit");
        assert_exact_eq!(clear_length(0.3, Some(0.1), &t), 0.3, "never beyond the wanted length");
        assert_exact_eq!(clear_length(4.0, Some(9.0), &t), 4.0);
        assert_exact_eq!(clear_length(4.0, Some(f32::NAN), &t), 4.0);
    }

    #[test]
    fn pulls_in_fast_and_eases_out_slowly() {
        let t = tuning();
        let mut boom = BoomState::default();
        assert_exact_eq!(boom.step(4.0, 4.0, &t, 0.016, false), 4.0, "first frame snaps");
        // Blocked at 1 m: within ~5 pull-in half-lives it is nearly there.
        let mut frames_in = 0;
        while boom.length_m > 1.05 {
            boom.step(1.0, 4.0, &t, 0.016, false);
            frames_in += 1;
        }
        // Cleared again: easing out takes much longer.
        let mut frames_out = 0;
        while boom.length_m < 3.9 {
            boom.step(4.0, 4.0, &t, 0.016, false);
            frames_out += 1;
        }
        assert!(frames_in * 5 < frames_out, "in {frames_in} frames, out {frames_out} frames");
        // Hysteresis: a clear length just above the current one does not move it.
        let mut held = BoomState { length_m: 2.0, initialized: true };
        assert_exact_eq!(held.step(2.0 + t.hysteresis_m * 0.5, 4.0, &t, 0.016, false), 2.0);
        // Zooming in caps it at once.
        assert_exact_eq!(held.step(4.0, 1.5, &t, 0.016, false), 1.5);
        // A cut snaps.
        assert_exact_eq!(held.step(3.0, 4.0, &t, 0.016, true), 3.0);
    }

    #[test]
    fn approach_half_life() {
        assert!((approach(0.0, 10.0, 0.5, 0.5) - 5.0).abs() < 1e-5);
        assert_exact_eq!(approach(0.0, 10.0, 0.0, 0.5), 10.0);
    }

    #[test]
    fn capsule_guard() {
        let feet = Vec3::new(1.0, 0.0, 1.0);
        let inside = Vec3::new(1.1, 1.0, 1.0);
        assert!(inside_capsule(inside, feet, 1.8, 0.4));
        let out = keep_outside_capsule(inside, feet, 1.8, 0.4, 0.05, Vec3::Z);
        assert!(!inside_capsule(out, feet, 1.8, 0.4));
        assert!((out.y - 1.0).abs() < 1e-6, "horizontal push only");
        assert!((Vec2::new(out.x - 1.0, out.z - 1.0).length() - 0.45).abs() < 1e-5);
        // On the axis: pushed along the fallback.
        let axis = keep_outside_capsule(Vec3::new(1.0, 1.5, 1.0), feet, 1.8, 0.4, 0.0, Vec3::new(0.0, 0.5, 2.0));
        assert!((axis - Vec3::new(1.0, 1.5, 1.4)).length() < 1e-5);
        // Far above: untouched.
        let above = Vec3::new(1.0, 5.0, 1.0);
        assert_eq!(keep_outside_capsule(above, feet, 1.8, 0.4, 0.0, Vec3::Z), above);
    }

    proptest! {
        #[test]
        fn collision_result_never_inside_the_capsule(x in -2.0f32..2.0, y in -0.4f32..3.0, z in -2.0f32..2.0, fx in -1.0f32..1.0, fz in -1.0f32..1.0) {
            let feet = Vec3::new(0.3, 0.0, -0.2);
            // A small margin, like the camera's own radius in the game (exactly on the surface is not inside).
            let out = keep_outside_capsule(Vec3::new(x, y, z), feet, 1.8, 0.4, 0.01, Vec3::new(fx, 0.0, fz));
            prop_assert!(out.is_finite());
            prop_assert!(!inside_capsule(out, feet, 1.8, 0.4));
            // Raising it (terrain clamp) keeps it outside (points in the capsule's height band are pushed out).
            prop_assert!(!inside_capsule(out + Vec3::Y * 0.7, feet, 1.8, 0.4));
        }

        #[test]
        fn boom_stays_between_zero_and_wanted(steps in proptest::collection::vec((0.0f32..8.0, proptest::option::of(0.0f32..8.0)), 1..60)) {
            let t = tuning();
            let mut boom = BoomState::default();
            for (wanted, hit) in steps {
                let clear = clear_length(wanted, hit, &t);
                let length = boom.step(clear, wanted, &t, 1.0 / 60.0, false);
                prop_assert!(length.is_finite() && length >= 0.0 && length <= wanted + 1e-6);
            }
        }
    }
}
