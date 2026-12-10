//! Chunk mesh building (pure, runs on the async compute pool) and the job scheduling helpers.
//!
//! A LOD with stride `s` samples every `s`-th height of its chunk. Positions are relative to
//! the chunk origin ([`super::chunk::chunk_origin`]); normals are the full-resolution smooth
//! normals of each sample (identical on both sides of a seam, at every LOD); UVs are
//! terrain-global (0..1 over the whole grid, for splat maps). Triangles use the shared cell
//! split (see `utils::math::heightfield`), so LOD 0 equals the collider surface.
//!
//! Skirts: every chunk edge gets a vertical strip hanging below it, facing outwards. Its depth
//! is `skirt_depth_m` plus the edge's worst interpolation error over all LOD strides, which
//! is the same number for the two chunks sharing the edge; any crack between neighbouring
//! LODs is therefore covered by one of the two skirts.

use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, MeshAccessError, PrimitiveTopology};
use bevy::prelude::*;

use super::config::LOD_COUNT;
use super::heightmap::Heightmap;
use super::holes::HoleMask;
use crate::utils::math::cast::u32_to_f32;
use crate::utils::math::heightfield::{ChunkLayout, edge_interpolation_error};

/// Everything a chunk build reads (shared by all jobs of one terrain).
#[derive(Debug, Clone)]
pub struct ChunkBuildInput {
    pub map: Heightmap,
    pub holes: Option<Arc<HoleMask>>,
    pub layout: ChunkLayout,
    /// Sample stride of each LOD (e.g. 1, 2, 4, 8).
    pub strides: [u32; LOD_COUNT],
    /// Base skirt depth (m), added to each edge's worst LOD error.
    pub skirt_base_m: f32,
}

/// One chunk edge, in the order the skirts are built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// Row 0 of the chunk (outward -Z).
    NegZ,
    /// Last column (outward +X).
    PosX,
    /// Last row (outward +Z).
    PosZ,
    /// Column 0 (outward -X).
    NegX,
}

impl Edge {
    /// All edges.
    pub const ALL: [Self; 4] = [Self::NegZ, Self::PosX, Self::PosZ, Self::NegX];
}

/// Built geometry of one chunk LOD (before it becomes a Bevy `Mesh`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChunkMeshData {
    /// Relative to the chunk origin.
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Terrain-global UVs.
    pub uvs: Vec<[f32; 2]>,
    /// Triangle list, counter-clockwise seen from outside.
    pub indices: Vec<u32>,
    /// Vertices of the surface grid (the skirt vertices follow).
    pub surface_vertices: u32,
    /// Vertices per side of the surface grid.
    pub vertices_per_side: u32,
    /// Skirt depth of each edge, in [`Edge::ALL`] order.
    pub skirt_depths: [f32; 4],
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "terrain toolkit API (CLAUDE.md, Terrain and sky): for region loading, foliage and gameplay"
    )
)]
impl ChunkMeshData {
    /// Bytes this mesh uploads (vertex attributes + indices).
    pub fn byte_len(&self) -> usize {
        let index_size = if self.has_small_indices() { 2 } else { 4 };
        self.positions.len() * (12 + 12 + 8) + self.indices.len() * index_size
    }

    /// Number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// True when every vertex index fits in 16 bits (at most `u16::MAX` vertices).
    fn has_small_indices(&self) -> bool {
        u16::try_from(self.positions.len()).is_ok()
    }

    /// Converts into a GPU-only (`RENDER_WORLD`) Bevy mesh; 16-bit indices when they fit.
    pub fn into_mesh(self) -> Result<Mesh, MeshAccessError> {
        // An index past the vertex count cannot happen; if one ever did, 32-bit indices keep
        // it instead of truncating it.
        let small = self
            .has_small_indices()
            .then(|| self.indices.iter().map(|&i| u16::try_from(i)).collect::<Result<Vec<u16>, _>>());
        let indices = match small {
            Some(Ok(small)) => Indices::U16(small),
            _ => Indices::U32(self.indices),
        };
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
        mesh.try_insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)?;
        mesh.try_insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)?;
        mesh.try_insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)?;
        mesh.try_insert_indices(indices)?;
        Ok(mesh)
    }
}

/// Full-resolution heights along `edge` of chunk `coord`, in increasing X or Z.
fn edge_heights(input: &ChunkBuildInput, coord: UVec2, edge: Edge) -> Vec<f32> {
    let cells = input.layout.chunk_cells;
    let (c0, r0) = input.layout.chunk_first_sample(coord.x, coord.y);
    (0..=cells)
        .map(|k| match edge {
            Edge::NegZ => input.map.sample(c0 + k, r0),
            Edge::PosZ => input.map.sample(c0 + k, r0 + cells),
            Edge::NegX => input.map.sample(c0, r0 + k),
            Edge::PosX => input.map.sample(c0 + cells, r0 + k),
        })
        .collect()
}

/// Skirt depth of one edge: base + worst crack any LOD pairing can open along it.
pub fn edge_skirt_depth(input: &ChunkBuildInput, coord: UVec2, edge: Edge) -> f32 {
    input.skirt_base_m.max(0.0) + edge_interpolation_error(&edge_heights(input, coord, edge), &input.strides)
}

/// True if the coarse cell `(i, j)` (stride `stride`) covers a hole cell.
fn coarse_cell_removed(input: &ChunkBuildInput, coord: UVec2, stride: u32, i: u32, j: u32) -> bool {
    let Some(holes) = &input.holes else {
        return false;
    };
    let (c0, r0) = input.layout.chunk_first_sample(coord.x, coord.y);
    let (col, row) = (c0 + i * stride, r0 + j * stride);
    holes.any_in(col..col + stride, row..row + stride)
}

/// Builds the mesh of chunk `coord` at sample `stride`, relative to `origin`
/// (terrain-local). Pure and deterministic.
pub fn build_chunk_mesh(input: &ChunkBuildInput, coord: UVec2, stride: u32, origin: Vec3) -> ChunkMeshData {
    let stride = stride.max(1);
    let cells = input.layout.chunk_cells;
    let n = cells / stride + 1;
    let (c0, r0) = input.layout.chunk_first_sample(coord.x, coord.y);
    let last_sample = u32_to_f32((input.map.samples() - 1).max(1));
    let surface = (n * n) as usize;

    let mut data = ChunkMeshData {
        positions: Vec::with_capacity(surface + 4 * n as usize),
        normals: Vec::with_capacity(surface + 4 * n as usize),
        uvs: Vec::with_capacity(surface + 4 * n as usize),
        indices: Vec::with_capacity(((n - 1) * (n - 1) * 6 + 4 * (n - 1) * 6) as usize),
        surface_vertices: n * n,
        vertices_per_side: n,
        skirt_depths: [0.0; 4],
    };

    // Surface grid: vertex (i, j) = sample (c0 + i * stride, r0 + j * stride).
    for j in 0..n {
        for i in 0..n {
            let (col, row) = (c0 + i * stride, r0 + j * stride);
            let xz = input.map.sample_position(col, row);
            let h = input.map.sample(col, row);
            data.positions.push([xz.x - origin.x, h - origin.y, xz.y - origin.z]);
            data.normals.push(input.map.sample_normal(col, row).to_array());
            data.uvs.push([u32_to_f32(col) / last_sample, u32_to_f32(row) / last_sample]);
        }
    }
    let index = |i: u32, j: u32| j * n + i;
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            if coarse_cell_removed(input, coord, stride, i, j) {
                continue;
            }
            let (v00, v10, v01, v11) = (index(i, j), index(i + 1, j), index(i, j + 1), index(i + 1, j + 1));
            // Triangle A (c, r) (c, r+1) (c+1, r); triangle B (c, r+1) (c+1, r+1) (c+1, r).
            data.indices.extend_from_slice(&[v00, v01, v10, v01, v11, v10]);
        }
    }

    // Skirts, one strip per edge, walked so (a, b, a_low) faces outwards.
    data.skirt_depths = Edge::ALL.map(|edge| edge_skirt_depth(input, coord, edge));
    for (edge, depth) in Edge::ALL.into_iter().zip(data.skirt_depths) {
        // (surface vertex, adjacent cell) along the edge, in walking order.
        let walk: Vec<(u32, Option<(u32, u32)>)> = (0..n)
            .map(|k| {
                let cell = |i: u32, j: u32| (k + 1 < n).then_some((i, j));
                match edge {
                    Edge::NegZ => (index(k, 0), cell(k, 0)),
                    Edge::PosX => (index(n - 1, k), cell(n - 2, k)),
                    Edge::PosZ => (index(n - 1 - k, n - 1), (k + 1 < n).then(|| (n - 2 - k, n - 2))),
                    Edge::NegX => (index(0, n - 1 - k), (k + 1 < n).then(|| (0, n - 2 - k))),
                }
            })
            .collect();
        // The surface vertices each skirt vertex copies (every `top` is a surface vertex).
        let tops: Vec<([f32; 3], [f32; 3], [f32; 2])> = walk
            .iter()
            .filter_map(|&(top, _)| {
                let top = top as usize;
                Some((*data.positions.get(top)?, *data.normals.get(top)?, *data.uvs.get(top)?))
            })
            .collect();
        let Ok(first_low) = u32::try_from(data.positions.len()) else { break };
        if tops.len() != walk.len() {
            continue;
        }
        for ([x, y, z], normal, uv) in tops {
            data.positions.push([x, y - depth, z]);
            data.normals.push(normal);
            data.uvs.push(uv);
        }
        for (k, &[(a, cell), (b, _)]) in (0u32..).zip(walk.array_windows()) {
            if let Some((i, j)) = cell
                && coarse_cell_removed(input, coord, stride, i, j)
            {
                continue;
            }
            let (a_low, b_low) = (first_low + k, first_low + k + 1);
            data.indices.extend_from_slice(&[a, b, a_low, b, b_low, a_low]);
        }
    }
    data
}

/// A mesh job: one LOD of one chunk.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChunkJob {
    /// The chunk entity the LOD mesh is parented to.
    pub chunk: Entity,
    pub coord: UVec2,
    pub lod: u8,
    pub stride: u32,
    /// Chunk origin, terrain-local.
    pub origin: Vec3,
    /// A shadow proxy (shadow-only copy lowered by its error), not a visible LOD.
    pub shadow: bool,
}

/// Pure: a shadow proxy of chunk `coord` at `stride`: the LOD mesh lowered by that LOD's worst interior error,
/// so the coarse caster always lies on or below the finer visible surface (no self-shadowing acne from the
/// coarse geometry; ridges still cast).
pub fn build_shadow_proxy(input: &ChunkBuildInput, coord: UVec2, stride: u32, origin: Vec3) -> ChunkMeshData {
    let mut data = build_chunk_mesh(input, coord, stride, origin);
    let first = input.layout.chunk_first_sample(coord.x, coord.y);
    let drop = crate::utils::math::heightfield::lod_interior_error(
        input.map.heights(),
        input.map.samples(),
        first,
        input.layout.chunk_cells,
        stride,
    );
    for position in &mut data.positions {
        position[1] -= drop;
    }
    data
}

/// Pure: build order. Coarse LODs first (the whole terrain appears early), then finer
/// ones; within a LOD, chunks nearest `focus` (terrain-local XZ, e.g. the camera) first.
pub fn order_jobs(jobs: &mut [ChunkJob], focus: Option<Vec2>) {
    let distance = |job: &ChunkJob| focus.map_or(0.0, |f| job.origin.xz().distance_squared(f));
    jobs.sort_by(|a, b| b.lod.cmp(&a.lod).then_with(|| distance(a).total_cmp(&distance(b))));
}

/// Pure: how many new tasks may start with `running` already in flight.
pub fn free_task_slots(running: usize, max_in_flight: u32) -> usize {
    (max_in_flight as usize).saturating_sub(running)
}

/// Per-frame upload allowance: admits meshes while their bytes fit, but always the first
/// one of the frame, so a mesh larger than the whole budget still goes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UploadBudget {
    remaining: usize,
    admitted: u32,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "terrain toolkit API (CLAUDE.md, Terrain and sky): for region loading, foliage and gameplay"
    )
)]
impl UploadBudget {
    /// A fresh allowance of `bytes` for this frame.
    pub fn new(bytes: usize) -> Self {
        Self { remaining: bytes, admitted: 0 }
    }

    /// Takes `bytes` from the allowance if they fit (or if nothing was admitted yet).
    pub fn admit(&mut self, bytes: usize) -> bool {
        if self.admitted > 0 && bytes > self.remaining {
            return false;
        }
        self.remaining = self.remaining.saturating_sub(bytes);
        self.admitted += 1;
        true
    }

    /// Meshes admitted this frame.
    pub fn admitted(&self) -> u32 {
        self.admitted
    }
}
