//! Pure height-grid maths: sampling, normals, chunk indexing and LOD strides.
//!
//! Std-only on purpose (no Bevy types): `tools/terrain_bake` compiles this same file
//! (`#[path]` include), so baked normals and bounds use exactly the game's formulas.
//!
//! Conventions (shared by `sdk/terrain`, the Rapier heightfield and the bake tool):
//! - a grid has `samples` x `samples` heights in metres, stored row-major:
//!   `heights[row * samples + col]`;
//! - column `col` advances along +X, row `row` along +Z; sample spacing is
//!   `size_m / (samples - 1)`;
//! - each cell `(col, row)` is split along the diagonal from `(col, row + 1)` to
//!   `(col + 1, row)`: triangle A = `(c, r) (c, r+1) (c+1, r)`, triangle B =
//!   `(c, r+1) (c+1, r+1) (c+1, r)`. This is Parry's default heightfield split, so the
//!   render mesh, the collider and [`triangulated`] describe one surface.

// Declared here (not in `utils/math/mod.rs`) so `tools/terrain_bake`, which includes this file
// with `#[path]`, compiles the same helpers; `utils/math/mod.rs` re-exports it.
#[path = "cast.rs"]
pub mod cast;

use cast::{f32_to_i64_saturating, f32_to_u32_saturating, u32_to_f32, usize_to_f32};

/// A square height grid: `samples` per side over `size_m` metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridSpec {
    /// Samples per side (at least 2).
    pub samples: u32,
    /// Side length in metres (positive).
    pub size_m: f32,
}

impl GridSpec {
    /// Metres between two neighbouring samples.
    pub fn spacing(self) -> f32 {
        self.size_m / u32_to_f32(self.samples.max(2) - 1)
    }

    /// Cells per side (`samples - 1`).
    #[cfg(test)]
    pub fn cells(self) -> u32 {
        self.samples.saturating_sub(1)
    }

    /// Number of heights in the grid.
    pub fn sample_count(self) -> usize {
        self.samples as usize * self.samples as usize
    }

    /// Index of sample `(col, row)` (no bounds check beyond the arithmetic).
    #[cfg(test)]
    pub fn index(self, col: u32, row: u32) -> usize {
        row as usize * self.samples as usize + col as usize
    }
}

/// Height of sample `(col, row)`, clamped to the grid edge. Returns 0 for an empty slice.
pub fn sample_clamped(heights: &[f32], samples: u32, col: i64, row: i64) -> f32 {
    if samples == 0 {
        return 0.0;
    }
    let max = i64::from(samples) - 1;
    // Clamped to 0..=max, so both conversions succeed.
    let (Ok(c), Ok(r)) = (usize::try_from(col.clamp(0, max)), usize::try_from(row.clamp(0, max))) else {
        return 0.0;
    };
    heights.get(r * samples as usize + c).copied().unwrap_or(0.0)
}

/// Bilinear height at continuous sample coordinates (`x_s` along columns, `z_s` along
/// rows), clamped to the grid. Smooth, but between samples it differs from the
/// triangulated surface (use [`triangulated`] to match meshes and colliders).
#[cfg(test)]
pub fn bilinear(heights: &[f32], samples: u32, x_s: f32, z_s: f32) -> f32 {
    let x0 = x_s.floor();
    let z0 = z_s.floor();
    let (fx, fz) = (x_s - x0, z_s - z0);
    let (c, r) = (f32_to_i64_saturating(x0), f32_to_i64_saturating(z0));
    let h00 = sample_clamped(heights, samples, c, r);
    let h10 = sample_clamped(heights, samples, c + 1, r);
    let h01 = sample_clamped(heights, samples, c, r + 1);
    let h11 = sample_clamped(heights, samples, c + 1, r + 1);
    let top = h00 + (h10 - h00) * fx;
    let bottom = h01 + (h11 - h01) * fx;
    top + (bottom - top) * fz
}

/// Which triangle of a cell a point falls in, and its barycentric heights.
/// `fx`, `fz` are the fractions inside the cell (0..1 along +X and +Z).
/// `h` = heights at `(c, r)`, `(c + 1, r)`, `(c, r + 1)`, `(c + 1, r + 1)`.
pub fn cell_height(h: [f32; 4], fx: f32, fz: f32) -> f32 {
    let [h00, h10, h01, h11] = h;
    if fx + fz <= 1.0 {
        // Triangle A: (c, r) (c, r+1) (c+1, r).
        h00 + fx * (h10 - h00) + fz * (h01 - h00)
    } else {
        // Triangle B: (c, r+1) (c+1, r+1) (c+1, r).
        h11 + (1.0 - fx) * (h01 - h11) + (1.0 - fz) * (h10 - h11)
    }
}

/// Height on the triangulated surface at continuous sample coordinates, clamped to the
/// grid. Matches the LOD 0 render mesh and the Rapier heightfield exactly (same split).
pub fn triangulated(heights: &[f32], samples: u32, x_s: f32, z_s: f32) -> f32 {
    if samples < 2 {
        return sample_clamped(heights, samples, 0, 0);
    }
    let max_cell = u32_to_f32(samples - 2);
    let x = x_s.clamp(0.0, u32_to_f32(samples - 1));
    let z = z_s.clamp(0.0, u32_to_f32(samples - 1));
    let c = x.floor().min(max_cell);
    let r = z.floor().min(max_cell);
    let (ci, ri) = (f32_to_i64_saturating(c), f32_to_i64_saturating(r));
    let corners = [
        sample_clamped(heights, samples, ci, ri),
        sample_clamped(heights, samples, ci + 1, ri),
        sample_clamped(heights, samples, ci, ri + 1),
        sample_clamped(heights, samples, ci + 1, ri + 1),
    ];
    cell_height(corners, x - c, z - r)
}

/// Unit normal of the triangle that contains continuous sample coordinates `(x_s, z_s)`
/// (the flat facet normal of the triangulated surface). `spacing` is metres per sample.
#[cfg(test)]
pub fn facet_normal(heights: &[f32], samples: u32, spacing: f32, x_s: f32, z_s: f32) -> [f32; 3] {
    if samples < 2 {
        return [0.0, 1.0, 0.0];
    }
    let max_cell = u32_to_f32(samples - 2);
    let x = x_s.clamp(0.0, u32_to_f32(samples - 1));
    let z = z_s.clamp(0.0, u32_to_f32(samples - 1));
    let c = x.floor().min(max_cell);
    let r = z.floor().min(max_cell);
    let (ci, ri) = (f32_to_i64_saturating(c), f32_to_i64_saturating(r));
    let h00 = sample_clamped(heights, samples, ci, ri);
    let h10 = sample_clamped(heights, samples, ci + 1, ri);
    let h01 = sample_clamped(heights, samples, ci, ri + 1);
    let h11 = sample_clamped(heights, samples, ci + 1, ri + 1);
    // Height slopes (metres per metre) of the facet.
    let (dx, dz) = if (x - c) + (z - r) <= 1.0 {
        ((h10 - h00) / spacing, (h01 - h00) / spacing)
    } else {
        ((h11 - h01) / spacing, (h11 - h10) / spacing)
    };
    normalize([-dx, 1.0, -dz])
}

/// Smooth vertex normal at sample `(col, row)` by central differences over the full grid
/// (one-sided at the border). Used by every LOD so seams between chunks shade the same.
pub fn normal_at_sample(heights: &[f32], samples: u32, spacing: f32, col: u32, row: u32) -> [f32; 3] {
    let (c, r) = (i64::from(col), i64::from(row));
    let max = i64::from(samples.max(1)) - 1;
    let (left, right) = ((c - 1).max(0), (c + 1).min(max));
    let (back, front) = ((r - 1).max(0), (r + 1).min(max));
    // Spans are 2 samples inside the grid, 1 at the border (one-sided difference).
    let span = |low: i64, high: i64| if high - low > 1 { 2.0 * spacing } else { spacing };
    let dx =
        (sample_clamped(heights, samples, right, r) - sample_clamped(heights, samples, left, r)) / span(left, right);
    let dz =
        (sample_clamped(heights, samples, c, front) - sample_clamped(heights, samples, c, back)) / span(back, front);
    normalize([-dx, 1.0, -dz])
}

/// Slope angle in degrees (0 = flat) of a unit normal.
#[cfg(test)]
pub fn slope_degrees(normal: [f32; 3]) -> f32 {
    normal[1].clamp(-1.0, 1.0).acos().to_degrees()
}

/// Normalises a 3-vector; returns +Y for a zero vector.
pub fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length > f32::EPSILON && length.is_finite() {
        [v[0] / length, v[1] / length, v[2] / length]
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// Lowest and highest height among samples `cols x rows` (inclusive ranges, clamped).
/// Returns `(0, 0)` for an empty selection.
pub fn min_max_in(heights: &[f32], samples: u32, cols: (u32, u32), rows: (u32, u32)) -> (f32, f32) {
    let last = samples.saturating_sub(1);
    let (c0, c1) = (cols.0.min(last), cols.1.min(last));
    let (r0, r1) = (rows.0.min(last), rows.1.min(last));
    let mut low = f32::INFINITY;
    let mut high = f32::NEG_INFINITY;
    for row in r0..=r1 {
        for col in c0..=c1 {
            if let Some(&h) = heights.get(row as usize * samples as usize + col as usize) {
                low = low.min(h);
                high = high.max(h);
            }
        }
    }
    if low.is_finite() { (low, high) } else { (0.0, 0.0) }
}

/// How a grid is cut into square chunks of `chunk_cells` cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkLayout {
    /// Samples per side of the whole grid.
    pub samples: u32,
    /// Cells per chunk side (a chunk has `chunk_cells + 1` samples per side).
    pub chunk_cells: u32,
}

impl ChunkLayout {
    /// A layout, if `samples - 1` is a positive multiple of `chunk_cells`.
    pub fn new(samples: u32, chunk_cells: u32) -> Option<Self> {
        let cells = samples.checked_sub(1)?;
        (chunk_cells > 0 && cells > 0 && cells.is_multiple_of(chunk_cells)).then_some(Self { samples, chunk_cells })
    }

    /// Chunks per side.
    pub fn chunks_per_side(self) -> u32 {
        (self.samples - 1) / self.chunk_cells
    }

    /// Total number of chunks.
    pub fn chunk_count(self) -> u32 {
        self.chunks_per_side() * self.chunks_per_side()
    }

    /// Flat index of chunk `(cx, cz)` (row-major, `cz` = row).
    #[cfg(test)]
    pub fn chunk_index(self, cx: u32, cz: u32) -> Option<u32> {
        let n = self.chunks_per_side();
        (cx < n && cz < n).then_some(cz * n + cx)
    }

    /// Chunk coordinates of a flat index.
    pub fn chunk_coord(self, index: u32) -> Option<(u32, u32)> {
        let n = self.chunks_per_side();
        (index < n * n).then_some((index % n, index / n))
    }

    /// First sample `(col, row)` of chunk `(cx, cz)`.
    pub fn chunk_first_sample(self, cx: u32, cz: u32) -> (u32, u32) {
        (cx * self.chunk_cells, cz * self.chunk_cells)
    }

    /// Chunk containing continuous sample coordinates (clamped to the grid; the far edge
    /// belongs to the last chunk).
    #[cfg(test)]
    pub fn chunk_at(self, x_s: f32, z_s: f32) -> (u32, u32) {
        let n = self.chunks_per_side();
        let to_chunk = |s: f32| f32_to_u32_saturating((s.max(0.0) / u32_to_f32(self.chunk_cells)).floor()).min(n - 1);
        (to_chunk(x_s), to_chunk(z_s))
    }

    /// Lowest and highest height of chunk `(cx, cz)` (its samples, edges included).
    pub fn chunk_bounds(self, heights: &[f32], cx: u32, cz: u32) -> (f32, f32) {
        let (c0, r0) = self.chunk_first_sample(cx, cz);
        min_max_in(heights, self.samples, (c0, c0 + self.chunk_cells), (r0, r0 + self.chunk_cells))
    }
}

/// Sample stride of a LOD that has `vertices_per_side` vertices along a chunk of
/// `chunk_cells` cells (e.g. 128 cells: 129 -> 1, 65 -> 2, 33 -> 4, 17 -> 8).
/// `None` if the count does not divide the chunk evenly.
pub fn lod_stride(chunk_cells: u32, vertices_per_side: u32) -> Option<u32> {
    let segments = vertices_per_side.checked_sub(1)?;
    (segments > 0 && chunk_cells.is_multiple_of(segments)).then(|| chunk_cells / segments)
}

/// Vertices per side of a chunk sampled every `stride` samples.
#[cfg(test)]
pub fn lod_vertices(chunk_cells: u32, stride: u32) -> u32 {
    chunk_cells / stride.max(1) + 1
}

/// Geometric error of a LOD: the largest vertical distance between the full-resolution samples of a chunk
/// (`cells` cells from sample `first`) and the surface of the same chunk meshed every `stride` samples with
/// the mesh's triangle split ([`cell_height`]). 0 for stride 1 (or a stride that does not divide `cells`).
pub fn lod_interior_error(heights: &[f32], samples: u32, first: (u32, u32), cells: u32, stride: u32) -> f32 {
    lod_interior_errors(heights, samples, first, cells, stride).into_iter().fold(0.0f32, f32::max)
}

/// [`lod_interior_error`] at quantile `q` (0..=1) of the chunk's samples instead of the largest: `q` = 0.95
/// ignores the sharpest 5 % (road cuts, erosion channels) that dominate the maximum. `q >= 1` = the maximum.
pub fn lod_interior_error_quantile(
    heights: &[f32],
    samples: u32,
    first: (u32, u32),
    cells: u32,
    stride: u32,
    q: f32,
) -> f32 {
    let mut errors = lod_interior_errors(heights, samples, first, cells, stride);
    if errors.is_empty() {
        return 0.0;
    }
    let last = errors.len() - 1;
    let rank = f32_to_u32_saturating((q.clamp(0.0, 1.0) * usize_to_f32(last)).round());
    let index = usize::try_from(rank).unwrap_or(last).min(last);
    let (_, value, _) = errors.select_nth_unstable_by(index, f32::total_cmp);
    *value
}

/// Every full-resolution sample's vertical distance to the chunk meshed every `stride` samples (empty for
/// stride 1 or a stride that does not divide `cells`).
fn lod_interior_errors(heights: &[f32], samples: u32, first: (u32, u32), cells: u32, stride: u32) -> Vec<f32> {
    if stride <= 1 || cells < stride || !cells.is_multiple_of(stride) {
        return Vec::new();
    }
    let at = |c: u32, r: u32| sample_clamped(heights, samples, i64::from(first.0 + c), i64::from(first.1 + r));
    let mut errors = Vec::with_capacity(usize::try_from((cells + 1) * (cells + 1)).unwrap_or(0));
    for r in 0..=cells {
        for c in 0..=cells {
            let (cc, rr) = (((c / stride) * stride).min(cells - stride), ((r / stride) * stride).min(cells - stride));
            let corners = [at(cc, rr), at(cc + stride, rr), at(cc, rr + stride), at(cc + stride, rr + stride)];
            let (fx, fz) = (u32_to_f32(c - cc) / u32_to_f32(stride), u32_to_f32(r - rr) / u32_to_f32(stride));
            errors.push((cell_height(corners, fx, fz) - at(c, r)).abs());
        }
    }
    errors
}

/// Largest vertical error along one chunk edge between the full-resolution samples and the
/// straight segments of every stride in `strides` (the crack a coarse LOD can open). `edge`
/// yields the edge's full-resolution heights in order.
pub fn edge_interpolation_error(edge: &[f32], strides: &[u32]) -> f32 {
    let mut worst = 0.0f32;
    for &stride in strides {
        let stride = stride.max(1) as usize;
        if stride == 1 || edge.len() < 2 {
            continue;
        }
        let last = edge.len() - 1;
        for (i, &actual) in edge.iter().enumerate() {
            let a = (i / stride) * stride;
            let b = (a + stride).min(last);
            if a == i || a == b {
                continue;
            }
            // a < i <= last and b <= last, so both are always present.
            let (Some(&start), Some(&end)) = (edge.get(a), edge.get(b)) else { continue };
            let t = usize_to_f32(i - a) / usize_to_f32(b - a);
            let interpolated = start + (end - start) * t;
            worst = worst.max((interpolated - actual).abs());
        }
    }
    worst
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `assert_eq!` for exact float results. This file is also compiled by `tools/terrain_bake`, so it
    /// cannot use `crate::utils::testing::assert_exact_eq!`; same comparison, same intent.
    #[track_caller]
    fn assert_exact<T: PartialEq + std::fmt::Debug>(left: T, right: T) {
        assert!(left == right, "assertion `left == right` failed (exact)\n  left: {left:?}\n right: {right:?}");
    }

    fn ramp(samples: u32) -> Vec<f32> {
        // h = 2 * col + 3 * row: a plane.
        let mut heights = Vec::new();
        for row in 0..samples {
            for col in 0..samples {
                heights.push(2.0 * u32_to_f32(col) + 3.0 * u32_to_f32(row));
            }
        }
        heights
    }

    #[test]
    fn grid_spec_maths() {
        let spec = GridSpec { samples: 1537, size_m: 1536.0 };
        assert_exact(spec.spacing(), 1.0);
        assert_eq!(spec.cells(), 1536);
        assert_eq!(spec.sample_count(), 1537 * 1537);
        assert_eq!(spec.index(3, 2), 2 * 1537 + 3);
    }

    #[test]
    fn sampling_on_a_plane_is_exact() {
        let heights = ramp(9);
        for &(x, z) in &[(0.0, 0.0), (1.5, 2.25), (7.9, 0.1), (3.3, 6.7), (8.0, 8.0)] {
            let expected = 2.0 * x + 3.0 * z;
            assert!((bilinear(&heights, 9, x, z) - expected).abs() < 1e-4);
            assert!((triangulated(&heights, 9, x, z) - expected).abs() < 1e-4);
        }
        // Clamped outside.
        assert_exact(triangulated(&heights, 9, -5.0, -5.0), 0.0);
        assert_exact(sample_clamped(&heights, 9, 100, 100), 2.0 * 8.0 + 3.0 * 8.0);
    }

    #[test]
    fn triangulation_uses_the_parry_diagonal() {
        // One cell, only (c+1, r+1) raised: triangle A does not touch it.
        let heights = vec![0.0, 0.0, 0.0, 4.0];
        assert_exact(triangulated(&heights, 2, 0.25, 0.25), 0.0);
        assert_exact(triangulated(&heights, 2, 0.5, 0.5), 0.0); // on the diagonal
        assert!((triangulated(&heights, 2, 0.75, 0.75) - 2.0).abs() < 1e-6);
        assert_exact(triangulated(&heights, 2, 1.0, 1.0), 4.0);
        // Bilinear differs inside the cell.
        assert!((bilinear(&heights, 2, 0.5, 0.5) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn normals_and_slopes() {
        let flat = vec![5.0; 16];
        assert_exact(normal_at_sample(&flat, 4, 1.0, 1, 1), [0.0, 1.0, 0.0]);
        assert_exact(slope_degrees([0.0, 1.0, 0.0]), 0.0);
        // A 45 degree ramp along +X (h = x).
        let mut ramp_x = Vec::new();
        for _row in 0..5 {
            for col in 0..5 {
                ramp_x.push(u32_to_f32(col));
            }
        }
        for col in 0..5 {
            let n = normal_at_sample(&ramp_x, 5, 1.0, col, 2);
            assert!((slope_degrees(n) - 45.0).abs() < 1e-3, "col {col}: {n:?}");
            assert!(n[0] < 0.0, "normal leans away from the rise");
            let facet = facet_normal(&ramp_x, 5, 1.0, u32_to_f32(col) * 0.9, 1.3);
            assert!((slope_degrees(facet) - 45.0).abs() < 1e-3);
        }
        let n = normalize([3.0, 4.0, 0.0]);
        assert!((n[0] - 0.6).abs() < 1e-6 && (n[1] - 0.8).abs() < 1e-6);
        assert_exact(normalize([0.0, 0.0, 0.0]), [0.0, 1.0, 0.0]);
    }

    #[test]
    fn chunk_layout_maths() {
        assert!(ChunkLayout::new(1536, 128).is_none());
        assert!(ChunkLayout::new(1, 128).is_none());
        let layout = ChunkLayout::new(1537, 128).expect("valid");
        assert_eq!(layout.chunks_per_side(), 12);
        assert_eq!(layout.chunk_count(), 144);
        assert_eq!(layout.chunk_index(11, 11), Some(143));
        assert_eq!(layout.chunk_index(12, 0), None);
        assert_eq!(layout.chunk_coord(13), Some((1, 1)));
        assert_eq!(layout.chunk_coord(144), None);
        assert_eq!(layout.chunk_first_sample(2, 3), (256, 384));
        assert_eq!(layout.chunk_at(0.0, 0.0), (0, 0));
        assert_eq!(layout.chunk_at(127.9, 128.0), (0, 1));
        assert_eq!(layout.chunk_at(1536.0, -4.0), (11, 0));
        for index in 0..layout.chunk_count() {
            let (cx, cz) = layout.chunk_coord(index).expect("in range");
            assert_eq!(layout.chunk_index(cx, cz), Some(index));
        }
    }

    #[test]
    fn lod_interior_error_is_zero_on_planes_and_sees_a_bump() {
        let samples = 17u32;
        let plane: Vec<f32> =
            (0..samples * samples).map(|i| u32_to_f32(i % samples) * 0.5 + u32_to_f32(i / samples)).collect();
        for stride in [1, 2, 4, 8] {
            assert!(lod_interior_error(&plane, samples, (0, 0), 16, stride) < 1e-4, "stride {stride}");
        }
        let mut bumped = plane.clone();
        bumped[(5 * samples + 5) as usize] += 3.0; // an odd sample: dropped by every coarse LOD
        assert!((lod_interior_error(&bumped, samples, (0, 0), 16, 2) - 3.0).abs() < 1e-4);
        assert!(lod_interior_error(&bumped, samples, (0, 0), 16, 1) < 1e-6);
        assert!(lod_interior_error(&bumped, samples, (8, 8), 8, 2) < 1e-4, "the bump is outside that chunk");
        // One bumped sample of 289: the 95th percentile ignores it, the maximum (q = 1) sees it.
        assert!(lod_interior_error_quantile(&bumped, samples, (0, 0), 16, 2, 0.95) < 1e-4);
        assert!((lod_interior_error_quantile(&bumped, samples, (0, 0), 16, 2, 1.0) - 3.0).abs() < 1e-4);
    }

    #[test]
    fn chunk_bounds_cover_edges() {
        let heights = ramp(9);
        let layout = ChunkLayout::new(9, 4).expect("valid");
        // Chunk (1, 1): cols 4..=8, rows 4..=8.
        assert_eq!(layout.chunk_bounds(&heights, 1, 1), (2.0 * 4.0 + 3.0 * 4.0, 2.0 * 8.0 + 3.0 * 8.0));
        assert_eq!(min_max_in(&[], 0, (0, 0), (0, 0)), (0.0, 0.0));
    }

    #[test]
    fn lod_strides() {
        assert_eq!(lod_stride(128, 129), Some(1));
        assert_eq!(lod_stride(128, 65), Some(2));
        assert_eq!(lod_stride(128, 33), Some(4));
        assert_eq!(lod_stride(128, 17), Some(8));
        assert_eq!(lod_stride(128, 100), None);
        assert_eq!(lod_stride(128, 1), None);
        assert_eq!(lod_stride(128, 0), None);
        for stride in [1, 2, 4, 8] {
            assert_eq!(lod_stride(128, lod_vertices(128, stride)), Some(stride));
        }
    }

    #[test]
    fn edge_error_measures_the_lod_crack() {
        // A spike in the middle of a straight edge: stride 2 skips it.
        let edge = [0.0, 0.0, 5.0, 0.0, 0.0];
        assert_exact(edge_interpolation_error(&edge, &[1]), 0.0);
        assert_exact(edge_interpolation_error(&edge, &[4]), 5.0);
        // Stride 2 keeps the spike (index 2) but its neighbours sit on the slopes to it.
        assert_exact(edge_interpolation_error(&edge, &[1, 2]), 2.5);
        let line = [0.0, 1.0, 2.0, 3.0, 4.0];
        assert!(edge_interpolation_error(&line, &[2, 4]) < 1e-6);
        // Regression (indexing removed): degenerate edges and strides never panic.
        assert_exact(edge_interpolation_error(&[], &[2]), 0.0);
        assert_exact(edge_interpolation_error(&[3.0], &[2, 8]), 0.0);
        assert_exact(edge_interpolation_error(&edge, &[0, 100]), 5.0);
    }

    #[test]
    fn sampling_never_panics_out_of_range() {
        let heights = ramp(4);
        assert_exact(sample_clamped(&heights, 4, i64::MIN, i64::MAX), sample_clamped(&heights, 4, 0, 3));
        assert_exact(sample_clamped(&heights[..5], 4, 3, 3), 0.0);
        assert_exact(sample_clamped(&[], 0, 1, 1), 0.0);
        assert!(triangulated(&heights, 4, 1.5, f32::INFINITY).is_finite());
        assert!(normal_at_sample(&heights, 4, 1.0, 99, 99)[1] > 0.0);
        assert_exact(ChunkLayout::new(9, 4).map(|layout| layout.chunk_at(f32::NAN, f32::INFINITY)), Some((0, 1)));
    }
}
