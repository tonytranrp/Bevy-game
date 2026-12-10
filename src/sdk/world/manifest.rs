//! Region manifest schema: `assets/Regions/<Region>/region.ron`, loaded as an asset by the region loading
//! stage (`sdk/assets/loaders/region_manifest.rs` parses and validates it).
//!
//! Coordinates: metres, Bevy axes (x = east, y = up, z = south, so north = -z). A region is a square of
//! `size_m` centred on the origin: x and z in `[-size_m / 2, size_m / 2]`, y in `[height_min_m, height_max_m]`.
//! Yaw: degrees, 0 = facing north (-z), positive turns towards the west (Bevy's counter-clockwise rotation
//! about +y).

use bevy::prelude::*;
use serde::Deserialize;

use super::ids::{NodeId, NodeKindId, RegionId, SiteId, StationId, StationKindId, TeleportPointId, ZoneId};
use super::kinds::{EnergySiteKind, SiteState, WeatherKind};

/// One region's content description.
#[derive(Asset, TypePath, Debug, Clone, PartialEq, Deserialize)]
pub struct RegionManifest {
    /// Schema version (1).
    pub version: u32,
    /// Must equal the catalog entry's id.
    pub id: RegionId,
    /// Side of the square region (m).
    pub size_m: f32,
    /// Lowest terrain height (m).
    pub height_min_m: f32,
    /// Highest terrain height (m).
    pub height_max_m: f32,
    /// The terrain files. Plain data here; `sdk/terrain` reads and builds it.
    pub terrain: TerrainSection,
    /// Named areas (for the map, ambience and spawning budgets).
    #[serde(default)]
    pub zones: Vec<ZoneSpec>,
    /// Teleport pads.
    pub teleport_points: Vec<TeleportPointSpec>,
    /// Energy sites (usually one per region).
    #[serde(default)]
    pub energy_sites: Vec<EnergySiteSpec>,
    /// Gatherable resource nodes.
    #[serde(default)]
    pub resource_nodes: Vec<NodeSpawn>,
    /// Refining stations (the home base lab, field kits).
    #[serde(default)]
    pub stations: Vec<StationSpawn>,
    /// The region's typical weather.
    pub weather: WeatherOdds,
    /// Sky defaults.
    pub sky: SkyDefaults,
    /// Ambience sound placeholders (asset paths, not loaded yet).
    #[serde(default)]
    pub ambience: AmbienceSpec,
}

/// Where the terrain data is. Mirrors the region size and height range (validated equal).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TerrainSection {
    /// 16-bit heightmap relative to `assets/`, e.g. `Regions/TestRegion/terrain/heightmap.r16`.
    pub heightmap: String,
    /// Samples per side (1537 = 1 m per sample over 1536 m).
    pub samples: u32,
    /// Side covered by the heightmap (m).
    pub size_m: f32,
    /// Height of sample value 0 (m).
    pub height_min_m: f32,
    /// Height of the largest sample value (m).
    pub height_max_m: f32,
    /// Build a physics collider for the ground (default true; walking needs it).
    #[serde(default = "yes")]
    pub collider: bool,
    /// LOD hand-over distances (m, increasing); `None` = the terrain tuning's (`assets/config/terrain.ron`).
    #[serde(default)]
    pub lod_distances_m: Option<[f32; 3]>,
    /// The two RGBA splat maps of the 8-layer material (relative to `assets/`, linear, mesh UV space), as
    /// written by `terrain_bake generate-verdant`; `None` = procedural height / slope bands.
    #[serde(default)]
    pub splat_maps: Option<[String; 2]>,
    /// The region's water surfaces (`sdk::water`, relative to `assets/`), e.g.
    /// `Regions/VerdantValley/water.ron`; `None` = no water.
    #[serde(default)]
    pub water: Option<String>,
    /// Grass density mask over the whole terrain (`sdk::foliage`, RGBA: R density, G blade height), e.g.
    /// `Regions/VerdantValley/terrain/grass_density.png`; `None` = no grass.
    #[serde(default)]
    pub grass_density: Option<String>,
}

fn yes() -> bool {
    true
}

/// A named rectangular area.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ZoneSpec {
    pub id: ZoneId,
    /// Printable ASCII.
    pub display_name: String,
    /// Centre `[x, z]` (m).
    pub center: [f32; 2],
    /// Half size `[x, z]` (m). Positive.
    pub half_extents: [f32; 2],
}

/// A teleport pad.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TeleportPointSpec {
    pub id: TeleportPointId,
    /// Printable ASCII.
    pub display_name: String,
    /// Arrival position `[x, y, z]` (m).
    pub position: [f32; 3],
    /// Facing on arrival (degrees, see the module doc).
    #[serde(default)]
    pub yaw_deg: f32,
    /// Unlocked as soon as the region is first entered; otherwise unlocked by stepping on the pad.
    #[serde(default)]
    pub unlocked_by_default: bool,
    /// The zone the pad is in, if any.
    #[serde(default)]
    pub zone: Option<ZoneId>,
}

impl TeleportPointSpec {
    /// The arrival transform.
    pub fn transform(&self) -> Transform {
        Transform::from_translation(Vec3::from_array(self.position))
            .with_rotation(Quat::from_rotation_y(self.yaw_deg.to_radians()))
    }
}

/// An energy site.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct EnergySiteSpec {
    /// Unique in the whole world.
    pub id: SiteId,
    /// Printable ASCII.
    pub display_name: String,
    pub kind: EnergySiteKind,
    /// `[x, y, z]` (m).
    pub position: [f32; 3],
    /// State on a new game (default `Broken`).
    #[serde(default = "broken")]
    pub initial_state: SiteState,
}

fn broken() -> SiteState {
    SiteState::Broken
}

/// One placed resource node.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NodeSpawn {
    pub id: NodeId,
    /// A node kind of `assets/config/recipes.ron`.
    pub kind: NodeKindId,
    /// `[x, y, z]` (m).
    pub position: [f32; 3],
}

/// One placed refining station.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct StationSpawn {
    pub id: StationId,
    /// A station kind of `assets/config/recipes.ron`.
    pub kind: StationKindId,
    /// `[x, y, z]` (m).
    pub position: [f32; 3],
}

/// The region's weather odds and prevailing wind.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct WeatherOdds {
    /// Relative weights; each kind at most once; kinds not listed never happen here.
    pub odds: Vec<(WeatherKind, f32)>,
    /// Direction the wind usually blows FROM (degrees clockwise from north).
    pub prevailing_wind_from_deg: f32,
}

impl WeatherOdds {
    /// The weight of `kind` (0 when not listed).
    pub fn weight(&self, kind: WeatherKind) -> f32 {
        self.odds.iter().find(|(listed, _)| *listed == kind).map_or(0.0, |(_, weight)| *weight)
    }
}

/// Sky defaults.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SkyDefaults {
    /// Latitude for the sun path (degrees, -90..=90, north positive).
    pub latitude_deg: f32,
}

/// Ambience placeholders: asset paths relative to `assets/`, not loaded yet (scene/audio will).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct AmbienceSpec {
    #[serde(default)]
    pub day: Option<String>,
    #[serde(default)]
    pub night: Option<String>,
    #[serde(default)]
    pub rain: Option<String>,
}

impl RegionManifest {
    /// Schema version this build reads.
    pub const VERSION: u32 = 1;

    /// A teleport point by id.
    pub fn point(&self, point: &TeleportPointId) -> Option<&TeleportPointSpec> {
        self.teleport_points.iter().find(|spec| spec.id == *point)
    }

    /// Half the region side (m).
    pub fn half_size(&self) -> f32 {
        self.size_m * 0.5
    }

    /// Whether `[x, y, z]` is inside the region bounds.
    pub fn contains(&self, position: [f32; 3]) -> bool {
        let [x, y, z] = position;
        let half = self.half_size();
        [x, y, z].iter().all(|value| value.is_finite())
            && x.abs() <= half
            && z.abs() <= half
            && (self.height_min_m..=self.height_max_m).contains(&y)
    }
}
