//! Terrain clamp (REAL): the lens never goes below the ground + `collision.terrain_margin_m`. Uses
//! `TerrainQuery::height_at` (the triangulated LOD 0 surface = the collider), so it works before and
//! without any collider. Samples the centre and four points at the probe radius so a steep slope beside
//! the lens cannot clip the near plane.

use bevy::prelude::*;

/// Pure: `position` raised so it is at least `margin_m` above the highest ground under it and around it
/// (`radius_m`). `ground` answers the world height at an X/Z (or `None` off the terrain).
pub fn clamp_above_ground(position: Vec3, ground: &dyn Fn(Vec2) -> Option<f32>, radius_m: f32, margin_m: f32) -> Vec3 {
    let xz = position.xz();
    let r = radius_m.max(0.0);
    let samples = [Vec2::ZERO, Vec2::new(r, 0.0), Vec2::new(-r, 0.0), Vec2::new(0.0, r), Vec2::new(0.0, -r)];
    let highest = samples.iter().filter_map(|offset| ground(xz + *offset)).filter(|h| h.is_finite()).reduce(f32::max);
    match highest {
        Some(height) => position.with_y(position.y.max(height + margin_m)),
        None => position,
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn raises_only_when_below() {
        let flat = |_: Vec2| Some(10.0);
        assert_exact_eq!(clamp_above_ground(Vec3::new(0.0, 5.0, 0.0), &flat, 0.25, 0.3).y, 10.3);
        assert_exact_eq!(clamp_above_ground(Vec3::new(0.0, 50.0, 0.0), &flat, 0.25, 0.3).y, 50.0);
        let none = |_: Vec2| None;
        assert_exact_eq!(clamp_above_ground(Vec3::new(0.0, -5.0, 0.0), &none, 0.25, 0.3).y, -5.0, "off the terrain");
        // A wall-like slope beside the lens counts.
        let slope = |p: Vec2| Some(if p.x > 0.1 { 20.0 } else { 0.0 });
        assert_exact_eq!(clamp_above_ground(Vec3::new(0.0, 1.0, 0.0), &slope, 0.25, 0.3).y, 20.3);
        let bad = |_: Vec2| Some(f32::NAN);
        assert_exact_eq!(clamp_above_ground(Vec3::new(0.0, 1.0, 0.0), &bad, 0.25, 0.3).y, 1.0);
    }

    proptest! {
        #[test]
        fn never_below_terrain(x in -500.0f32..500.0, y in -100.0f32..300.0, z in -500.0f32..500.0) {
            let hills = |p: Vec2| Some(40.0 * (p.x * 0.01).sin() * (p.y * 0.013).cos());
            let out = clamp_above_ground(Vec3::new(x, y, z), &hills, 0.25, 0.3);
            let ground = hills(out.xz()).unwrap_or(f32::MIN);
            prop_assert!(out.y >= ground + 0.3 - 1e-4);
            prop_assert_eq!(out.xz(), Vec2::new(x, z));
        }
    }
}
