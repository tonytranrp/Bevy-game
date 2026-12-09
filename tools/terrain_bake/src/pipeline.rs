//! The region bake: `assets/Regions/<Region>/terrain/source/heightmap_src.png` (16-bit
//! greyscale, `samples x samples`) + `heightmap_src.ron` (size and height range) -> the game
//! files (see the crate doc).
//!
//! Extension point: [`HeightModifier`]s run on the height grid, in order, between reading
//! the source and writing the outputs. Road flattening (`paths.ron`) and river carving
//! (`water.ron`) are the planned modifiers; [`resolve_modifiers`] is where they plug in.
//! Asking for one today fails with a clear message: missing file, or "not implemented yet".

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::{BakeError, BakeReport, CHUNK_CELLS, HeightGrid, HeightmapLayout, write_terrain};

/// Source file names inside `terrain/source/`.
pub mod source_files {
    pub const HEIGHTMAP: &str = "heightmap_src.png";
    pub const LAYOUT: &str = "heightmap_src.ron";
}

/// `heightmap_src.ron`: what the 16-bit values mean.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct SourceLayout {
    /// Side length in metres.
    pub size_m: f32,
    /// Height of value 0.
    pub height_min_m: f32,
    /// Height of value 65535.
    pub height_max_m: f32,
}

/// One bake step that edits the height grid (road flattening, river carving, ...).
pub trait HeightModifier {
    /// Short name for logs.
    fn name(&self) -> &'static str;
    /// Edits `grid` in place.
    fn apply(&self, grid: &mut HeightGrid) -> Result<(), BakeError>;
}

/// Optional bake steps the caller can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierRequest {
    /// Flatten the terrain under the roads of `<Region>/paths.ron`.
    Paths,
    /// Carve river beds and lake basins from `<Region>/water.ron`.
    Water,
}

impl ModifierRequest {
    /// The region-level data file the step reads.
    pub fn file_name(self) -> &'static str {
        match self {
            Self::Paths => "paths.ron",
            Self::Water => "water.ron",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Paths => "road flattening",
            Self::Water => "river carving",
        }
    }
}

/// Turns the requests into modifiers. `region_dir` is `assets/Regions/<Region>`.
/// Missing data files are an error; so is any planned step (none is built yet).
pub fn resolve_modifiers(
    region_dir: &Path,
    requests: &[ModifierRequest],
) -> Result<Vec<Box<dyn HeightModifier>>, BakeError> {
    requests.iter().map(|&request| resolve_modifier(region_dir, request)).collect()
}

/// One requested step: its data file must exist. No step is built yet, so an existing file
/// ends in [`BakeError::NotImplemented`]; the real `RoadFlatten` / `RiverCarve` modifiers
/// will parse the file and be returned here.
fn resolve_modifier(region_dir: &Path, request: ModifierRequest) -> Result<Box<dyn HeightModifier>, BakeError> {
    let path = region_dir.join(request.file_name());
    if !path.is_file() {
        return Err(BakeError::MissingInput { what: request.description(), path });
    }
    Err(BakeError::NotImplemented { what: request.description(), path })
}

/// Reads and validates a 16-bit greyscale square PNG whose `samples - 1` is a multiple of
/// the chunk size. Returns `(samples, values)`.
pub fn read_source_png(path: &Path) -> Result<(u32, Vec<u16>), BakeError> {
    let image = image::open(path).map_err(|error| match error {
        image::ImageError::IoError(source) => BakeError::Io { path: path.to_path_buf(), source },
        other => BakeError::Image { path: path.to_path_buf(), message: other.to_string() },
    })?;
    if image.color() != image::ColorType::L16 {
        return Err(BakeError::BitDepth { path: path.to_path_buf(), found: format!("{:?}", image.color()) });
    }
    let (width, height) = (image.width(), image.height());
    let chunked = width >= 2 && (width - 1).is_multiple_of(CHUNK_CELLS);
    if width != height || !chunked {
        return Err(BakeError::Size {
            path: path.to_path_buf(),
            width,
            height,
            expected: format!("square, n * {CHUNK_CELLS} + 1 samples per side (e.g. 1537)"),
        });
    }
    Ok((width, image.into_luma16().into_raw()))
}

fn read_layout(path: &Path) -> Result<SourceLayout, BakeError> {
    let text = std::fs::read_to_string(path).map_err(|source| match source.kind() {
        std::io::ErrorKind::NotFound => BakeError::MissingInput { what: "the source layout", path: path.to_path_buf() },
        _ => BakeError::Io { path: path.to_path_buf(), source },
    })?;
    ron::from_str(&text).map_err(|error| BakeError::Ron { path: path.to_path_buf(), message: error.to_string() })
}

/// Where a bake reads and writes.
#[derive(Debug, Clone, PartialEq)]
pub struct BakePaths {
    /// `assets/Regions/<Region>`.
    pub region_dir: PathBuf,
    /// `.../terrain` (outputs).
    pub terrain_dir: PathBuf,
    /// `.../terrain/source` (inputs).
    pub source_dir: PathBuf,
}

impl BakePaths {
    /// Paths for `region` under `assets`.
    pub fn new(assets: &Path, region: &str) -> Result<Self, BakeError> {
        let terrain_dir = crate::region_terrain_dir(assets, region)?;
        let region_dir = terrain_dir.parent().map(Path::to_path_buf).unwrap_or_else(|| assets.to_path_buf());
        Ok(Self { source_dir: terrain_dir.join("source"), region_dir, terrain_dir })
    }
}

/// Full bake: read + validate the source, apply the requested modifiers, write the outputs.
pub fn bake(paths: &BakePaths, requests: &[ModifierRequest]) -> Result<BakeReport, BakeError> {
    let png = paths.source_dir.join(source_files::HEIGHTMAP);
    if !png.is_file() {
        return Err(BakeError::MissingInput { what: "the source heightmap", path: png });
    }
    let modifiers = resolve_modifiers(&paths.region_dir, requests)?;
    let source = read_layout(&paths.source_dir.join(source_files::LAYOUT))?;
    let (samples, values) = read_source_png(&png)?;
    let layout = HeightmapLayout {
        samples,
        size_m: source.size_m,
        height_min_m: source.height_min_m,
        height_max_m: source.height_max_m,
    };
    let mut grid = HeightGrid::from_quantized(layout, &values)?;
    for modifier in &modifiers {
        modifier.apply(&mut grid)?;
    }
    write_terrain(&paths.terrain_dir, &grid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode_r16, files};

    fn write_png16(path: &Path, size: u32, value: impl Fn(u32, u32) -> u16) {
        let mut data = Vec::new();
        for row in 0..size {
            for col in 0..size {
                data.push(value(col, row));
            }
        }
        let image = image::ImageBuffer::<image::Luma<u16>, Vec<u16>>::from_raw(size, size, data).expect("buffer");
        image.save(path).expect("save png");
    }

    fn setup(size: u32) -> (tempfile::TempDir, BakePaths) {
        let assets = tempfile::tempdir().expect("temp dir");
        let paths = BakePaths::new(assets.path(), "Unit").expect("paths");
        std::fs::create_dir_all(&paths.source_dir).expect("dirs");
        write_png16(&paths.source_dir.join(source_files::HEIGHTMAP), size, |col, row| (col * 100 + row * 3) as u16);
        std::fs::write(
            paths.source_dir.join(source_files::LAYOUT),
            "(size_m: 128.0, height_min_m: -10.0, height_max_m: 300.0)",
        )
        .expect("layout");
        (assets, paths)
    }

    #[test]
    fn bakes_a_valid_source() {
        let (_assets, paths) = setup(129);
        let report = bake(&paths, &[]).expect("bake");
        assert_eq!(report.samples, 129);
        assert_eq!(report.chunks, 1);
        let bytes = std::fs::read(paths.terrain_dir.join(files::HEIGHTMAP)).expect("r16");
        let values = decode_r16(&bytes).expect("even");
        // Same range in and out: the values survive unchanged.
        assert_eq!(values[0], 0);
        assert_eq!(values[1], 100);
        assert_eq!(values[129], 3);
        let sidecar: HeightmapLayout =
            ron::from_str(&std::fs::read_to_string(paths.terrain_dir.join(files::SIDECAR)).expect("sidecar"))
                .expect("parse");
        assert_eq!(sidecar, HeightmapLayout { samples: 129, size_m: 128.0, height_min_m: -10.0, height_max_m: 300.0 });
    }

    #[test]
    fn rejects_bad_sources() {
        let (_assets, paths) = setup(100);
        assert!(matches!(bake(&paths, &[]), Err(BakeError::Size { width: 100, .. })));

        let (_assets, paths) = setup(129);
        let png = paths.source_dir.join(source_files::HEIGHTMAP);
        image::GrayImage::new(129, 129).save(&png).expect("8-bit png");
        assert!(matches!(bake(&paths, &[]), Err(BakeError::BitDepth { .. })));

        let (_assets, paths) = setup(129);
        std::fs::remove_file(paths.source_dir.join(source_files::LAYOUT)).expect("remove");
        assert!(matches!(bake(&paths, &[]), Err(BakeError::MissingInput { .. })));

        let (_assets, paths) = setup(129);
        std::fs::write(
            paths.source_dir.join(source_files::LAYOUT),
            "(size_m: 128.0, height_min_m: 5.0, height_max_m: 5.0)",
        )
        .expect("layout");
        assert!(matches!(bake(&paths, &[]), Err(BakeError::Layout(_))));

        let assets = tempfile::tempdir().expect("temp dir");
        let empty = BakePaths::new(assets.path(), "Empty").expect("paths");
        assert!(matches!(bake(&empty, &[]), Err(BakeError::MissingInput { .. })));
    }

    #[test]
    fn requested_modifiers_need_their_files() {
        let (_assets, paths) = setup(129);
        let missing = bake(&paths, &[ModifierRequest::Paths]);
        assert!(matches!(missing, Err(BakeError::MissingInput { what: "road flattening", .. })), "{missing:?}");
        let missing = bake(&paths, &[ModifierRequest::Water]);
        assert!(matches!(missing, Err(BakeError::MissingInput { what: "river carving", .. })), "{missing:?}");
        std::fs::write(paths.region_dir.join("water.ron"), "()").expect("water");
        let planned = bake(&paths, &[ModifierRequest::Water]);
        assert!(matches!(planned, Err(BakeError::NotImplemented { .. })), "{planned:?}");
        assert!(resolve_modifiers(&paths.region_dir, &[]).expect("none").is_empty());
    }
}
