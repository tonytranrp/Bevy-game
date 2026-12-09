//! [`TerrainQuery`]: ground height, normal and coverage at a world XZ position.
//!
//! Answers come from [`TerrainData`] (present from the moment a build starts, before the
//! meshes are uploaded). Heights are on the triangulated surface, i.e. the LOD 0 mesh and
//! the Rapier collider: tests hold all three within 1 mm (f32 rounding only). Coarser LODs
//! seen from far away differ by up to their own interpolation error, which is what the
//! skirts cover. Normals are the smooth shading normals of the mesh. Hole cells report no
//! ground. Roots may be translated and yaw-rotated; their scale must be 1.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::build::TerrainData;
use super::desc::TerrainRoot;
use crate::utils::math::cast::f32_to_u32_saturating;

/// One terrain's answer at a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerrainSample {
    /// The terrain root.
    pub terrain: Entity,
    /// World-space point on the surface.
    pub position: Vec3,
    /// World-space unit normal.
    pub normal: Vec3,
}

/// Pure: samples one terrain (`data` placed by `transform`) at `world_xz`.
pub fn sample_terrain(
    terrain: Entity,
    data: &TerrainData,
    transform: &GlobalTransform,
    world_xz: Vec2,
) -> Option<TerrainSample> {
    let affine = transform.affine();
    let local = affine.inverse().transform_point3(Vec3::new(world_xz.x, 0.0, world_xz.y));
    let local_xz = local.xz();
    let height = data.map.height_at_local(local_xz)?;
    if let Some(holes) = &data.holes {
        let s = data.map.local_to_sample(local_xz);
        let last = data.map.samples().saturating_sub(2);
        let (col, row) = (f32_to_u32_saturating(s.x.max(0.0)).min(last), f32_to_u32_saturating(s.y.max(0.0)).min(last));
        if holes.is_hole(col, row) {
            return None;
        }
    }
    let normal = data.map.normal_at_local(local_xz)?;
    Some(TerrainSample {
        terrain,
        position: affine.transform_point3(Vec3::new(local_xz.x, height, local_xz.y)),
        normal: affine.transform_vector3(normal).normalize_or(Vec3::Y),
    })
}

/// Read-only access to every terrain's surface.
#[derive(SystemParam)]
pub struct TerrainQuery<'w, 's> {
    terrains: Query<'w, 's, (Entity, &'static TerrainData, &'static GlobalTransform), With<TerrainRoot>>,
}

#[expect(
    dead_code,
    reason = "terrain toolkit API (CLAUDE.md, Terrain and sky): for region loading, foliage and gameplay"
)]
impl TerrainQuery<'_, '_> {
    /// The highest terrain surface under `world_xz`, if any.
    pub fn sample(&self, world_xz: Vec2) -> Option<TerrainSample> {
        self.terrains
            .iter()
            .filter_map(|(entity, data, transform)| sample_terrain(entity, data, transform, world_xz))
            .max_by(|a, b| a.position.y.total_cmp(&b.position.y))
    }

    /// Ground height (world Y) at `world_xz`; `None` off every terrain or over a hole.
    pub fn height_at(&self, world_xz: Vec2) -> Option<f32> {
        self.sample(world_xz).map(|sample| sample.position.y)
    }

    /// Ground normal (world space) at `world_xz`.
    pub fn normal_at(&self, world_xz: Vec2) -> Option<Vec3> {
        self.sample(world_xz).map(|sample| sample.normal)
    }

    /// True if `world_xz` is over some terrain's ground (not over a hole).
    pub fn is_inside(&self, world_xz: Vec2) -> bool {
        self.sample(world_xz).is_some()
    }
}
