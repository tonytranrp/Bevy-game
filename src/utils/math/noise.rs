//! Deterministic noise: a thin wrapper over `fastnoise-lite` (fBm; the ridged and domain-warp
//! fields only the terrain baker uses live in `tools/terrain_bake/src/bake_noise.rs`).
//!
//! Std-only on purpose (no Bevy types): `tools/terrain_bake` compiles this same file
//! (`#[path]` include) so the baked test terrain and runtime scatter rules share one source.
//! Same seed + same parameters = same values on every run and platform (fastnoise-lite is
//! pure f32 arithmetic, no global state).

pub(crate) use fastnoise_lite::FractalType;
use fastnoise_lite::{FastNoiseLite, NoiseType};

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

    /// A configured generator (shared with `tools/terrain_bake`'s ridged and warp fields).
    pub(crate) fn build(&self, fractal: FractalType) -> FastNoiseLite {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_values() {
        let params = NoiseParams::new(42, 1.0 / 64.0);
        let (a, b) = (Fbm::new(params), Fbm::new(params));
        for i in 0..200u16 {
            let (x, y) = (f32::from(i) * 7.3, f32::from(i) * -3.1);
            assert_eq!(a.sample(x, y).to_bits(), b.sample(x, y).to_bits());
        }
    }

    #[test]
    fn seeds_differ_and_ranges_hold() {
        let a = Fbm::new(NoiseParams::new(1, 1.0 / 50.0));
        let b = Fbm::new(NoiseParams::new(2, 1.0 / 50.0));
        let mut differing = 0;
        for i in 0..500u16 {
            let (x, y) = (f32::from(i) * 3.7, f32::from(i * 31 % 97) * 5.3);
            let (va, vb) = (a.sample(x, y), b.sample(x, y));
            if (va - vb).abs() > 1e-3 {
                differing += 1;
            }
            assert!((-1.01..=1.01).contains(&va));
        }
        assert!(differing > 400, "seeds should give different patterns ({differing})");
    }
}
