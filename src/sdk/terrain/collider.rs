//! Rapier heightfield collider built from the same [`Heightmap`] as the render mesh.
//!
//! Parry's heightfield is centred on its entity, row `i` along Z and column `j` along X, with
//! the cell split this terrain uses everywhere, so on the terrain root (scale 1) its surface
//! is exactly the LOD 0 mesh and `TerrainQuery`. `FIX_INTERNAL_EDGES` stops bodies from
//! catching on the seams between triangles. Hole cells are `CELL_REMOVED`.
//!
//! Without `RapierPhysicsPlugin` in the app the `Collider` component is inert data (the game
//! adds physics in `sdk/physics` later).

use bevy::prelude::*;
use bevy_rapier3d::parry::shape::{HeightField, HeightFieldCellStatus, HeightFieldFlags, SharedShape};
use bevy_rapier3d::parry::utils::Array2;
use bevy_rapier3d::prelude::Collider;

use super::heightmap::Heightmap;
use super::holes::HoleMask;

/// Why the collider could not be built.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TerrainColliderError {
    /// The hole mask does not match the grid.
    #[error("hole mask has {found} cells per side, the heightmap has {expected}")]
    HoleMaskSize { expected: u32, found: u32 },
}

/// Builds the heightfield collider of `map` (with optional `holes`).
pub fn heightfield_collider(map: &Heightmap, holes: Option<&HoleMask>) -> Result<Collider, TerrainColliderError> {
    let n = map.samples() as usize;
    let cells = map.samples() - 1;
    if let Some(mask) = holes
        && mask.cells_per_side() != cells
    {
        return Err(TerrainColliderError::HoleMaskSize { expected: cells, found: mask.cells_per_side() });
    }
    // Parry stores heights column-major: element (row i, column j) at i + j * nrows.
    let heights = map.heights();
    let mut column_major = vec![0.0f32; n * n];
    for row in 0..n {
        for col in 0..n {
            column_major[row + col * n] = heights[row * n + col];
        }
    }
    // `Heightmap` guarantees samples >= 2 and a matching length, so these never assert.
    let scale = Vec3::new(map.size_m(), 1.0, map.size_m());
    let mut field = HeightField::with_flags(Array2::new(n, n, column_major), scale, HeightFieldFlags::FIX_INTERNAL_EDGES);
    if let Some(mask) = holes {
        for row in 0..cells {
            for col in 0..cells {
                if mask.is_hole(col, row) {
                    field.set_cell_status(row as usize, col as usize, HeightFieldCellStatus::CELL_REMOVED);
                }
            }
        }
    }
    Ok(Collider::from(SharedShape::new(field)))
}
