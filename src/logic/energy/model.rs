//! Output models per site kind, as pure functions (coefficients from `energy_sites.ron`; see
//! `sdk/world/config/energy.rs` for each formula). Fractions are of the rated output, `[0, 1]`.

use std::f64::consts::TAU;

use crate::utils::math::cast::{f32_to_u32_saturating, f64_to_f32, u32_to_f32};

/// Wind turbine power curve: 0 below cut-in, `(v^3 - ci^3) / (r^3 - ci^3)` up to rated, 1 up to cut-out,
/// 0 from cut-out (the turbine stops to survive the storm).
pub fn wind_fraction(speed_mps: f32, cut_in_mps: f32, rated_mps: f32, cut_out_mps: f32) -> f32 {
    if !(speed_mps.is_finite()) || speed_mps < cut_in_mps || speed_mps >= cut_out_mps {
        return 0.0;
    }
    if speed_mps >= rated_mps {
        return 1.0;
    }
    let (v, ci, r) = (speed_mps.powi(3), cut_in_mps.powi(3), rated_mps.powi(3));
    ((v - ci) / (r - ci)).clamp(0.0, 1.0)
}

/// Solar field: `sin(elevation) * (1 - cloud_loss * cloud_cover)`, 0 with the sun at or below the horizon.
pub fn solar_fraction(sun_elevation_rad: f32, cloud_cover: f32, cloud_loss: f32) -> f32 {
    if !(sun_elevation_rad.is_finite()) || sun_elevation_rad <= 0.0 {
        return 0.0;
    }
    let clear = sun_elevation_rad.sin();
    (clear * (1.0 - cloud_loss * cloud_cover.clamp(0.0, 1.0))).clamp(0.0, 1.0)
}

/// Tidal stream: the current follows the tide's rate of change, power the cube of the current:
/// `|cos(2 pi (days + offset) / period)|^3`.
pub fn tidal_fraction(total_days: f64, period_days: f32, phase_offset_days: f32) -> f32 {
    if !(total_days.is_finite()) || period_days <= 0.0 {
        return 0.0;
    }
    let phase = TAU * (total_days + f64::from(phase_offset_days)) / f64::from(period_days);
    f64_to_f32(phase.cos().abs().powi(3)).clamp(0.0, 1.0)
}

/// Hydro: 0 at or below the minimum operating level, rising linearly to 1 at a full reservoir.
pub fn hydro_fraction(level: f32, min_operating_level: f32) -> f32 {
    if level <= min_operating_level || min_operating_level >= 1.0 {
        return 0.0;
    }
    ((level - min_operating_level) / (1.0 - min_operating_level)).clamp(0.0, 1.0)
}

/// Hydro reservoir after `secs`: inflow from the base flow and the rain, drain from the turbines at
/// `output_fraction`. Kept in `[0, 1]` (a full lake spills).
pub fn hydro_level_after(
    level: f32,
    rain: f32,
    output_fraction: f32,
    secs: f32,
    base_inflow_per_sec: f32,
    rain_inflow_per_sec: f32,
    drain_per_sec_at_rated: f32,
) -> f32 {
    let inflow = base_inflow_per_sec + rain.clamp(0.0, 1.0) * rain_inflow_per_sec;
    let drain = drain_per_sec_at_rated * output_fraction.clamp(0.0, 1.0);
    (level + (inflow - drain) * secs.max(0.0)).clamp(0.0, 1.0)
}

/// Biomass: full output while there is fuel.
pub fn biomass_fraction(fuel: f32) -> f32 {
    if fuel > 0.0 { 1.0 } else { 0.0 }
}

/// Biomass fuel after burning at `fraction` of rated for `secs`.
pub fn fuel_after(fuel: f32, fraction: f32, secs: f32, fuel_per_sec_at_rated: f32) -> f32 {
    (fuel - fuel_per_sec_at_rated * fraction.clamp(0.0, 1.0) * secs.max(0.0)).max(0.0)
}

/// The reporting band of `output_kw` given the current `band`: 0 for no output, else `1..=bands` (equal
/// slices of rated). A change needs the output `hysteresis * rated` past the band edge; zero output always
/// reports band 0 and any output leaves band 0.
pub fn output_band(band: u32, output_kw: f32, rated_kw: f32, bands: u32, hysteresis: f32) -> u32 {
    if output_kw <= 0.0 || rated_kw <= 0.0 || bands == 0 {
        return 0;
    }
    let fraction = (output_kw / rated_kw).clamp(0.0, 1.0);
    let slice = 1.0 / u32_to_f32(bands);
    let raw = f32_to_u32_saturating((fraction / slice).ceil()).clamp(1, bands);
    if band == 0 || raw == band {
        return raw;
    }
    // Edges of the current band (fractions): leave it only when clearly past one.
    let low = u32_to_f32(band - 1) * slice;
    let high = u32_to_f32(band) * slice;
    if fraction > high + hysteresis || fraction < low - hysteresis { raw } else { band }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn wind_curve_boundaries() {
        let curve = |v| wind_fraction(v, 3.0, 12.0, 25.0);
        assert_exact_eq!(curve(0.0), 0.0);
        assert_exact_eq!(curve(2.99), 0.0, "below cut-in");
        assert_exact_eq!(curve(3.0), 0.0, "exactly cut-in: starts from zero");
        assert!(curve(3.5) > 0.0);
        assert!((curve(7.5) - (7.5f32.powi(3) - 27.0) / (1728.0 - 27.0)).abs() < 1e-6, "cubic");
        assert_exact_eq!(curve(12.0), 1.0, "rated");
        assert_exact_eq!(curve(24.99), 1.0);
        assert_exact_eq!(curve(25.0), 0.0, "cut-out");
        assert_exact_eq!(curve(40.0), 0.0);
        assert_exact_eq!(curve(f32::NAN), 0.0);
        let mut previous = 0.0;
        for step in 0..120u8 {
            let value = curve(f32::from(step) * 0.1);
            assert!(value >= previous, "monotonic up to rated");
            previous = value;
        }
    }

    #[test]
    fn solar_is_zero_at_night_and_follows_clouds() {
        assert_exact_eq!(solar_fraction(-0.2, 0.0, 0.75), 0.0, "night");
        assert_exact_eq!(solar_fraction(0.0, 0.0, 0.75), 0.0, "horizon");
        assert!((solar_fraction(std::f32::consts::FRAC_PI_2, 0.0, 0.75) - 1.0).abs() < 1e-6, "zenith, clear");
        assert!((solar_fraction(std::f32::consts::FRAC_PI_2, 1.0, 0.75) - 0.25).abs() < 1e-6, "full overcast");
        assert!((solar_fraction(0.5, 0.5, 0.75) - 0.5f32.sin() * 0.625).abs() < 1e-6);
    }

    #[test]
    fn tide_cycles_twice_a_day() {
        let period = 0.5175;
        assert!((tidal_fraction(0.0, period, 0.0) - 1.0).abs() < 1e-6, "full current at the start");
        assert!(tidal_fraction(f64::from(period) / 4.0, period, 0.0) < 1e-6, "slack water");
        assert!((tidal_fraction(f64::from(period), period, 0.0) - 1.0).abs() < 1e-5, "one period later");
        assert!(tidal_fraction(f64::from(period) / 4.0, period, period / 4.0) > 0.99, "offset shifts the cycle");
    }

    #[test]
    fn hydro_and_biomass_boundaries() {
        assert_exact_eq!(hydro_fraction(0.15, 0.15), 0.0, "at the minimum");
        assert_exact_eq!(hydro_fraction(0.1, 0.15), 0.0);
        assert_exact_eq!(hydro_fraction(1.0, 0.15), 1.0, "full");
        assert!((hydro_fraction(0.575, 0.15) - 0.5).abs() < 1e-6);
        let rained = hydro_level_after(0.5, 1.0, 0.0, 100.0, 0.0001, 0.001, 0.002);
        assert!((rained - 0.61).abs() < 1e-5, "rain fills: {rained}");
        let drained = hydro_level_after(0.5, 0.0, 1.0, 100.0, 0.0, 0.001, 0.002);
        assert!((drained - 0.3).abs() < 1e-5, "turbines drain: {drained}");
        assert_exact_eq!(hydro_level_after(0.99, 1.0, 0.0, 1000.0, 0.0, 0.001, 0.0), 1.0, "spills at full");
        assert_exact_eq!(hydro_level_after(0.01, 0.0, 1.0, 1000.0, 0.0, 0.0, 0.002), 0.0, "never negative");

        assert_exact_eq!(biomass_fraction(0.0), 0.0);
        assert_exact_eq!(biomass_fraction(0.01), 1.0);
        assert_exact_eq!(fuel_after(1.0, 1.0, 100.0, 0.05), 0.0, "burns out, never negative");
        assert!((fuel_after(10.0, 1.0, 100.0, 0.05) - 5.0).abs() < 1e-5);
    }

    #[test]
    fn bands_with_hysteresis() {
        let band = |current, kw| output_band(current, kw, 100.0, 4, 0.03);
        assert_eq!(band(0, 0.0), 0);
        assert_eq!(band(0, 1.0), 1, "any output leaves band 0");
        assert_eq!(band(1, 26.0), 1, "just past the edge: stays");
        assert_eq!(band(1, 28.5), 2, "clearly past: moves");
        assert_eq!(band(2, 24.0), 2, "just under the lower edge: stays");
        assert_eq!(band(2, 21.0), 1, "clearly under: moves");
        assert_eq!(band(3, 100.0), 4);
        assert_eq!(band(4, 0.0), 0, "zero is always band 0");
        assert_eq!(output_band(2, 50.0, 0.0, 4, 0.03), 0, "no rating, no band");
    }
}
