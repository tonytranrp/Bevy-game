//! Sun position from the time of day, the day of the year and the latitude (pure maths, no game rules).
//!
//! Solar time: day fraction 0.5 is solar noon. Declination: `-23.44 deg * cos(2 pi (day + 10) / 365)`
//! (Cooper's approximation, about 1 degree accurate), day 0 = 1 January.
//! Azimuth: radians clockwise from north (east = pi/2). Direction: unit vector towards the sun in Bevy axes
//! (x = east, y = up, z = south, so north = -z).

use std::f64::consts::TAU;

use bevy::math::Vec3;

use super::cast::f64_to_f32;

/// Earth's axial tilt (degrees).
const AXIAL_TILT_DEG: f64 = 23.44;
/// Days in the calendar the declination uses.
const DAYS_PER_YEAR: f64 = 365.0;
/// Days from the December solstice to 1 January (shifts the declination cosine).
const SOLSTICE_OFFSET_DAYS: f64 = 10.0;

/// Where the sun is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunPosition {
    /// Angle above the horizon (radians, negative = below).
    pub elevation: f32,
    /// Clockwise from north (radians, 0..2 pi).
    pub azimuth: f32,
    /// Unit vector from the ground towards the sun.
    pub direction: Vec3,
}

/// Solar declination (radians) on calendar day `day_of_year` (0 = 1 January; fractions allowed).
pub fn declination(day_of_year: f64) -> f64 {
    -AXIAL_TILT_DEG.to_radians() * (TAU * (day_of_year + SOLSTICE_OFFSET_DAYS) / DAYS_PER_YEAR).cos()
}

/// The sun at day fraction `day_fraction` (0..1, 0.5 = noon) on `day_of_year`, seen from `latitude_deg`.
pub fn sun_position(day_fraction: f64, day_of_year: f64, latitude_deg: f64) -> SunPosition {
    let latitude = latitude_deg.clamp(-90.0, 90.0).to_radians();
    let decl = declination(day_of_year);
    let hour_angle = (day_fraction - 0.5) * TAU;

    let sin_elevation = latitude.sin() * decl.sin() + latitude.cos() * decl.cos() * hour_angle.cos();
    let elevation = sin_elevation.clamp(-1.0, 1.0).asin();
    // Clockwise from north: east of the meridian in the morning (hour angle < 0).
    let azimuth = (-hour_angle.sin() * decl.cos())
        .atan2(decl.sin() * latitude.cos() - decl.cos() * latitude.sin() * hour_angle.cos())
        .rem_euclid(TAU);

    let horizontal = elevation.cos();
    let direction = Vec3::new(
        f64_to_f32(horizontal * azimuth.sin()),
        f64_to_f32(elevation.sin()),
        f64_to_f32(-horizontal * azimuth.cos()),
    );
    SunPosition { elevation: f64_to_f32(elevation), azimuth: f64_to_f32(azimuth), direction }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1e-3;

    #[test]
    fn equinox_at_the_equator() {
        // Day 79/80 is close to the March equinox (declination ~ 0).
        let equinox = (0..365)
            .min_by(|a, b| declination(f64::from(*a)).abs().total_cmp(&declination(f64::from(*b)).abs()))
            .unwrap_or(0);
        let day = f64::from(equinox);
        let noon = sun_position(0.5, day, 0.0);
        assert!((noon.elevation - std::f32::consts::FRAC_PI_2).abs() < 0.01, "overhead at noon: {}", noon.elevation);
        let sunrise = sun_position(0.25, day, 0.0);
        assert!(sunrise.elevation.abs() < 0.01, "on the horizon at 6:00");
        assert!((sunrise.azimuth - std::f32::consts::FRAC_PI_2).abs() < 0.02, "rises in the east: {}", sunrise.azimuth);
        assert!(sunrise.direction.x > 0.99, "east is +x");
        let sunset = sun_position(0.75, day, 0.0);
        assert!((sunset.azimuth - 3.0 * std::f32::consts::FRAC_PI_2).abs() < 0.02, "sets in the west");
        assert!(sun_position(0.0, day, 0.0).elevation < -1.5, "below the feet at midnight");
    }

    #[test]
    fn northern_summer_noon_and_polar_night() {
        let june = 171.0;
        let noon = sun_position(0.5, june, 47.0);
        // Expected elevation = 90 - 47 + 23.44.
        let expected = f64_to_f32((90.0_f64 - 47.0 + AXIAL_TILT_DEG).to_radians());
        assert!((noon.elevation - expected).abs() < 0.01, "{} vs {expected}", noon.elevation);
        assert!((noon.azimuth - std::f32::consts::PI).abs() < EPS, "due south at noon");
        assert!(noon.direction.z > 0.0, "south is +z");
        assert!((noon.direction.length() - 1.0).abs() < EPS);

        let december = 354.0;
        assert!(sun_position(0.5, december, 85.0).elevation < 0.0, "polar night");
        assert!(sun_position(0.0, june, 85.0).elevation > 0.0, "midnight sun");
    }
}
