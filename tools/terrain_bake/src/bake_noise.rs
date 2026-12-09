//! Noise fields only the baker uses (ridged multifractal, domain warp), built on the shared
//! `noise.rs` parameters so seeds mean the same thing in the game and the tool.

use fastnoise_lite::{DomainWarpType, FastNoiseLite};

use crate::noise::{FractalType, NoiseParams};

/// A `-1..1` noise value remapped to `0..1` (clamped).
pub fn unit(value: f32) -> f32 {
    (value * 0.5 + 0.5).clamp(0.0, 1.0)
}

/// Ridged multifractal: sharp crests (mountain ridges), values in about `-1..1`.
pub struct Ridged(FastNoiseLite);

impl Ridged {
    /// Ridged noise with `params`.
    pub fn new(params: NoiseParams) -> Self {
        Self(params.build(FractalType::Ridged))
    }

    /// Value at `(x, y)`.
    pub fn sample(&self, x: f32, y: f32) -> f32 {
        self.0.get_noise_2d(x, y)
    }

    /// Value remapped to `0..1` (clamped); 1 = ridge crest.
    pub fn sample01(&self, x: f32, y: f32) -> f32 {
        unit(self.sample(x, y))
    }
}

/// Domain warp: displaces coordinates by up to about `amplitude` units, so straight
/// features (rivers, ridges) meander.
pub struct DomainWarp(FastNoiseLite);

impl DomainWarp {
    /// Progressive fractal `OpenSimplex2` warp with `params` and `amplitude` (units).
    pub fn new(params: NoiseParams, amplitude: f32) -> Self {
        let mut noise = params.build(FractalType::DomainWarpProgressive);
        noise.set_domain_warp_type(Some(DomainWarpType::OpenSimplex2));
        noise.set_domain_warp_amp(Some(amplitude));
        Self(noise)
    }

    /// Warped coordinates of `(x, y)`.
    pub fn warp(&self, x: f32, y: f32) -> (f32, f32) {
        self.0.domain_warp_2d(x, y)
    }
}

/// Slope angle in degrees (0 = flat) of a unit normal.
pub fn slope_degrees(normal: [f32; 3]) -> f32 {
    normal[1].clamp(-1.0, 1.0).acos().to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::noise::Fbm;

    #[test]
    fn same_seed_same_values() {
        let params = NoiseParams::new(42, 1.0 / 64.0);
        let (ra, rb) = (Ridged::new(params), Ridged::new(params));
        let (wa, wb) = (DomainWarp::new(params, 30.0), DomainWarp::new(params, 30.0));
        for i in 0..200u16 {
            let (x, y) = (f32::from(i) * 7.3, f32::from(i) * -3.1);
            assert_eq!(ra.sample(x, y).to_bits(), rb.sample(x, y).to_bits());
            assert_eq!(wa.warp(x, y), wb.warp(x, y));
        }
    }

    #[test]
    fn remapped_ranges_hold() {
        let fbm = Fbm::new(NoiseParams::new(1, 1.0 / 50.0));
        let ridged = Ridged::new(NoiseParams::new(3, 1.0 / 50.0).with_octaves(4));
        for i in 0..500u16 {
            let (x, y) = (f32::from(i) * 3.7, f32::from(i * 31 % 97) * 5.3);
            assert!((0.0..=1.0).contains(&unit(fbm.sample(x, y))));
            assert!((0.0..=1.0).contains(&ridged.sample01(x, y)));
        }
    }

    #[test]
    fn warp_stays_near_the_input() {
        let warp = DomainWarp::new(NoiseParams::new(9, 1.0 / 100.0).with_octaves(3), 25.0);
        let mut moved = 0;
        for i in 0..300u16 {
            let (x, y) = (f32::from(i) * 11.0, f32::from(i) * 4.0);
            let (wx, wy) = warp.warp(x, y);
            let distance = ((wx - x).powi(2) + (wy - y).powi(2)).sqrt();
            assert!(distance < 25.0 * 4.0, "warp moved {distance}");
            if distance > 0.5 {
                moved += 1;
            }
        }
        assert!(moved > 100, "warp should move most points ({moved})");
    }

    #[test]
    fn slope_of_flat_and_45_degree_normals() {
        assert!(slope_degrees([0.0, 1.0, 0.0]).abs() < 1e-6);
        let s = std::f32::consts::FRAC_1_SQRT_2;
        assert!((slope_degrees([s, s, 0.0]) - 45.0).abs() < 1e-3);
    }
}
