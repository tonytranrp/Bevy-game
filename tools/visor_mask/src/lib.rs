//! Visor glow mask: which texels of the Sentinel's original atlas (`Image_0.jpg`) are the red eye-slit /
//! stripe glows painted into the texture. The game multiplies its visor emissive by this mask (front end only),
//! so only those texels glow and the rest of the face stays plain armour.
//!
//! Per texel (sRGB-encoded 0..1 values, as stored in the JPEG):
//! `score = smoothstep(red_lo, red_hi, R - max(G, B)) * smoothstep(bright_lo, bright_hi, R)`:
//! red hues only (grey / white highlights -> 0) and bright only (dull red grime -> 0), with soft edges.
//! The painted glows have white-hot centres (R = G = B), which that score misses; so texels fully enclosed by
//! `score > 0.5` (a hole of at most `max_hole_texels`) and the glow texels touching them get at least
//! `smoothstep(bright_lo, bright_hi, max(R, G, B))`.
//! The mask is a linear weight 0..1 stored as 8-bit greyscale (the game loads it with `is_srgb = false`).

use image::{GrayImage, Luma, RgbImage};

/// Paths under `assets/` (also used by the game: keep in sync with `src/sdk/assets/handles/visor.rs`).
pub mod paths {
    /// The texture the mask is made from (glTF base colour of the head's original faces).
    pub const SOURCE: &str = "Body/textures/Image_0.jpg";
    /// The generated mask.
    pub const MASK: &str = "Body/textures/Image_0_visor_mask.png";
}

/// Score above which a texel counts as part of a glow (for the hole fill).
const SOLID: f32 = 0.5;

/// Thresholds of the mask (defaults = the committed mask).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    /// Redness `R - max(G, B)` where the glow starts / is full.
    pub red_lo: f32,
    pub red_hi: f32,
    /// Red channel brightness where the glow starts / is full (dull red grime stays below `bright_lo`).
    pub bright_lo: f32,
    pub bright_hi: f32,
    /// Largest enclosed hole (texels) filled as a white-hot core; bigger enclosed areas never glow.
    pub max_hole_texels: usize,
}

impl Default for Params {
    fn default() -> Self {
        Self { red_lo: 0.15, red_hi: 0.30, bright_lo: 0.45, bright_hi: 0.70, max_hole_texels: 256 }
    }
}

/// Why a parameter set was rejected.
#[derive(Debug, Clone, PartialEq)]
pub enum ParamError {
    /// A threshold is NaN, infinite or outside 0..=1.
    OutOfRange(&'static str),
    /// A low threshold is not strictly below its high threshold.
    LowNotBelowHigh(&'static str),
}

impl std::fmt::Display for ParamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutOfRange(name) => write!(f, "{name} must be finite and in 0..=1"),
            Self::LowNotBelowHigh(name) => write!(f, "{name}: low must be below high"),
        }
    }
}

impl Params {
    /// Finite, in 0..=1, low < high.
    pub fn validate(&self) -> Result<(), ParamError> {
        for (name, lo, hi) in [("red", self.red_lo, self.red_hi), ("bright", self.bright_lo, self.bright_hi)] {
            if ![lo, hi].iter().all(|value| value.is_finite() && (0.0..=1.0).contains(value)) {
                return Err(ParamError::OutOfRange(name));
            }
            if lo >= hi {
                return Err(ParamError::LowNotBelowHigh(name));
            }
        }
        Ok(())
    }
}

/// Hermite step: 0 below `lo`, 1 above `hi`, smooth in between (`lo < hi`).
pub fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn unit(pixel: [u8; 3]) -> [f32; 3] {
    pixel.map(|channel| f32::from(channel) / 255.0)
}

/// Glow score of one texel from its colour (no neighbourhood).
pub fn red_score(pixel: [u8; 3], params: &Params) -> f32 {
    let [r, g, b] = unit(pixel);
    smoothstep(params.red_lo, params.red_hi, r - g.max(b)) * smoothstep(params.bright_lo, params.bright_hi, r)
}

/// Score of a texel inside a filled hole (a white-hot core): brightness only.
pub fn core_score(pixel: [u8; 3], params: &Params) -> f32 {
    let [r, g, b] = unit(pixel);
    smoothstep(params.bright_lo, params.bright_hi, r.max(g).max(b))
}

/// The whole mask (same size as `texture`).
pub fn build_mask(texture: &RgbImage, params: &Params) -> GrayImage {
    let (width, height) = texture.dimensions();
    let (w, h) = (width as usize, height as usize);
    let mut score: Vec<f32> = texture.pixels().map(|pixel| red_score(pixel.0, params)).collect();
    let solid: Vec<bool> = score.iter().map(|&value| value > SOLID).collect();
    // A core is often split into several holes by half-red texels; those (and the ring texels next to the
    // core) touch a hole, so each hole texel also lifts its 8 neighbours.
    for index in enclosed_holes(&solid, w, h, params.max_hole_texels).into_iter().flatten() {
        let (x, y) = (index % w, index / w);
        for ny in y.saturating_sub(1)..(y + 2).min(h) {
            for nx in x.saturating_sub(1)..(x + 2).min(w) {
                let near = ny * w + nx;
                if near != index && !solid[near] {
                    continue; // only the hole and the glow around it, never a texel outside the ring
                }
                let pixel = texture.get_pixel(nx as u32, ny as u32).0;
                score[near] = score[near].max(core_score(pixel, params));
            }
        }
    }
    GrayImage::from_fn(width, height, |x, y| {
        let value = score[y as usize * w + x as usize];
        Luma([(value.clamp(0.0, 1.0) * 255.0).round() as u8])
    })
}

/// 4-connected regions of non-solid texels that do not touch the border, at most `max_size` texels each.
pub fn enclosed_holes(solid: &[bool], w: usize, h: usize, max_size: usize) -> Vec<Vec<usize>> {
    let mut seen = vec![false; solid.len()];
    let mut holes = Vec::new();
    for start in 0..solid.len() {
        if solid[start] || seen[start] {
            continue;
        }
        // Flood one region, noting whether it reaches the border.
        let mut region = Vec::new();
        let mut stack = vec![start];
        let mut open = false;
        seen[start] = true;
        while let Some(index) = stack.pop() {
            region.push(index);
            let (x, y) = (index % w, index / w);
            if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                open = true;
            }
            let neighbours = [
                (x > 0).then(|| index - 1),
                (x + 1 < w).then(|| index + 1),
                (y > 0).then(|| index - w),
                (y + 1 < h).then(|| index + w),
            ];
            for next in neighbours.into_iter().flatten() {
                if !solid[next] && !seen[next] {
                    seen[next] = true;
                    stack.push(next);
                }
            }
        }
        if !open && region.len() <= max_size {
            holes.push(region);
        }
    }
    holes
}

/// Coverage numbers of a mask.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    /// Texels with any weight.
    pub nonzero: usize,
    /// Texels with weight > 0.5.
    pub above_half: usize,
    /// Sum of the weights (texel equivalents).
    pub weight_sum: f64,
}

pub fn stats(mask: &GrayImage) -> Stats {
    let values = mask.pixels().map(|pixel| pixel.0[0]);
    let (mut nonzero, mut above_half, mut weight_sum) = (0, 0, 0.0);
    for value in values {
        nonzero += usize::from(value > 0);
        above_half += usize::from(value > 127);
        weight_sum += f64::from(value) / 255.0;
    }
    Stats { nonzero, above_half, weight_sum }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRIGHT_RED: [u8; 3] = [236, 80, 70];
    const WHITE_HOT: [u8; 3] = [205, 195, 195];
    const DARK_RED_GRIME: [u8; 3] = [100, 40, 35];
    const GREY_METAL: [u8; 3] = [60, 60, 62];
    const WHITE_HIGHLIGHT: [u8; 3] = [240, 238, 236];
    const HALF_RED: [u8; 3] = [210, 140, 135];

    #[test]
    fn score_on_synthetic_pixels() {
        let params = Params::default();
        assert!(red_score(BRIGHT_RED, &params) > 0.99, "bright red glows fully");
        assert_eq!(red_score(DARK_RED_GRIME, &params), 0.0, "dull red grime is too dark");
        assert_eq!(red_score(GREY_METAL, &params), 0.0);
        assert_eq!(red_score(WHITE_HIGHLIGHT, &params), 0.0, "white highlight is not red");
        // Soft edge: half-way red at full brightness is in between, and the score rises with redness.
        let edge = red_score([200, 145, 140], &params);
        assert!(edge > 0.05 && edge < 0.95, "soft edge, got {edge}");
        let redder = red_score([200, 135, 130], &params);
        assert!(redder > edge);
        // Core: white-hot is bright, so a filled core glows; grey is not.
        assert!(core_score(WHITE_HOT, &params) > 0.99);
        assert_eq!(core_score(GREY_METAL, &params), 0.0);
    }

    #[test]
    fn smoothstep_shape() {
        assert_eq!(smoothstep(0.2, 0.4, 0.1), 0.0);
        assert_eq!(smoothstep(0.2, 0.4, 0.5), 1.0);
        assert!((smoothstep(0.2, 0.4, 0.3) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn params_validation() {
        assert_eq!(Params::default().validate(), Ok(()));
        let swapped = Params { red_lo: 0.3, red_hi: 0.15, ..Params::default() };
        assert_eq!(swapped.validate(), Err(ParamError::LowNotBelowHigh("red")));
        let equal = Params { bright_lo: 0.5, bright_hi: 0.5, ..Params::default() };
        assert_eq!(equal.validate(), Err(ParamError::LowNotBelowHigh("bright")));
        let nan = Params { red_hi: f32::NAN, ..Params::default() };
        assert_eq!(nan.validate(), Err(ParamError::OutOfRange("red")));
        let big = Params { bright_hi: 1.5, ..Params::default() };
        assert_eq!(big.validate(), Err(ParamError::OutOfRange("bright")));
    }

    /// A red ring with a white-hot centre on grey: the centre is filled; a gap in the ring keeps it empty;
    /// an enclosed area bigger than `max_hole_texels` stays empty.
    #[test]
    fn white_hot_core_is_filled_only_when_enclosed_and_small() {
        let params = Params::default();
        let ring = |gap: bool, size: u32| {
            RgbImage::from_fn(size, size, |x, y| {
                let edge = x == 2 || y == 2 || x == size - 3 || y == size - 3;
                let inside = x > 2 && y > 2 && x < size - 3 && y < size - 3;
                if edge && !(gap && y == 2 && x == size / 2) {
                    image::Rgb(BRIGHT_RED)
                } else if inside {
                    image::Rgb(WHITE_HOT)
                } else {
                    image::Rgb(GREY_METAL)
                }
            })
        };
        let closed = build_mask(&ring(false, 9), &params);
        assert_eq!(closed.get_pixel(4, 4).0[0], 255, "core filled");
        // A half-red texel inside the core (solid, but < 1) is lifted with the core around it.
        let mut speck = ring(false, 9);
        speck.put_pixel(4, 4, image::Rgb(HALF_RED));
        let half = red_score(HALF_RED, &params);
        assert!(half > SOLID && half < 0.99, "half-red speck is solid but partial: {half}");
        assert_eq!(build_mask(&speck, &params).get_pixel(4, 4).0[0], 255, "speck lifted");
        assert_eq!(closed.get_pixel(2, 2).0[0], 255, "ring glows");
        assert_eq!(closed.get_pixel(0, 0).0[0], 0, "grey outside stays dark");

        let open = build_mask(&ring(true, 9), &params);
        assert_eq!(open.get_pixel(4, 4).0[0], 0, "not enclosed: not a core");

        let big = build_mask(&ring(false, 24), &params);
        assert!((24 - 6) * (24 - 6) > params.max_hole_texels);
        assert_eq!(big.get_pixel(12, 12).0[0], 0, "too big to be a core");
    }

    /// The committed mask is exactly what the generator makes from the committed texture today.
    #[test]
    fn committed_mask_matches_regenerated() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let texture = image::open(root.join(paths::SOURCE)).expect("source texture").to_rgb8();
        let committed = image::open(root.join(paths::MASK)).expect("committed mask");
        assert!(matches!(committed, image::DynamicImage::ImageLuma8(_)), "8-bit greyscale");
        let regenerated = build_mask(&texture, &Params::default());
        assert_eq!(committed.to_luma8().dimensions(), texture.dimensions());
        assert!(committed.to_luma8() == regenerated, "regenerate with `cargo run -p visor_mask`");
    }
}
