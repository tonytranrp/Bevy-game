//! What game code spawns to get a terrain, and the status components it can read back.
//!
//! ```ignore
//! let heightmap: Handle<Heightmap> = asset_server.load("Regions/TestRegion/terrain/heightmap.r16");
//! commands.spawn((Name::new("Terrain"), TerrainDesc::new(heightmap), Transform::from_xyz(0.0, 0.0, 0.0)));
//! ```
//!
//! The build then runs by itself: [`TerrainBuildProgress`] counts meshes, [`TerrainReady`] is
//! inserted when every LOD mesh is on its chunk and the collider is in place, and
//! [`TerrainFailed`] carries the reason when the heightmap or the descriptor is unusable.
//! The root's scale must stay 1 (the collider and the queries assume metres); translation
//! and a yaw rotation are fine.

use std::sync::Arc;

use bevy::prelude::*;

use super::config::{LOD_COUNT, LayerTuning};
use super::heightmap::Heightmap;
use super::holes::HoleMask;
use super::material::TerrainTextures;
use crate::utils::math::cast::u32_to_f32;

/// Marks a terrain's root entity.
#[derive(Component, Debug, Default, Clone, Copy)]
#[require(Transform, Visibility)]
pub struct TerrainRoot;

/// The self-contained description of a terrain (insert it on a new entity to spawn one).
#[derive(Component, Debug, Clone)]
#[require(TerrainRoot)]
pub struct TerrainDesc {
    /// The height grid (`.r16` via the asset server, or `Assets::add`).
    pub heightmap: Handle<Heightmap>,
    /// Side length override (m); `None` = the heightmap's own size.
    pub size_m: Option<f32>,
    /// Material layers; `None` = the tuning's layers (`assets/config/terrain.ron`).
    pub layers: Option<Vec<LayerTuning>>,
    /// Splat maps and texture arrays (all optional).
    pub textures: TerrainTextures,
    /// Cells without terrain (must match the grid: `samples - 1` cells per side).
    pub holes: Option<Arc<HoleMask>>,
    /// Build a Rapier heightfield on the root.
    pub collider: bool,
    /// LOD hand-over distances override (m); `None` = the tuning's.
    pub lod_distances_m: Option<[f32; LOD_COUNT - 1]>,
}

#[expect(
    dead_code,
    reason = "terrain toolkit API (CLAUDE.md, Terrain and sky): for region loading, foliage and gameplay"
)]
impl TerrainDesc {
    /// A terrain from `heightmap` with the tuning's layers, no textures, no holes, a collider.
    pub fn new(heightmap: Handle<Heightmap>) -> Self {
        Self {
            heightmap,
            size_m: None,
            layers: None,
            textures: TerrainTextures::default(),
            holes: None,
            collider: true,
            lod_distances_m: None,
        }
    }

    /// Same, with a hole mask.
    pub fn with_holes(mut self, holes: HoleMask) -> Self {
        self.holes = Some(Arc::new(holes));
        self
    }

    /// Same, with these material textures.
    pub fn with_textures(mut self, textures: TerrainTextures) -> Self {
        self.textures = textures;
        self
    }

    /// Same, with these layers (1..=8).
    pub fn with_layers(mut self, layers: Vec<LayerTuning>) -> Self {
        self.layers = Some(layers);
        self
    }

    /// Same, without a collider.
    pub fn without_collider(mut self) -> Self {
        self.collider = false;
        self
    }
}

/// Build progress of a terrain (for loading screens).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TerrainBuildProgress {
    /// LOD meshes to build (chunks x 4).
    pub meshes_total: u32,
    /// LOD meshes added to their chunks.
    pub meshes_ready: u32,
    /// Collider inserted (or not requested).
    pub collider_ready: bool,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "terrain toolkit API (CLAUDE.md, Terrain and sky): for region loading, foliage and gameplay"
    )
)]
impl TerrainBuildProgress {
    /// 0..1 (the collider counts as one mesh).
    pub fn fraction(&self) -> f32 {
        let total = self.meshes_total + 1;
        let done = self.meshes_ready + u32::from(self.collider_ready);
        (u32_to_f32(done) / u32_to_f32(total)).clamp(0.0, 1.0)
    }

    /// Everything built.
    pub fn is_complete(&self) -> bool {
        self.meshes_ready >= self.meshes_total && self.collider_ready
    }
}

/// Inserted on the root when every mesh and the collider are in place.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct TerrainReady;

/// Inserted on the root when the terrain cannot be built (the reason).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct TerrainFailed(pub String);
