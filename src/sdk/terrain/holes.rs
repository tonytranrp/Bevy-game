//! Optional hole mask: grid cells with no terrain (dam foundations, cave mouths).
//!
//! A hole cell loses both triangles in the LOD 0 mesh and in the Rapier heightfield
//! (`CELL_REMOVED`), and `TerrainQuery` reports no ground there. A coarser LOD cell is
//! removed when *any* fine cell under it is a hole, so a hole never gets capped by a distant
//! LOD (far away it may look slightly larger; the structure placed in it hides that).

use bevy::prelude::*;

use crate::utils::math::cast::{f32_to_u32_saturating, u32_to_f32};

/// One bit per grid cell (`samples - 1` cells per side, row-major, row = +Z).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HoleMask {
    cells_per_side: u32,
    bits: Vec<u64>,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "terrain toolkit API (CLAUDE.md, Terrain and sky): for region loading, foliage and gameplay"
    )
)]
impl HoleMask {
    /// A mask with no holes for a grid of `cells_per_side` x `cells_per_side` cells.
    pub fn new(cells_per_side: u32) -> Self {
        let cells = cells_per_side as usize * cells_per_side as usize;
        Self { cells_per_side, bits: vec![0; cells.div_ceil(64)] }
    }

    /// Cells per side.
    pub fn cells_per_side(&self) -> u32 {
        self.cells_per_side
    }

    fn bit(&self, col: u32, row: u32) -> Option<(usize, u64)> {
        (col < self.cells_per_side && row < self.cells_per_side).then(|| {
            let index = row as usize * self.cells_per_side as usize + col as usize;
            (index / 64, 1u64 << (index % 64))
        })
    }

    /// Marks cell `(col, row)` as a hole (or not). Out of range: ignored.
    pub fn set(&mut self, col: u32, row: u32, hole: bool) {
        if let Some((word, mask)) = self.bit(col, row)
            && let Some(bits) = self.bits.get_mut(word)
        {
            if hole {
                *bits |= mask;
            } else {
                *bits &= !mask;
            }
        }
    }

    /// True if cell `(col, row)` is a hole (false out of range).
    pub fn is_hole(&self, col: u32, row: u32) -> bool {
        self.bit(col, row).and_then(|(word, mask)| self.bits.get(word).map(|bits| bits & mask != 0)).unwrap_or(false)
    }

    /// True if any cell in `cols x rows` (half-open ranges) is a hole.
    pub fn any_in(&self, cols: std::ops::Range<u32>, rows: std::ops::Range<u32>) -> bool {
        rows.into_iter().any(|row| cols.clone().any(|col| self.is_hole(col, row)))
    }

    /// Number of hole cells.
    pub fn count(&self) -> u32 {
        self.bits.iter().map(|word| word.count_ones()).sum()
    }

    /// Marks every cell whose centre lies within `radius` of `center` (in cell units,
    /// i.e. continuous sample coordinates).
    pub fn carve_circle(&mut self, center: Vec2, radius: f32) {
        let low = (center - Vec2::splat(radius)).floor().max(Vec2::ZERO);
        let high = (center + Vec2::splat(radius)).ceil();
        let rows = f32_to_u32_saturating(low.y)..f32_to_u32_saturating(high.y.max(0.0)).min(self.cells_per_side);
        let cols = f32_to_u32_saturating(low.x)..f32_to_u32_saturating(high.x.max(0.0)).min(self.cells_per_side);
        for row in rows {
            for col in cols.clone() {
                let cell_center = Vec2::new(u32_to_f32(col) + 0.5, u32_to_f32(row) + 0.5);
                if cell_center.distance(center) <= radius {
                    self.set(col, row, true);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_and_ranges() {
        let mut mask = HoleMask::new(10);
        assert_eq!(mask.count(), 0);
        mask.set(3, 4, true);
        mask.set(9, 9, true);
        mask.set(10, 0, true); // ignored
        assert!(mask.is_hole(3, 4));
        assert!(mask.is_hole(9, 9));
        assert!(!mask.is_hole(4, 3));
        assert!(!mask.is_hole(10, 0));
        assert_eq!(mask.count(), 2);
        assert!(mask.any_in(2..4, 4..5));
        assert!(!mask.any_in(4..9, 0..10));
        mask.set(3, 4, false);
        assert_eq!(mask.count(), 1);
        mask.carve_circle(Vec2::new(5.0, 5.0), 1.0);
        assert!(mask.is_hole(4, 4) && mask.is_hole(5, 5) && mask.is_hole(4, 5) && mask.is_hole(5, 4));
        assert!(!mask.is_hole(6, 6));
    }
}
