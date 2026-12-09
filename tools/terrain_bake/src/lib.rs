//! Offline terrain baker (never linked into the game).
//!
//! - [`generate`]: the deterministic TestRegion heightmap (river valley, ridges, plateau).
//! - [`pipeline`]: the real region bake (16-bit PNG source -> game files), with the
//!   [`pipeline::HeightModifier`] extension point for road flattening and river carving.
//! - this file: the height grid, 16-bit quantisation and the files the game reads.
//!
//! Output files in `assets/Regions/<Region>/terrain/`:
//! - `heightmap.r16`: `samples x samples` little-endian `u16`, row-major, row = +Z,
//!   column = +X; `0` = `height_min_m`, `65535` = `height_max_m`;
//! - `heightmap.r16.ron`: the sidecar the game's `.r16` loader reads (samples, size, range);
//! - `normal.png`: RGB8 world-space unit normals, `rgb = n * 0.5 + 0.5` (x, y = up, z);
//! - `slope.png`: L8 slope angle, `value = degrees / 90 * 255`;
//! - `chunk_bounds.ron`: min/max height of every 128 m chunk.
//!
//! Normals, slopes and bounds are computed from the *dequantised* heights, i.e. exactly what
//! the game loads, with the game's own formulas (`src/utils/math/heightfield.rs`, included
//! below).

#[path = "../../../src/utils/math/heightfield.rs"]
pub mod heightfield;
#[path = "../../../src/utils/math/noise.rs"]
pub mod noise;

pub mod bake_noise;
pub mod generate;
pub mod pipeline;
pub mod procedural;

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use heightfield::{ChunkLayout, GridSpec};

/// Samples per side of a region heightmap (1 m per sample over 1536 m).
pub const REGION_SAMPLES: u32 = 1537;
/// Side length of a region in metres.
pub const REGION_SIZE_M: f32 = 1536.0;
/// Cells per terrain chunk side (128 m chunks, 12 x 12 per region).
pub const CHUNK_CELLS: u32 = 128;

/// Everything that can go wrong in a bake.
#[derive(Debug)]
pub enum BakeError {
    /// File system error on `path`.
    Io { path: PathBuf, source: std::io::Error },
    /// The source image could not be decoded or encoded.
    Image { path: PathBuf, message: String },
    /// The source heightmap is not 16-bit greyscale.
    BitDepth { path: PathBuf, found: String },
    /// The source heightmap has the wrong size.
    Size { path: PathBuf, width: u32, height: u32, expected: String },
    /// A layout value is invalid (sizes, ranges).
    Layout(String),
    /// A RON file could not be read or written.
    Ron { path: PathBuf, message: String },
    /// An input that was asked for does not exist.
    MissingInput { what: &'static str, path: PathBuf },
    /// A requested pipeline step is planned but not built yet.
    NotImplemented { what: &'static str, path: PathBuf },
    /// The region name is not a plain PascalCase identifier.
    RegionName(String),
}

impl fmt::Display for BakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Image { path, message } => write!(f, "{}: {message}", path.display()),
            Self::BitDepth { path, found } => {
                write!(f, "{}: expected a 16-bit greyscale PNG, found {found}", path.display())
            }
            Self::Size { path, width, height, expected } => {
                write!(f, "{}: size {width}x{height}, expected {expected}", path.display())
            }
            Self::Layout(message) => write!(f, "invalid layout: {message}"),
            Self::Ron { path, message } => write!(f, "{}: {message}", path.display()),
            Self::MissingInput { what, path } => {
                write!(f, "{what} was requested but {} does not exist", path.display())
            }
            Self::NotImplemented { what, path } => write!(
                f,
                "{what} ({}) is a planned bake step that is not implemented yet; bake without it",
                path.display()
            ),
            Self::RegionName(name) => {
                write!(f, "region name {name:?} must be PascalCase letters and digits (e.g. TestRegion)")
            }
        }
    }
}

impl std::error::Error for BakeError {}

/// The sidecar next to `heightmap.r16` (`heightmap.r16.ron`). Field names are the game
/// loader's `HeightmapLayout` (`src/sdk/terrain/loader.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HeightmapLayout {
    /// Samples per side.
    pub samples: u32,
    /// Side length in metres.
    pub size_m: f32,
    /// Height of value 0.
    pub height_min_m: f32,
    /// Height of value 65535.
    pub height_max_m: f32,
}

impl HeightmapLayout {
    /// Checks sizes and range (same rules as the game loader).
    pub fn validate(&self) -> Result<(), BakeError> {
        if self.samples < 2 {
            return Err(BakeError::Layout(format!("samples {} < 2", self.samples)));
        }
        if !(self.size_m.is_finite() && self.size_m > 0.0) {
            return Err(BakeError::Layout(format!("size_m {} must be positive", self.size_m)));
        }
        if !(self.height_min_m.is_finite() && self.height_max_m.is_finite() && self.height_max_m > self.height_min_m) {
            return Err(BakeError::Layout(format!(
                "height range {}..{} must be finite and increasing",
                self.height_min_m, self.height_max_m
            )));
        }
        Ok(())
    }

    /// The grid shape.
    pub fn spec(&self) -> GridSpec {
        GridSpec { samples: self.samples, size_m: self.size_m }
    }
}

/// A height grid in metres (row-major, row = +Z) with its layout.
#[derive(Debug, Clone, PartialEq)]
pub struct HeightGrid {
    pub layout: HeightmapLayout,
    pub heights: Vec<f32>,
}

impl HeightGrid {
    /// Builds a grid; checks the layout and the number of heights.
    pub fn new(layout: HeightmapLayout, heights: Vec<f32>) -> Result<Self, BakeError> {
        layout.validate()?;
        if heights.len() != layout.spec().sample_count() {
            return Err(BakeError::Layout(format!(
                "{} heights for {} x {} samples",
                heights.len(),
                layout.samples,
                layout.samples
            )));
        }
        Ok(Self { layout, heights })
    }

    /// Quantises to `u16` over the layout's height range (clamped, rounded).
    pub fn quantize(&self) -> Vec<u16> {
        let (low, high) = (self.layout.height_min_m, self.layout.height_max_m);
        let scale = 65535.0 / (high - low);
        self.heights.iter().map(|&h| ((h - low) * scale).round().clamp(0.0, 65535.0) as u16).collect()
    }

    /// The grid the game sees after loading the quantised file.
    pub fn from_quantized(layout: HeightmapLayout, values: &[u16]) -> Result<Self, BakeError> {
        let (low, high) = (layout.height_min_m, layout.height_max_m);
        let step = (high - low) / 65535.0;
        Self::new(layout, values.iter().map(|&v| low + f32::from(v) * step).collect())
    }

    /// Smooth unit normal at every sample (central differences, the game's formula).
    pub fn normals(&self) -> Vec<[f32; 3]> {
        let spec = self.layout.spec();
        let spacing = spec.spacing();
        let mut normals = Vec::with_capacity(spec.sample_count());
        for row in 0..spec.samples {
            for col in 0..spec.samples {
                normals.push(heightfield::normal_at_sample(&self.heights, spec.samples, spacing, col, row));
            }
        }
        normals
    }

    /// Min/max height of every chunk, row-major by chunk (`z * n + x`).
    pub fn chunk_bounds(&self, chunk_cells: u32) -> Result<ChunkBounds, BakeError> {
        let layout = ChunkLayout::new(self.layout.samples, chunk_cells).ok_or_else(|| {
            BakeError::Layout(format!(
                "samples - 1 = {} is not a multiple of {chunk_cells} cells per chunk",
                self.layout.samples.saturating_sub(1)
            ))
        })?;
        let n = layout.chunks_per_side();
        let mut chunks = Vec::with_capacity(layout.chunk_count() as usize);
        for z in 0..n {
            for x in 0..n {
                let (min_m, max_m) = layout.chunk_bounds(&self.heights, x, z);
                chunks.push(ChunkBound { x, z, min_m, max_m });
            }
        }
        Ok(ChunkBounds { chunk_cells, chunks_per_side: n, chunks })
    }
}

/// One chunk's height range.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChunkBound {
    pub x: u32,
    pub z: u32,
    pub min_m: f32,
    pub max_m: f32,
}

/// `chunk_bounds.ron`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChunkBounds {
    pub chunk_cells: u32,
    pub chunks_per_side: u32,
    pub chunks: Vec<ChunkBound>,
}

/// Little-endian bytes of a `.r16` file.
pub fn encode_r16(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

/// Values of a `.r16` file (`None` for an odd byte count).
pub fn decode_r16(bytes: &[u8]) -> Option<Vec<u16>> {
    bytes
        .len()
        .is_multiple_of(2)
        .then(|| bytes.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect())
}

/// RGB8 encoding of unit normals (`n * 0.5 + 0.5`).
pub fn encode_normals(normals: &[[f32; 3]]) -> Vec<u8> {
    let channel = |v: f32| ((v * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
    normals.iter().flat_map(|n| [channel(n[0]), channel(n[1]), channel(n[2])]).collect()
}

/// L8 encoding of slope angles (`degrees / 90 * 255`).
pub fn encode_slopes(normals: &[[f32; 3]]) -> Vec<u8> {
    normals.iter().map(|&n| (bake_noise::slope_degrees(n) / 90.0 * 255.0).round().clamp(0.0, 255.0) as u8).collect()
}

/// File names written by [`write_terrain`].
pub mod files {
    pub const HEIGHTMAP: &str = "heightmap.r16";
    pub const SIDECAR: &str = "heightmap.r16.ron";
    pub const NORMAL: &str = "normal.png";
    pub const SLOPE: &str = "slope.png";
    pub const BOUNDS: &str = "chunk_bounds.ron";
}

/// What [`write_terrain`] wrote.
#[derive(Debug, Clone, PartialEq)]
pub struct BakeReport {
    pub samples: u32,
    pub height_range_m: (f32, f32),
    pub chunks: u32,
    pub files: Vec<PathBuf>,
}

/// Quantises `grid` and writes the five game files into `dir` (created if needed).
pub fn write_terrain(dir: &Path, grid: &HeightGrid) -> Result<BakeReport, BakeError> {
    std::fs::create_dir_all(dir).map_err(|source| BakeError::Io { path: dir.to_path_buf(), source })?;
    let quantized = grid.quantize();
    let loaded = HeightGrid::from_quantized(grid.layout, &quantized)?;
    let normals = loaded.normals();
    let bounds = loaded.chunk_bounds(CHUNK_CELLS)?;
    let samples = grid.layout.samples;

    let write = |name: &str, bytes: &[u8]| -> Result<PathBuf, BakeError> {
        let path = dir.join(name);
        std::fs::write(&path, bytes).map_err(|source| BakeError::Io { path: path.clone(), source })?;
        Ok(path)
    };
    let save_png = |name: &str, bytes: &[u8], color: image::ExtendedColorType| -> Result<PathBuf, BakeError> {
        let path = dir.join(name);
        image::save_buffer_with_format(&path, bytes, samples, samples, color, image::ImageFormat::Png)
            .map_err(|error| BakeError::Image { path: path.clone(), message: error.to_string() })?;
        Ok(path)
    };

    let mut files = vec![
        write(files::HEIGHTMAP, &encode_r16(&quantized))?,
        write(files::SIDECAR, to_ron(&grid.layout, &dir.join(files::SIDECAR))?.as_bytes())?,
    ];
    files.push(save_png(files::NORMAL, &encode_normals(&normals), image::ExtendedColorType::Rgb8)?);
    files.push(save_png(files::SLOPE, &encode_slopes(&normals), image::ExtendedColorType::L8)?);
    files.push(write(files::BOUNDS, to_ron(&bounds, &dir.join(files::BOUNDS))?.as_bytes())?);

    let (low, high) =
        loaded.heights.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &h| (lo.min(h), hi.max(h)));
    Ok(BakeReport { samples, height_range_m: (low, high), chunks: bounds.chunks.len() as u32, files })
}

/// Pretty RON text of `value` (errors name `path`).
fn to_ron<T: Serialize>(value: &T, path: &Path) -> Result<String, BakeError> {
    ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
        .map_err(|error| BakeError::Ron { path: path.to_path_buf(), message: error.to_string() })
}

/// `assets/` of the repository (relative to this crate).
pub fn assets_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// `assets/Regions/<region>/terrain`, after checking the name is plain PascalCase.
pub fn region_terrain_dir(assets: &Path, region: &str) -> Result<PathBuf, BakeError> {
    let valid = region.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && region.chars().all(|c| c.is_ascii_alphanumeric());
    if !valid {
        return Err(BakeError::RegionName(region.to_owned()));
    }
    Ok(assets.join("Regions").join(region).join("terrain"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(samples: u32) -> HeightmapLayout {
        HeightmapLayout { samples, size_m: (samples - 1) as f32, height_min_m: 0.0, height_max_m: 450.0 }
    }

    #[test]
    fn r16_round_trip_and_quantisation() {
        let values = vec![0u16, 1, 255, 256, 65534, 65535];
        assert_eq!(decode_r16(&encode_r16(&values)), Some(values));
        assert_eq!(decode_r16(&[1, 2, 3]), None);
        assert_eq!(encode_r16(&[0x1234]), vec![0x34, 0x12], "little-endian");

        let grid =
            HeightGrid::new(layout(3), vec![-5.0, 0.0, 225.0, 449.99, 450.0, 999.0, 1.0, 2.0, 3.0]).expect("grid");
        let q = grid.quantize();
        assert_eq!(q[0], 0, "clamped low");
        assert_eq!(q[4], 65535);
        assert_eq!(q[5], 65535, "clamped high");
        assert_eq!(q[2], 32768);
        let back = HeightGrid::from_quantized(grid.layout, &q).expect("grid");
        let step = 450.0 / 65535.0;
        for (a, b) in grid.heights.iter().zip(&back.heights) {
            assert!((a.clamp(0.0, 450.0) - b).abs() <= step * 0.5 + 1e-4);
        }
    }

    #[test]
    fn grid_and_layout_validation() {
        assert!(HeightGrid::new(layout(3), vec![0.0; 8]).is_err());
        let mut bad = layout(3);
        bad.height_max_m = bad.height_min_m;
        assert!(bad.validate().is_err());
        bad = layout(3);
        bad.size_m = 0.0;
        assert!(bad.validate().is_err());
        bad = layout(3);
        bad.samples = 1;
        assert!(bad.validate().is_err());
        assert!(region_terrain_dir(Path::new("a"), "TestRegion").is_ok());
        for name in ["", "testRegion", "../x", "Test Region", "Test/Region"] {
            assert!(region_terrain_dir(Path::new("a"), name).is_err(), "{name:?}");
        }
    }

    #[test]
    fn chunk_bounds_match_brute_force() {
        let samples = 2 * 128 + 1;
        let mut heights = Vec::new();
        for row in 0..samples {
            for col in 0..samples {
                heights.push(((col * 7 + row * 13) % 101) as f32 + if col == 200 && row == 3 { 300.0 } else { 0.0 });
            }
        }
        let grid = HeightGrid::new(layout(samples), heights.clone()).expect("grid");
        let bounds = grid.chunk_bounds(128).expect("bounds");
        assert_eq!(bounds.chunks_per_side, 2);
        assert_eq!(bounds.chunks.len(), 4);
        for chunk in &bounds.chunks {
            let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
            for row in chunk.z * 128..=chunk.z * 128 + 128 {
                for col in chunk.x * 128..=chunk.x * 128 + 128 {
                    let h = heights[(row * samples + col) as usize];
                    low = low.min(h);
                    high = high.max(h);
                }
            }
            assert_eq!((chunk.min_m, chunk.max_m), (low, high), "chunk {} {}", chunk.x, chunk.z);
        }
        assert_eq!(bounds.chunks[1].max_m, 300.0 + ((200 * 7 + 3 * 13) % 101) as f32, "spike in chunk (1, 0)");
        assert!(HeightGrid::new(layout(100), vec![0.0; 100 * 100]).expect("grid").chunk_bounds(128).is_err());
    }

    #[test]
    fn normal_and_slope_encoding() {
        let encoded = encode_normals(&[[0.0, 1.0, 0.0], [-1.0, 0.0, 1.0]]);
        assert_eq!(encoded, vec![128, 255, 128, 0, 128, 255]);
        let slopes = encode_slopes(&[
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [-std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2, 0.0],
        ]);
        assert_eq!(&slopes[..2], &[0, 255]);
        assert!(slopes[2].abs_diff(128) <= 1, "45 degrees ~ half scale: {}", slopes[2]);
    }

    #[test]
    fn write_terrain_writes_every_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let samples = 129;
        let heights: Vec<f32> = (0..samples * samples).map(|i| (i % samples) as f32 * 0.5).collect();
        let grid = HeightGrid::new(layout(samples), heights).expect("grid");
        let report = write_terrain(dir.path(), &grid).expect("written");
        assert_eq!(report.files.len(), 5);
        assert_eq!(report.chunks, 1);
        let bytes = std::fs::read(dir.path().join(files::HEIGHTMAP)).expect("r16");
        assert_eq!(bytes.len(), (samples * samples * 2) as usize);
        let sidecar: HeightmapLayout =
            ron::from_str(&std::fs::read_to_string(dir.path().join(files::SIDECAR)).expect("sidecar")).expect("parse");
        assert_eq!(sidecar, grid.layout);
        let bounds: ChunkBounds =
            ron::from_str(&std::fs::read_to_string(dir.path().join(files::BOUNDS)).expect("bounds")).expect("parse");
        assert_eq!(bounds.chunks.len(), 1);
        let normal = image::open(dir.path().join(files::NORMAL)).expect("normal png").to_rgb8();
        assert_eq!(normal.dimensions(), (samples, samples));
        let slope = image::open(dir.path().join(files::SLOPE)).expect("slope png").to_luma8();
        assert_eq!(slope.dimensions(), (samples, samples));
        // Ramp h = 0.5 x: slope atan(0.5) = 26.57 degrees everywhere.
        let expected = (0.5f32.atan().to_degrees() / 90.0 * 255.0).round() as u8;
        assert!(slope.pixels().all(|p| p.0[0].abs_diff(expected) <= 1));
    }
}
