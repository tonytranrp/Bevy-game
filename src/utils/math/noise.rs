//! Deterministic noise: a thin wrapper over `fastnoise-lite` (fBm, ridged, domain warp).
//!
//! Std-only on purpose (no Bevy types): `tools/terrain_bake` compiles this same file
//! (`#[path]` include) so the baked test terrain and runtime scatter rules share one source.
//! Same seed + same parameters = same values on every run and platform (fastnoise-lite is
//! pure f32 arithmetic, no global state).

#![allow(dead_code, reason = "toolkit shared with tools/terrain_bake; some helpers are only used there or by tests")]

use fastnoise_lite::{DomainWarpType, FastNoiseLite, FractalType, NoiseType};

/// Fractal noise parameters. Coordinates are in world units (metres); `frequency` is
/// cycles per unit (e.g. `1.0 / 600.0` for 600 m features).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseParams {
    /// Seed; different seeds give unrelated patterns.
    pub seed: i32,
    /// Base frequency (cycles per unit).
    pub frequency: f32,
    /// Number of octaves (1..=16).
    pub octaves: i32,
    /// Frequency multiplier per octave (usually 2).
    pub lacunarity: f32,
    /// Amplitude multiplier per octave (usually 0.5).
    pub gain: f32,
}

impl NoiseParams {
    /// fBm defaults: 5 octaves, lacunarity 2, gain 0.5.
    pub const fn new(seed: i32, frequency: f32) -> Self {
        Self { seed, frequency, octaves: 5, lacunarity: 2.0, gain: 0.5 }
    }

    /// Same parameters with another octave count.
    pub const fn with_octaves(mut self, octaves: i32) -> Self {
        self.octaves = octaves;
        self
    }

    fn build(&self, fractal: FractalType) -> FastNoiseLite {
        let mut noise = FastNoiseLite::with_seed(self.seed);
        noise.set_noise_type(Some(NoiseType::OpenSimplex2));
        noise.set_frequency(Some(self.frequency));
        noise.set_fractal_type(Some(fractal));
        noise.set_fractal_octaves(Some(self.octaves.clamp(1, 16)));
        noise.set_fractal_lacunarity(Some(self.lacunarity));
        noise.set_fractal_gain(Some(self.gain));
        noise
    }
}

/// Fractal Brownian motion, values in about `-1..1`.
pub struct Fbm(FastNoiseLite);

impl Fbm {
    /// fBm with `params`.
    pub fn new(params: NoiseParams) -> Self {
        Self(params.build(FractalType::FBm))
    }

    /// Value at `(x, y)`.
    pub fn sample(&self, x: f32, y: f32) -> f32 {
        self.0.get_noise_2d(x, y)
    }

    /// Value remapped to `0..1` (clamped).
    pub fn sample01(&self, x: f32, y: f32) -> f32 {
        (self.sample(x, y) * 0.5 + 0.5).clamp(0.0, 1.0)
    }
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
        (self.sample(x, y) * 0.5 + 0.5).clamp(0.0, 1.0)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_values() {
        let params = NoiseParams::new(42, 1.0 / 64.0);
        let (a, b) = (Fbm::new(params), Fbm::new(params));
        let (ra, rb) = (Ridged::new(params), Ridged::new(params));
        let (wa, wb) = (DomainWarp::new(params, 30.0), DomainWarp::new(params, 30.0));
        for i in 0..200u16 {
            let (x, y) = (f32::from(i) * 7.3, f32::from(i) * -3.1);
            assert_eq!(a.sample(x, y).to_bits(), b.sample(x, y).to_bits());
            assert_eq!(ra.sample(x, y).to_bits(), rb.sample(x, y).to_bits());
            assert_eq!(wa.warp(x, y), wb.warp(x, y));
        }
    }

    #[test]
    fn seeds_differ_and_ranges_hold() {
        let a = Fbm::new(NoiseParams::new(1, 1.0 / 50.0));
        let b = Fbm::new(NoiseParams::new(2, 1.0 / 50.0));
        let ridged = Ridged::new(NoiseParams::new(3, 1.0 / 50.0).with_octaves(4));
        let mut differing = 0;
        for i in 0..500u16 {
            let (x, y) = (f32::from(i) * 3.7, f32::from(i * 31 % 97) * 5.3);
            let (va, vb) = (a.sample(x, y), b.sample(x, y));
            if (va - vb).abs() > 1e-3 {
                differing += 1;
            }
            assert!((-1.01..=1.01).contains(&va));
            assert!((0.0..=1.0).contains(&a.sample01(x, y)));
            assert!((0.0..=1.0).contains(&ridged.sample01(x, y)));
        }
        assert!(differing > 400, "seeds should give different patterns ({differing})");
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
}
