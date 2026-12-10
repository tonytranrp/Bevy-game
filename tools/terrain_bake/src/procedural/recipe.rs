//! The procedural recipe (`assets/Regions/<Region>/terrain/source/procedural.ron`): seed, height plan,
//! river / lake / dam skeleton, landmarks, roads, noise and erosion parameters. Every number that shapes
//! the region lives here, so tuning never needs a recompile. Validated before use (typed reasons).

use serde::{Deserialize, Serialize};

use super::geom::P2;
use crate::BakeError;

/// A river control point: position, bed height and channel width (metres).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RiverPoint {
    pub at: P2,
    pub bed_m: f32,
    pub width_m: f32,
    /// Flat floodplain half width beyond the channel edge (0 in a gorge).
    pub floodplain_m: f32,
}

/// The river (upstream first) and its channel shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct River {
    pub points: Vec<RiverPoint>,
    /// Bankfull depth: the floodplain is this far above the bed (m).
    pub depth_m: f32,
    /// Blend band from the floodplain edge to the untouched valley side (m).
    pub blend_m: f32,
    /// How far from the centreline the river shapes the terrain at most (m).
    pub reach_m: f32,
}

/// The reservoir: full supply level and shoreline (closed polygon).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lake {
    pub fsl_m: f32,
    pub shore: Vec<P2>,
    /// Bed depth below the FSL at the deepest part (m).
    pub depth_m: f32,
    /// Distance from the shore where the bed reaches full depth (m).
    pub shelf_m: f32,
    /// Ground just outside the shore is kept at least this high above the FSL (closed shoreline).
    pub freeboard_m: f32,
    /// Steepest bank (deg) from the shore up to `bank_reach_m`: higher ground there is cut down to this slope
    /// (no vertical walls where the basin was carved into the valley floor); faded out over the next
    /// `bank_reach_m`. 90 = off.
    #[serde(default = "default_bank_deg")]
    pub bank_max_deg: f32,
    #[serde(default = "default_bank_reach")]
    pub bank_reach_m: f32,
}

fn default_bank_deg() -> f32 {
    90.0
}

fn default_bank_reach() -> f32 {
    60.0
}

/// The dam (built from terrain until a dam mesh exists): a rock bar across the valley with a flat crest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dam {
    /// Crest axis end points (abutments).
    pub axis: [P2; 2],
    pub crest_m: f32,
    /// Flat crest width (m), centred on the axis.
    pub crest_width_m: f32,
    /// Horizontal run of the downstream (south) face and the upstream (north) face (m).
    pub face_downstream_m: f32,
    pub face_upstream_m: f32,
    /// The bar continues this far past each abutment, blending into the slopes (m).
    pub abutment_m: f32,
}

/// A flat pad (teleport point, terrace) at a fixed height.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pad {
    pub name: String,
    pub at: P2,
    pub height_m: f32,
    /// Half extents of the flat area (a disc when both are equal and `corner_m` is that value).
    pub half_extents: P2,
    pub corner_m: f32,
    /// Blend distance from the flat edge to the untouched terrain (m).
    pub falloff_m: f32,
}

/// A summit (landmark peak or knoll): a rounded cone raising the terrain to `height_m` at `at`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Summit {
    pub name: String,
    pub at: P2,
    pub height_m: f32,
    /// The cone drops `drop_m` from the cap edge to `radius_m`; the blend fades out by `1.5 * radius_m`.
    pub radius_m: f32,
    pub drop_m: f32,
    /// Flat cap radius (m).
    pub cap_m: f32,
}

/// A road or trail: control points (Catmull-Rom), width, grade limit, pinned end heights.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Road {
    pub name: String,
    pub points: Vec<P2>,
    pub width_m: f32,
    pub shoulder_m: f32,
    /// Maximum sustained grade (0.10 = 10 %).
    pub max_grade: f32,
    pub start_m: f32,
    pub end_m: f32,
}

/// The valley cross-section `floor + a * |d|^exponent` on each side of the valley axis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Valley {
    /// The valley axis from the north edge through the lake and the dam to the river (Catmull-Rom).
    pub axis: Vec<P2>,
    /// Floor height along the axis: `(arc length m, height m)` pairs, increasing arc length.
    pub floor: Vec<P2>,
    pub exponent: f32,
    /// `a` on each side as `(z, a)` pairs, increasing z (piecewise linear, clamped at the ends).
    pub west_a: Vec<P2>,
    pub east_a: Vec<P2>,
    /// Walls approach this height softly (`cap * tanh(wall / cap)`) before the mountain layer (m).
    pub wall_cap_m: f32,
}

/// Mountains: ridged noise added where the walls are high, plus the region border envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mountains {
    pub frequency: f32,
    pub octaves: i32,
    pub amplitude_m: f32,
    pub sharpness: f32,
    /// Wall height range over which the mountain mask fades in (m).
    pub mask_m: P2,
    /// Border envelope: at least `border_min_m` within `border_band_m` of the N / E / W edges.
    pub border_min_m: f32,
    pub border_band_m: f32,
    /// x range of the open river outlet on the south edge (no envelope there).
    pub outlet_x: P2,
    pub warp_frequency: f32,
    pub warp_m: f32,
    /// Soft ceiling `(knee, room)`: above the knee heights approach knee + room (keeps peaks in range).
    pub ceiling_m: P2,
}

/// Small-scale noise (masked away from constraints).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Detail {
    pub hills_frequency: f32,
    pub hills_m: f32,
    pub detail_frequency: f32,
    pub detail_m: f32,
    /// Distance from a constraint (river, pad, road, dam, lake shore) where noise reaches full strength (m).
    pub protect_m: f32,
}

/// Droplet hydraulic erosion + thermal talus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Erosion {
    /// Droplets per grid cell (0 = no hydraulic erosion).
    pub droplets_per_cell: f32,
    pub lifetime: u32,
    pub inertia: f32,
    pub capacity: f32,
    pub min_slope: f32,
    pub erode: f32,
    pub deposit: f32,
    pub evaporate: f32,
    pub gravity: f32,
    pub radius: u32,
    /// Heights are divided by this before the droplets run (unit calibration, research note s3).
    pub height_scale_m: f32,
    /// Thermal: talus angle (degrees), iterations, rate.
    pub talus_deg: f32,
    pub thermal_iterations: u32,
    pub thermal_rate: f32,
}

/// The whole recipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    pub version: u32,
    pub seed: i32,
    pub samples: u32,
    pub size_m: f32,
    pub height_min_m: f32,
    pub height_max_m: f32,
    pub valley: Valley,
    pub mountains: Mountains,
    pub detail: Detail,
    pub river: River,
    pub lake: Lake,
    pub dam: Dam,
    pub pads: Vec<Pad>,
    pub summits: Vec<Summit>,
    pub roads: Vec<Road>,
    pub erosion: Erosion,
    /// Steepest slope any route may have (degrees); the walkability check uses it.
    pub route_max_deg: f32,
}

/// Schema version this tool reads.
pub const VERSION: u32 = 1;

impl Recipe {
    /// Parses and validates RON text.
    pub fn from_ron(text: &str) -> Result<Self, BakeError> {
        let recipe: Self = ron::from_str(text).map_err(|error| BakeError::Layout(format!("recipe: {error}")))?;
        recipe.validate()?;
        Ok(recipe)
    }

    /// Every rule a recipe must keep (sizes, monotonic river, lake under the crest, sane widths).
    pub fn validate(&self) -> Result<(), BakeError> {
        let mut problems = Vec::new();
        if self.version != VERSION {
            problems.push(format!("version {} (expected {VERSION})", self.version));
        }
        if self.samples < 129 || !(self.samples - 1).is_multiple_of(crate::CHUNK_CELLS) {
            problems.push(format!("samples {} must be n * 128 + 1", self.samples));
        }
        if !(self.size_m > 0.0 && self.height_max_m > self.height_min_m) {
            problems.push("size / height range".to_owned());
        }
        if self.river.points.len() < 2 {
            problems.push("river needs at least 2 points".to_owned());
        }
        if self.river.points.windows(2).any(|pair| pair[1].bed_m > pair[0].bed_m) {
            problems.push("river bed must not rise downstream".to_owned());
        }
        if self.river.points.iter().any(|point| point.width_m <= 0.0) || self.river.depth_m <= 0.0 {
            problems.push("river widths and depth must be positive".to_owned());
        }
        if self.lake.fsl_m >= self.dam.crest_m {
            problems.push(format!(
                "lake FSL {} must be below the dam crest {} (a reservoir cannot top its dam)",
                self.lake.fsl_m, self.dam.crest_m
            ));
        }
        if self.lake.shore.len() < 3 || self.lake.depth_m <= 0.0 {
            problems.push("lake needs a shore polygon and a positive depth".to_owned());
        }
        let increasing = |pairs: &[P2]| pairs.windows(2).all(|pair| pair[1][0] > pair[0][0]) && !pairs.is_empty();
        if !increasing(&self.valley.west_a) || !increasing(&self.valley.east_a) {
            problems.push("valley west_a / east_a need increasing z".to_owned());
        }
        if self.valley.floor.windows(2).any(|pair| pair[1][0] <= pair[0][0]) || self.valley.axis.len() < 2 {
            problems.push("valley floor arc lengths must increase; axis needs 2+ points".to_owned());
        }
        for pad in &self.pads {
            if pad.half_extents[0] <= 0.0 || pad.half_extents[1] <= 0.0 || pad.falloff_m <= 0.0 {
                problems.push(format!("pad {}: extents and falloff must be positive", pad.name));
            }
        }
        for (i, a) in self.pads.iter().enumerate() {
            for b in self.pads.iter().skip(i + 1) {
                let gap = super::geom::dist(a.at, b.at);
                let reach = a.half_extents[0].max(a.half_extents[1]) + b.half_extents[0].max(b.half_extents[1]);
                if gap < reach && (a.height_m - b.height_m).abs() > 0.01 {
                    problems.push(format!("pads {} and {} overlap at different heights", a.name, b.name));
                }
            }
        }
        for road in &self.roads {
            if road.points.len() < 2 || road.width_m <= 0.0 || !(road.max_grade > 0.0 && road.max_grade < 1.0) {
                problems.push(format!("road {}: 2+ points, positive width, grade in (0, 1)", road.name));
            }
        }
        if !(self.route_max_deg > 0.0 && self.route_max_deg < 90.0) {
            problems.push("route_max_deg".to_owned());
        }
        if problems.is_empty() { Ok(()) } else { Err(BakeError::Layout(format!("recipe: {}", problems.join("; ")))) }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A 257 x 257 m test recipe: river north -> south along x = 0, a lake north of a dam at z = -10.
    pub(crate) fn small_recipe() -> Recipe {
        let river = |z: f32, bed: f32, fp: f32| RiverPoint { at: [0.0, z], bed_m: bed, width_m: 8.0, floodplain_m: fp };
        Recipe {
            version: VERSION,
            seed: 7,
            samples: 257,
            size_m: 256.0,
            height_min_m: 0.0,
            height_max_m: 200.0,
            valley: Valley {
                axis: vec![[0.0, -140.0], [0.0, 140.0]],
                floor: vec![[0.0, 70.0], [120.0, 70.0], [140.0, 55.0], [280.0, 40.0]],
                exponent: 1.8,
                west_a: vec![[-128.0, 0.01], [128.0, 0.01]],
                east_a: vec![[-128.0, 0.01], [128.0, 0.01]],
                wall_cap_m: 100.0,
            },
            mountains: Mountains {
                frequency: 1.0 / 100.0,
                octaves: 3,
                amplitude_m: 20.0,
                sharpness: 1.5,
                mask_m: [30.0, 60.0],
                border_min_m: 90.0,
                border_band_m: 20.0,
                outlet_x: [-20.0, 20.0],
                warp_frequency: 1.0 / 200.0,
                warp_m: 10.0,
                ceiling_m: [150.0, 40.0],
            },
            detail: Detail {
                hills_frequency: 1.0 / 60.0,
                hills_m: 2.0,
                detail_frequency: 1.0 / 10.0,
                detail_m: 0.3,
                protect_m: 15.0,
            },
            river: River {
                points: vec![river(5.0, 55.0, 0.0), river(60.0, 47.0, 10.0), river(140.0, 40.0, 15.0)],
                depth_m: 1.5,
                blend_m: 10.0,
                reach_m: 80.0,
            },
            lake: Lake {
                fsl_m: 82.0,
                shore: vec![[-40.0, -20.0], [40.0, -20.0], [40.0, -50.0], [-40.0, -50.0]],
                depth_m: 12.0,
                shelf_m: 8.0,
                freeboard_m: 1.0,
                bank_max_deg: 35.0,
                bank_reach_m: 20.0,
            },
            dam: Dam {
                axis: [[-40.0, -10.0], [40.0, -10.0]],
                crest_m: 85.0,
                crest_width_m: 8.0,
                face_downstream_m: 12.0,
                face_upstream_m: 10.0,
                abutment_m: 30.0,
            },
            pads: vec![Pad {
                name: "entry".into(),
                at: [30.0, 100.0],
                height_m: 50.0,
                half_extents: [6.0, 6.0],
                corner_m: 6.0,
                falloff_m: 25.0,
            }],
            summits: vec![],
            roads: vec![],
            erosion: Erosion {
                droplets_per_cell: 0.3,
                lifetime: 30,
                inertia: 0.05,
                capacity: 4.0,
                min_slope: 0.01,
                erode: 0.3,
                deposit: 0.3,
                evaporate: 0.02,
                gravity: 4.0,
                radius: 2,
                height_scale_m: 15.0,
                talus_deg: 35.0,
                thermal_iterations: 10,
                thermal_rate: 0.5,
            },
            route_max_deg: 40.0,
        }
    }

    #[test]
    fn small_recipe_is_valid_and_bad_values_are_rejected() {
        small_recipe().validate().unwrap();
        let mut bad = small_recipe();
        bad.lake.fsl_m = 90.0;
        assert!(bad.validate().unwrap_err().to_string().contains("below the dam crest"));
        let mut bad = small_recipe();
        bad.river.points[1].bed_m = 60.0;
        assert!(bad.validate().unwrap_err().to_string().contains("must not rise"));
        let mut bad = small_recipe();
        bad.samples = 200;
        assert!(bad.validate().is_err());
    }
}
