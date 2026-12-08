//! Obstruction fade (STUB, Phase 2): props tagged `CameraFadeable` (trees, poles, crates) between the
//! lens and the Sentinel dither-fade instead of pulling the camera in. Pure maths, tested; the dithered
//! material comes in Phase 2.

use bevy::prelude::*;

/// Marks a prop that fades when it blocks the view (instead of pulling the camera in).
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct CameraFadeable {
    /// Rough radius of the prop (m).
    pub radius_m: f32,
}

/// Pure: distance from `point` to the segment `a`-`b`, and where along it (0..=1) the closest point is.
pub fn segment_distance(point: Vec3, a: Vec3, b: Vec3) -> (f32, f32) {
    let ab = b - a;
    let t = if ab.length_squared() > 0.0 { ((point - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    ((point - (a + ab * t)).length(), t)
}

/// Pure: fade alpha (1 = opaque) of a prop at `point` with `radius_m`, for the sight line from the lens
/// to the subject: fully faded when the line passes through it, opaque from twice its radius away, and
/// never faded when it is behind the lens or behind the subject.
pub fn fade_alpha(point: Vec3, radius_m: f32, lens: Vec3, subject: Vec3) -> f32 {
    let (distance, along) = segment_distance(point, lens, subject);
    if along <= 0.0 || along >= 1.0 || radius_m <= 0.0 || !distance.is_finite() {
        return 1.0;
    }
    ((distance - radius_m) / radius_m).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_props_on_the_sight_line_only() {
        let lens = Vec3::new(0.0, 2.0, 4.0);
        let subject = Vec3::new(0.0, 1.5, 0.0);
        let on_line = lens.lerp(subject, 0.5);
        assert!(fade_alpha(on_line, 0.3, lens, subject).abs() < 1e-6);
        assert!((fade_alpha(on_line + Vec3::X * 0.45, 0.3, lens, subject) - 0.5).abs() < 1e-5);
        assert!((fade_alpha(on_line + Vec3::X * 2.0, 0.3, lens, subject) - 1.0).abs() < 1e-6);
        assert!((fade_alpha(subject - Vec3::Z, 0.3, lens, subject) - 1.0).abs() < 1e-6, "behind the subject");
        assert!((fade_alpha(lens + Vec3::Z, 0.3, lens, subject) - 1.0).abs() < 1e-6, "behind the lens");
        assert!(segment_distance(Vec3::ONE, Vec3::ZERO, Vec3::ZERO).1.abs() < 1e-9);
    }
}
