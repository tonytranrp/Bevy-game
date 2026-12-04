//! Pure sun/moon light maths: direction vectors, light rotations and illuminance curves.
//!
//! It does NOT compute where the sun is from a clock (that is
//! `utils/math/sun_position.rs`, owned by the world clock); it turns a given elevation and
//! azimuth into what a `DirectionalLight` needs.
//!
//! Axes: +Y up, north = -Z, east = +X (so south = +Z, west = -X). Azimuth is measured from
//! north towards east, in degrees (0 = north, 90 = east, 180 = south, 270 = west).

#![allow(dead_code, reason = "toolkit API: the sky uses part of it today, the world clock and tools the rest")]

use bevy::math::{Quat, Vec3};

/// Unit vector from the scene towards a body at `elevation_deg` above the horizon and
/// `azimuth_deg` (see the module doc for the axes).
pub fn direction_to_body(elevation_deg: f32, azimuth_deg: f32) -> Vec3 {
    let (elevation, azimuth) = (elevation_deg.to_radians(), azimuth_deg.to_radians());
    let horizontal = elevation.cos();
    Vec3::new(horizontal * azimuth.sin(), elevation.sin(), -horizontal * azimuth.cos())
}

/// Elevation (degrees above the horizon) of a direction towards a body. Zero vector -> 0.
pub fn elevation_of(direction: Vec3) -> f32 {
    let Some(direction) = direction.try_normalize() else {
        return 0.0;
    };
    direction.y.clamp(-1.0, 1.0).asin().to_degrees()
}

/// Azimuth (degrees in `0..360`, from north towards east) of a direction towards a body.
/// Straight up/down and the zero vector give 0.
pub fn azimuth_of(direction: Vec3) -> f32 {
    if direction.x.abs() < 1e-6 && direction.z.abs() < 1e-6 {
        return 0.0;
    }
    direction.x.atan2(-direction.z).to_degrees().rem_euclid(360.0)
}

/// Rotation for a `DirectionalLight` whose light travels away from the body, i.e. the
/// entity's forward (-Z) points along `-direction_to_body`. The up hint avoids a
/// degenerate basis when the body is at the zenith or nadir.
pub fn light_rotation(direction_to_body: Vec3) -> Quat {
    let Some(towards) = direction_to_body.try_normalize() else {
        return Quat::IDENTITY;
    };
    let forward = -towards;
    let up = if forward.y.abs() > 0.999 { Vec3::NEG_Z } else { Vec3::Y };
    // `looking_to` maps -Z onto `forward`; build the same basis directly.
    let right = up.cross(-forward).normalize_or_zero();
    let true_up = (-forward).cross(right);
    Quat::from_mat3(&bevy::math::Mat3::from_cols(right, true_up, -forward)).normalize()
}

/// Hermite smoothstep of `x` between `edge0` and `edge1` (either order). Equal edges act
/// as a hard step at the edge.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() <= f32::EPSILON {
        return if x >= edge0 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How a light's illuminance follows the body's elevation: full at and above
/// `full_at_deg`, zero at and below `zero_at_deg`, smooth in between.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElevationCurve {
    /// Illuminance (lux) when fully up.
    pub peak_lux: f32,
    /// Elevation (degrees) where the light reaches `peak_lux`.
    pub full_at_deg: f32,
    /// Elevation (degrees) where the light is gone (below `full_at_deg`).
    pub zero_at_deg: f32,
}

impl ElevationCurve {
    /// Share of the peak (0..1) at `elevation_deg`.
    pub fn factor(&self, elevation_deg: f32) -> f32 {
        smoothstep(self.zero_at_deg, self.full_at_deg, elevation_deg)
    }

    /// Illuminance (lux) at `elevation_deg`, times `scale` (weather dimming, >= 0).
    pub fn illuminance(&self, elevation_deg: f32, scale: f32) -> f32 {
        self.peak_lux * self.factor(elevation_deg) * scale.max(0.0)
    }
}

/// Moonlight share from the phase: 0 = new moon, 0.5 = half (quarter), 1 = full. Uses the
/// lit fraction of the disc, `(1 - cos(pi * phase)) / 2`, clamped.
pub fn moon_phase_factor(phase: f32) -> f32 {
    let phase = phase.clamp(0.0, 1.0);
    (1.0 - (std::f32::consts::PI * phase).cos()) * 0.5
}

/// 0 at night, 1 in daylight: how far `sun_elevation_deg` is between `night_deg` (fully
/// dark) and `day_deg` (full day). Drives exposure and fog brightness.
pub fn daylight_factor(sun_elevation_deg: f32, night_deg: f32, day_deg: f32) -> f32 {
    smoothstep(night_deg, day_deg, sun_elevation_deg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-5
    }

    #[test]
    fn directions_follow_the_compass() {
        assert!(close(direction_to_body(0.0, 0.0), Vec3::NEG_Z));
        assert!(close(direction_to_body(0.0, 90.0), Vec3::X));
        assert!(close(direction_to_body(0.0, 180.0), Vec3::Z));
        assert!(close(direction_to_body(0.0, 270.0), Vec3::NEG_X));
        assert!(close(direction_to_body(90.0, 33.0), Vec3::Y));
        assert!(close(direction_to_body(-90.0, 0.0), Vec3::NEG_Y));
        for (elevation, azimuth) in [(10.0, 45.0), (-20.0, 200.0), (60.0, 310.0), (0.5, 359.0)] {
            let direction = direction_to_body(elevation, azimuth);
            assert!((direction.length() - 1.0).abs() < 1e-5);
            assert!((elevation_of(direction) - elevation).abs() < 1e-3);
            assert!((azimuth_of(direction) - azimuth).abs() < 1e-3);
        }
        assert_exact_eq!(elevation_of(Vec3::ZERO), 0.0);
        assert_exact_eq!(azimuth_of(Vec3::Y), 0.0);
    }

    #[test]
    fn light_points_away_from_the_body() {
        for (elevation, azimuth) in [(30.0, 120.0), (89.99, 0.0), (90.0, 0.0), (-90.0, 0.0), (5.0, 270.0), (-15.0, 10.0)] {
            let towards = direction_to_body(elevation, azimuth);
            let rotation = light_rotation(towards);
            let forward = rotation * Vec3::NEG_Z;
            assert!(close(forward, -towards), "{elevation} {azimuth}: {forward} vs {}", -towards);
            assert!((rotation.length() - 1.0).abs() < 1e-5);
        }
        assert_eq!(light_rotation(Vec3::ZERO), Quat::IDENTITY);
    }

    #[test]
    fn illuminance_curve() {
        let curve = ElevationCurve { peak_lux: 100_000.0, full_at_deg: 4.0, zero_at_deg: -4.0 };
        assert_exact_eq!(curve.illuminance(45.0, 1.0), 100_000.0);
        assert_exact_eq!(curve.illuminance(4.0, 1.0), 100_000.0);
        assert_exact_eq!(curve.illuminance(-4.0, 1.0), 0.0);
        assert_exact_eq!(curve.illuminance(-30.0, 1.0), 0.0);
        assert!((curve.illuminance(0.0, 1.0) - 50_000.0).abs() < 1e-2);
        assert!((curve.illuminance(45.0, 0.25) - 25_000.0).abs() < 1e-2);
        assert_exact_eq!(curve.illuminance(45.0, -1.0), 0.0);
        // Monotonic between the edges.
        let mut last = -1.0;
        for step in 0..=80u8 {
            let value = curve.factor(-4.0 + f32::from(step) * 0.1);
            assert!(value >= last);
            last = value;
        }
    }

    #[test]
    fn smoothstep_edges_and_phase() {
        assert_exact_eq!(smoothstep(0.0, 1.0, -1.0), 0.0);
        assert_exact_eq!(smoothstep(0.0, 1.0, 2.0), 1.0);
        assert_exact_eq!(smoothstep(0.0, 1.0, 0.5), 0.5);
        assert_exact_eq!(smoothstep(1.0, 0.0, 0.0), 1.0, "reversed edges invert");
        assert_exact_eq!(smoothstep(2.0, 2.0, 2.0), 1.0);
        assert_exact_eq!(smoothstep(2.0, 2.0, 1.9), 0.0);
        assert_exact_eq!(moon_phase_factor(0.0), 0.0);
        assert!((moon_phase_factor(0.5) - 0.5).abs() < 1e-6);
        assert!((moon_phase_factor(1.0) - 1.0).abs() < 1e-6);
        assert_exact_eq!(daylight_factor(30.0, -12.0, 6.0), 1.0);
        assert_exact_eq!(daylight_factor(-30.0, -12.0, 6.0), 0.0);
    }
}
