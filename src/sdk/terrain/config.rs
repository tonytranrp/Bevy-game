//! Terrain tuning from `assets/config/terrain.ron`, embedded at compile time.
//!
//! Parsed and validated while the app is built by the shared loader (`sdk::assets::embedded`).
//! A valid file is inserted as [`TerrainTuning`]; an invalid one logs an error, inserts
//! [`TerrainTuningErrorResource`] and [`TerrainTuning::fallback`], never a panic.

use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::assets::embedded::{EmbeddedConfig, install_config, parse_ron};

use crate::utils::math::heightfield::lod_stride;

const TUNING_RON: &str = include_str!("../../../assets/config/terrain.ron");

/// Number of LOD levels per chunk.
pub const LOD_COUNT: usize = 4;
/// Most material layers (2 RGBA splat maps).
pub const MAX_LAYERS: usize = 8;

/// One material layer: colour and rules for the procedural fallback, tiling for textures.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LayerTuning {
    /// Name for tools and logs.
    pub name: String,
    /// Base colour (sRGB 0..1) used when there is no albedo texture array.
    pub color: [f32; 3],
    /// Perceptual roughness (0.04..1) without an ORM array.
    pub roughness: f32,
    /// Texture tile size in metres.
    pub tile_m: f32,
    /// Height range (m, terrain-local) where the layer appears (procedural weighting).
    pub height_m: (f32, f32),
    /// Slope range (degrees) where the layer appears (procedural weighting).
    pub slope_deg: (f32, f32),
    /// Fade width of the height range (m).
    pub height_soft_m: f32,
    /// Fade width of the slope range (degrees).
    pub slope_soft_deg: f32,
}

/// Splat material tuning.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MaterialTuning {
    /// Slope range (degrees) over which projection blends from top-down to triplanar.
    pub triplanar_slope_deg: (f32, f32),
    /// Height-blend depth (0 = off, linear weights; small = sharp height-driven borders).
    pub height_blend_depth: f32,
    /// Large-scale brightness variation (0..1).
    pub macro_variation: f32,
    /// Noise scales (m) of the variation.
    pub macro_scale_m: f32,
    pub micro_scale_m: f32,
    /// 1..=8 layers in splat order.
    pub layers: Vec<LayerTuning>,
}

/// All terrain tuning (one file, embedded at compile time).
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct TerrainTuning {
    /// Schema version (1).
    pub version: u32,
    /// Cells per chunk side.
    pub chunk_cells: u32,
    /// Vertices per chunk side for each LOD (decreasing, each dividing the chunk).
    pub lod_vertices: [u32; LOD_COUNT],
    /// Hand-over distances LOD 0->1, 1->2, 2->3 (m, increasing).
    pub lod_distances_m: [f32; LOD_COUNT - 1],
    /// Crossfade width at each hand-over (m).
    pub crossfade_margin_m: f32,
    /// Base skirt depth below chunk edges (m).
    pub skirt_depth_m: f32,
    /// Bytes of finished meshes added per frame (at least one mesh per frame).
    pub upload_budget_bytes_per_frame: u32,
    /// Mesh tasks in flight per terrain (1..=64).
    pub max_tasks_in_flight: u32,
    /// Per-chunk hand-over distances from each LOD's measured geometric error (`None` = the fixed
    /// `lod_distances_m` for every chunk).
    #[serde(default)]
    pub screen_error: Option<ScreenErrorTuning>,
    /// Sun shadows from a coarse copy of each chunk on a shadow-only render layer instead of the visible LODs
    /// (`None` = the visible LODs cast).
    #[serde(default)]
    pub shadow_proxy: Option<ShadowProxyTuning>,
    /// Splat material.
    pub material: MaterialTuning,
}

/// Terrain shadow casters: chunk LOD `lod` (index into `lod_vertices`), lowered by its own worst error so it
/// never shadows the visible surface it stands for, drawn only into shadow maps (render layer `layer`, which
/// directional lights get added; cameras stay on layer 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct ShadowProxyTuning {
    pub lod: u8,
    pub layer: u8,
}

/// Screen-space error target: a LOD may show once its geometric error projects to at most `max_error_px`
/// on a `screen_height_px` tall screen with a `vfov_deg` vertical field of view.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct ScreenErrorTuning {
    pub max_error_px: f32,
    pub screen_height_px: f32,
    pub vfov_deg: f32,
    /// No hand-over closer than this (m from the chunk centre; keep LOD 0 on the chunk under the camera).
    pub min_distance_m: f32,
    /// Which error of a chunk's samples counts: 1 = the largest, 0.95 = the 95th percentile (ignores the
    /// sharpest 5 %: road cuts, erosion channels). 0.5..=1.
    #[serde(default = "one")]
    pub error_quantile: f32,
}

fn one() -> f32 {
    1.0
}

impl ScreenErrorTuning {
    /// Metres of geometric error that project to one pixel at one metre.
    pub fn pixel_m_per_m(&self) -> f32 {
        2.0 * (self.vfov_deg.to_radians() * 0.5).tan() / self.screen_height_px
    }

    /// Pure: the camera distance (m) from which an error of `error_m` is at most `max_error_px`.
    pub fn distance_for_error(&self, error_m: f32) -> f32 {
        error_m / (self.pixel_m_per_m() * self.max_error_px)
    }
}

/// Why the terrain tuning was rejected.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TerrainTuningError {
    /// The RON text does not match the schema.
    #[error("cannot parse terrain tuning: {0}")]
    Parse(String),
    /// Only version 1 exists.
    #[error("unsupported terrain tuning version {0}")]
    Version(u32),
    /// A number is NaN, infinite or out of its range.
    #[error("invalid value in terrain tuning: {0}")]
    BadValue(String),
    /// LOD vertex counts do not divide the chunk or do not decrease.
    #[error("lod_vertices {0:?} must decrease and each (n - 1) must divide chunk_cells")]
    Lods([u32; LOD_COUNT]),
    /// Wrong number of layers.
    #[error("terrain material needs 1..={MAX_LAYERS} layers, found {0}")]
    LayerCount(usize),
}

/// Present (next to the fallback tuning) when the embedded file is invalid.
#[derive(Resource, Debug, Clone)]
pub struct TerrainTuningErrorResource(
    #[expect(dead_code, reason = "read by the debug inspector and tests; the error is also logged")]
    pub  TerrainTuningError,
);

fn bad(what: impl Into<String>) -> TerrainTuningError {
    TerrainTuningError::BadValue(what.into())
}

fn finite_positive(value: f32) -> bool {
    value.is_finite() && value > 0.0
}

impl TerrainTuning {
    /// Parses and validates a tuning file.
    pub fn parse(text: &str) -> Result<Self, TerrainTuningError> {
        let tuning: Self = parse_ron(text).map_err(TerrainTuningError::Parse)?;
        tuning.validate()?;
        Ok(tuning)
    }

    /// The text compiled into the binary.
    #[cfg(test)]
    pub fn embedded_text() -> &'static str {
        TUNING_RON
    }

    /// LOD sample strides (e.g. 1, 2, 4, 8). Valid tuning only (validation checks them);
    /// an invalid count maps to stride 1.
    pub fn lod_strides(&self) -> [u32; LOD_COUNT] {
        self.lod_vertices.map(|vertices| lod_stride(self.chunk_cells, vertices).unwrap_or(1))
    }

    /// Checks every rule. Pure.
    pub fn validate(&self) -> Result<(), TerrainTuningError> {
        if self.version != 1 {
            return Err(TerrainTuningError::Version(self.version));
        }
        if self.chunk_cells == 0 || self.chunk_cells > 1024 {
            return Err(bad("chunk_cells must be 1..=1024"));
        }
        let strides: Vec<Option<u32>> = self.lod_vertices.iter().map(|&v| lod_stride(self.chunk_cells, v)).collect();
        let increasing = strides.windows(2).all(|pair| matches!(pair, [Some(a), Some(b)] if b > a));
        if strides.iter().any(Option::is_none) || !increasing {
            return Err(TerrainTuningError::Lods(self.lod_vertices));
        }
        if !(self.crossfade_margin_m.is_finite() && self.crossfade_margin_m >= 0.0) {
            return Err(bad("crossfade_margin_m"));
        }
        let mut previous = 0.0;
        for distance in self.lod_distances_m {
            if !(distance.is_finite() && distance > previous + self.crossfade_margin_m) {
                return Err(bad("lod_distances_m must increase by more than the crossfade margin"));
            }
            previous = distance;
        }
        if !(self.skirt_depth_m.is_finite() && self.skirt_depth_m >= 0.0) {
            return Err(bad("skirt_depth_m"));
        }
        if self.upload_budget_bytes_per_frame == 0 {
            return Err(bad("upload_budget_bytes_per_frame must be positive"));
        }
        if !(1..=64).contains(&self.max_tasks_in_flight) {
            return Err(bad("max_tasks_in_flight must be 1..=64"));
        }
        if let Some(sse) = self.screen_error {
            let ok = sse.max_error_px > 0.0
                && sse.screen_height_px >= 1.0
                && (1.0..=170.0).contains(&sse.vfov_deg)
                && sse.min_distance_m.is_finite()
                && sse.min_distance_m >= 0.0
                && (0.5..=1.0).contains(&sse.error_quantile);
            if !ok {
                return Err(bad(
                    "screen_error: max_error_px > 0, screen_height_px >= 1, vfov_deg 1..=170, min_distance_m >= 0,                      error_quantile 0.5..=1",
                ));
            }
        }
        if let Some(proxy) = self.shadow_proxy
            && (usize::from(proxy.lod) >= LOD_COUNT || proxy.layer == 0)
        {
            return Err(bad("shadow_proxy: lod must name a LOD (0..=3) and layer must not be 0 (the cameras' layer)"));
        }
        self.material.validate()
    }

    /// Safe tuning used when the file is invalid (same chunking and LODs, one grey layer).
    /// Passes [`Self::validate`].
    pub fn fallback() -> Self {
        Self {
            version: 1,
            chunk_cells: 128,
            lod_vertices: [129, 65, 33, 17],
            lod_distances_m: [240.0, 480.0, 900.0],
            crossfade_margin_m: 24.0,
            skirt_depth_m: 2.0,
            upload_budget_bytes_per_frame: 4 * 1024 * 1024,
            max_tasks_in_flight: 4,
            screen_error: None,
            shadow_proxy: None,
            material: MaterialTuning {
                triplanar_slope_deg: (32.0, 48.0),
                height_blend_depth: 0.0,
                macro_variation: 0.1,
                macro_scale_m: 50.0,
                micro_scale_m: 4.0,
                layers: vec![LayerTuning {
                    name: "fallback".to_owned(),
                    color: [0.4, 0.4, 0.38],
                    roughness: 0.9,
                    tile_m: 4.0,
                    height_m: (-10_000.0, 10_000.0),
                    slope_deg: (0.0, 90.0),
                    height_soft_m: 1.0,
                    slope_soft_deg: 1.0,
                }],
            },
        }
    }
}

impl MaterialTuning {
    fn validate(&self) -> Result<(), TerrainTuningError> {
        let (start, end) = self.triplanar_slope_deg;
        if !(start.is_finite() && end.is_finite() && (0.0..=90.0).contains(&start) && end > start && end <= 90.0) {
            return Err(bad("triplanar_slope_deg must be an increasing range inside 0..=90"));
        }
        if !(self.height_blend_depth.is_finite() && (0.0..=4.0).contains(&self.height_blend_depth)) {
            return Err(bad("height_blend_depth must be 0..=4"));
        }
        if !(self.macro_variation.is_finite() && (0.0..=1.0).contains(&self.macro_variation)) {
            return Err(bad("macro_variation must be 0..=1"));
        }
        if !(finite_positive(self.macro_scale_m) && finite_positive(self.micro_scale_m)) {
            return Err(bad("noise scales must be positive"));
        }
        validate_layers(&self.layers)
    }
}

/// Checks a layer list (1..=8 layers, each in range). Pure; also used for descriptor overrides.
pub fn validate_layers(layers: &[LayerTuning]) -> Result<(), TerrainTuningError> {
    if layers.is_empty() || layers.len() > MAX_LAYERS {
        return Err(TerrainTuningError::LayerCount(layers.len()));
    }
    for layer in layers {
        let name = &layer.name;
        if name.is_empty() {
            return Err(bad("layer name is empty"));
        }
        if !layer.color.iter().all(|c| c.is_finite() && (0.0..=1.0).contains(c)) {
            return Err(bad(format!("layer {name}: color must be 0..=1")));
        }
        if !(layer.roughness.is_finite() && (0.04..=1.0).contains(&layer.roughness)) {
            return Err(bad(format!("layer {name}: roughness must be 0.04..=1")));
        }
        if !finite_positive(layer.tile_m) {
            return Err(bad(format!("layer {name}: tile_m must be positive")));
        }
        let (low, high) = layer.height_m;
        if !(low.is_finite() && high.is_finite() && high > low) {
            return Err(bad(format!("layer {name}: height_m must increase")));
        }
        let (low, high) = layer.slope_deg;
        if !(low.is_finite() && high.is_finite() && high > low && low >= 0.0 && high <= 90.0) {
            return Err(bad(format!("layer {name}: slope_deg must be an increasing range inside 0..=90")));
        }
        if !(finite_positive(layer.height_soft_m) && finite_positive(layer.slope_soft_deg)) {
            return Err(bad(format!("layer {name}: fade widths must be positive")));
        }
    }
    Ok(())
}

/// Inserts [`TerrainTuning`] (valid file or fallback) and, on error, [`TerrainTuningErrorResource`].
pub fn plugin(app: &mut App) {
    install_config::<TerrainTuning>(app);
}

impl EmbeddedConfig for TerrainTuning {
    const CONFIG_NAME: &'static str = "terrain tuning";
    type Error = TerrainTuningError;
    type ErrorResource = TerrainTuningErrorResource;

    fn config_text() -> &'static str {
        TUNING_RON
    }

    fn parse_config(text: &str) -> Result<Self, TerrainTuningError> {
        Self::parse(text)
    }

    fn config_fallback() -> Option<Self> {
        Some(Self::fallback())
    }

    fn error_resource(error: TerrainTuningError) -> TerrainTuningErrorResource {
        TerrainTuningErrorResource(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::assets::embedded::testing::{
        assert_broken_text_installs_error_and_fallback, assert_embedded_is_valid,
    };

    #[test]
    fn shared_loader_installs_the_file_or_error_and_fallback() {
        assert_eq!(assert_embedded_is_valid::<TerrainTuning>().version, 1);
        let message = assert_broken_text_installs_error_and_fallback::<TerrainTuning>();
        assert!(message.starts_with("cannot parse terrain tuning"), "{message}");
        let mut app = App::new();
        crate::sdk::assets::embedded::install_config_from_text::<TerrainTuning>(&mut app, "(");
        assert_eq!(
            app.world().get_resource::<TerrainTuning>(),
            Some(&TerrainTuning::fallback()),
            "the fallback is the built-in one"
        );
    }

    fn embedded() -> TerrainTuning {
        TerrainTuning::parse(TerrainTuning::embedded_text()).expect("embedded terrain.ron is valid")
    }

    #[test]
    fn embedded_and_fallback_are_valid() {
        let tuning = embedded();
        assert_eq!(tuning.lod_strides(), [1, 2, 4, 8]);
        assert_eq!(tuning.material.layers.len(), 8);
        TerrainTuning::fallback().validate().expect("fallback valid");
    }

    #[test]
    fn rejects_bad_values() {
        assert!(matches!(TerrainTuning::parse("("), Err(TerrainTuningError::Parse(_))));
        let mut t = embedded();
        t.version = 2;
        assert_eq!(t.validate(), Err(TerrainTuningError::Version(2)));

        let mut t = embedded();
        t.lod_vertices = [129, 65, 65, 17];
        assert!(matches!(t.validate(), Err(TerrainTuningError::Lods(_))));
        t.lod_vertices = [129, 64, 33, 17];
        assert!(matches!(t.validate(), Err(TerrainTuningError::Lods(_))));

        let cases: Vec<fn(&mut TerrainTuning)> = vec![
            |t| t.chunk_cells = 0,
            |t| t.lod_distances_m = [240.0, 240.0, 900.0],
            |t| {
                t.crossfade_margin_m = 24.0;
                t.lod_distances_m = [240.0, 250.0, 900.0];
            },
            |t| t.lod_distances_m[2] = f32::NAN,
            |t| t.crossfade_margin_m = -1.0,
            |t| t.skirt_depth_m = f32::INFINITY,
            |t| t.upload_budget_bytes_per_frame = 0,
            |t| t.max_tasks_in_flight = 0,
            |t| t.max_tasks_in_flight = 65,
            |t| t.material.triplanar_slope_deg = (50.0, 40.0),
            |t| t.material.height_blend_depth = -0.1,
            |t| t.material.macro_variation = 1.5,
            |t| t.material.micro_scale_m = 0.0,
            |t| t.material.layers[0].color[1] = 1.2,
            |t| t.material.layers[0].roughness = 0.0,
            |t| t.material.layers[0].tile_m = -1.0,
            |t| t.material.layers[0].height_m = (10.0, 10.0),
            |t| t.material.layers[0].slope_deg = (0.0, 95.0),
            |t| t.material.layers[0].slope_soft_deg = 0.0,
            |t| t.material.layers[0].name.clear(),
        ];
        for (index, case) in cases.into_iter().enumerate() {
            let mut t = embedded();
            case(&mut t);
            assert!(matches!(t.validate(), Err(TerrainTuningError::BadValue(_))), "case {index}");
        }

        let mut t = embedded();
        t.material.layers.clear();
        assert_eq!(t.validate(), Err(TerrainTuningError::LayerCount(0)));
        let mut t = embedded();
        let extra = t.material.layers[0].clone();
        t.material.layers.push(extra);
        assert_eq!(t.validate(), Err(TerrainTuningError::LayerCount(9)));
    }
}
