//! meshoptimizer simplification of one geometry: weld exact duplicate vertices, then collapse edges until the
//! triangle target or the error limit is reached (absolute error, metres). Normals and the first UV set weigh in
//! the error so shading and texturing survive; open borders can be locked so parts that meet keep meeting.

use meshopt::{SimplifyOptions, VertexStream};

use crate::geometry::{Geometry, Semantic};

/// How to simplify.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub ratio: f32,
    pub max_error_m: f32,
    pub lock_borders: bool,
    pub normal_weight: f32,
    pub uv_weight: f32,
    /// Remove small disconnected pieces when they are below the error (shadow proxy).
    pub prune: bool,
    /// Allow collapses across attribute seams.
    pub permissive: bool,
}

/// Merges vertices whose every attribute is bit-identical (exporters split vertices per face corner; welding
/// them gives the simplifier real topology to work with).
pub fn weld(geometry: &mut Geometry) {
    let count = geometry.vertex_count();
    if count == 0 {
        return;
    }
    let streams: Vec<VertexStream> = geometry
        .streams
        .values()
        .map(|stream| {
            let stride = stream.width * std::mem::size_of::<f32>();
            match stream.width {
                2 => VertexStream::new_with_stride::<[f32; 2], f32>(stream.data.as_ptr(), stride),
                3 => VertexStream::new_with_stride::<[f32; 3], f32>(stream.data.as_ptr(), stride),
                _ => VertexStream::new_with_stride::<[f32; 4], f32>(stream.data.as_ptr(), stride),
            }
        })
        .collect();
    let (unique, remap) = meshopt::generate_vertex_remap_multi(count, &streams, Some(&geometry.indices));
    if unique == count {
        return;
    }
    for stream in geometry.streams.values_mut() {
        let mut data = vec![0.0; unique * stream.width];
        for (old, new) in remap.iter().enumerate() {
            let new = *new as usize;
            if let (Some(dst), Some(src)) = (
                data.get_mut(new * stream.width..(new + 1) * stream.width),
                stream.data.get(old * stream.width..(old + 1) * stream.width),
            ) {
                dst.copy_from_slice(src);
            }
        }
        stream.data = data;
    }
    for index in &mut geometry.indices {
        *index = remap.get(*index as usize).copied().unwrap_or(0);
    }
}

/// Simplifies `geometry` (indices only change; call [`Geometry::optimise`] afterwards). Returns the result and
/// the absolute error meshoptimizer reports for it (metres).
pub fn simplify(geometry: &Geometry, params: &Params) -> (Geometry, f32) {
    let triangles = geometry.triangle_count();
    let count = geometry.vertex_count();
    if params.ratio >= 1.0 || triangles == 0 || count == 0 {
        return (geometry.clone(), 0.0);
    }
    let target_triangles = ((triangles as f64) * f64::from(params.ratio)).round().max(1.0);
    let target = (target_triangles as usize) * 3;
    let positions: Vec<[f32; 3]> = geometry.positions().chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect();

    // Attribute block: normal (3) + uv0 (2), only the ones present and weighted.
    let mut weights = Vec::new();
    let mut sources = Vec::new();
    if params.normal_weight > 0.0
        && let Some(normals) = geometry.streams.get(&Semantic::Normal)
    {
        weights.extend([params.normal_weight; 3]);
        sources.push(normals);
    }
    if params.uv_weight > 0.0
        && let Some(uvs) = geometry.streams.get(&Semantic::TexCoord(0))
    {
        weights.extend([params.uv_weight; 2]);
        sources.push(uvs);
    }
    let stride = weights.len().max(1);
    let mut attributes = vec![0.0f32; count * stride];
    for vertex in 0..count {
        let mut column = 0;
        for source in &sources {
            for value in source.vertex(vertex) {
                if let Some(slot) = attributes.get_mut(vertex * stride + column) {
                    *slot = *value;
                }
                column += 1;
            }
        }
    }
    let mut options = SimplifyOptions::ErrorAbsolute;
    if params.lock_borders {
        options |= SimplifyOptions::LockBorder;
    }
    if params.prune {
        options |= SimplifyOptions::Prune;
    }
    if params.permissive {
        options |= SimplifyOptions::Permissive;
    }
    let locks = vec![false; count];
    let mut error = 0.0f32;
    let indices = if weights.is_empty() {
        meshopt::simplify_decoder(&geometry.indices, &positions, target, params.max_error_m, options, Some(&mut error))
    } else {
        meshopt::simplify_with_attributes_and_locks_decoder(
            &geometry.indices,
            &positions,
            &attributes,
            &weights,
            stride * std::mem::size_of::<f32>(),
            &locks,
            target,
            params.max_error_m,
            options,
            Some(&mut error),
        )
    };
    let mut out = geometry.clone();
    out.indices = indices;
    (out, error)
}

/// Sloppy (vertex clustering) simplification to the ratio, error-limited: any triangle count is reachable.
pub fn simplify_sloppy(geometry: &Geometry, params: &Params) -> (Geometry, f32) {
    let triangles = geometry.triangle_count();
    if params.ratio >= 1.0 || triangles == 0 {
        return (geometry.clone(), 0.0);
    }
    let target = ((triangles as f64) * f64::from(params.ratio)).round().max(1.0) as usize * 3;
    let positions: Vec<[f32; 3]> = geometry.positions().chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect();
    let mut error = 0.0f32;
    // The sloppy simplifier's error is relative to the mesh extent: convert the absolute limit.
    let (min, max) = geometry.bounds().unwrap_or(([0.0; 3], [1.0; 3]));
    let extent = (0..3).map(|axis| max[axis] - min[axis]).fold(0.0f32, f32::max).max(1e-6);
    let indices = meshopt::simplify_sloppy_decoder(
        &geometry.indices,
        &positions,
        target,
        params.max_error_m / extent,
        Some(&mut error),
    );
    let mut out = geometry.clone();
    out.indices = indices;
    (out, error * extent)
}

/// The depth-only copy of `geometry`: positions + skinning (+ normals when asked), welded.
pub fn depth_only(geometry: &Geometry, keep_normals: bool) -> Geometry {
    let mut out = geometry.clone();
    out.streams.retain(|semantic, _| {
        matches!(semantic, Semantic::Position | Semantic::Joints(_) | Semantic::Weights(_))
            || (keep_normals && *semantic == Semantic::Normal)
    });
    weld(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Stream;

    /// An `n x n` grid of quads on the XZ plane (1 m), split at every face corner like an exporter would
    /// (6 vertices per quad), with up normals and planar UVs.
    pub fn split_grid(n: usize) -> Geometry {
        let mut positions = Vec::new();
        let mut uvs = Vec::new();
        let step = 1.0 / n as f32;
        for row in 0..n {
            for column in 0..n {
                let corners = [(column, row), (column + 1, row), (column + 1, row + 1), (column, row + 1)];
                for corner in [0usize, 2, 1, 0, 3, 2] {
                    let (x, z) = corners[corner];
                    positions.extend([x as f32 * step, 0.0, z as f32 * step]);
                    uvs.extend([x as f32 * step, z as f32 * step]);
                }
            }
        }
        let count = positions.len() / 3;
        let mut geometry = Geometry::default();
        geometry.streams.insert(Semantic::Position, Stream { width: 3, data: positions });
        geometry.streams.insert(Semantic::Normal, Stream { width: 3, data: [0.0, 1.0, 0.0].repeat(count) });
        geometry.streams.insert(Semantic::TexCoord(0), Stream { width: 2, data: uvs });
        geometry.indices = (0..u32::try_from(count).unwrap()).collect();
        geometry
    }

    fn params(ratio: f32) -> Params {
        Params {
            ratio,
            max_error_m: 0.01,
            lock_borders: false,
            normal_weight: 0.5,
            uv_weight: 0.5,
            prune: false,
            permissive: false,
        }
    }

    #[test]
    fn weld_joins_the_split_corners() {
        let mut grid = split_grid(4);
        assert_eq!(grid.vertex_count(), 96);
        weld(&mut grid);
        assert_eq!(grid.vertex_count(), 25, "5 x 5 shared corners");
        assert_eq!(grid.triangle_count(), 32);
    }

    #[test]
    fn a_flat_grid_simplifies_to_the_target_with_no_error() {
        let mut grid = split_grid(8);
        weld(&mut grid);
        let (mut out, error) = simplify(&grid, &params(0.25));
        assert!(out.triangle_count() <= 32, "{} triangles", out.triangle_count());
        assert!(error < 1e-4, "flat: no geometric error ({error})");
        let before = grid.bounds().unwrap();
        out.optimise();
        assert_eq!(out.bounds().unwrap(), before, "the corners survive");
    }

    #[test]
    fn locked_borders_keep_every_border_vertex() {
        let mut grid = split_grid(8);
        weld(&mut grid);
        let mut locked = params(0.01);
        locked.lock_borders = true;
        let (out, _) = simplify(&grid, &locked);
        let positions = grid.positions();
        let border = |index: u32| {
            let p = &positions[index as usize * 3..index as usize * 3 + 3];
            p[0] == 0.0 || p[0] == 1.0 || p[2] == 0.0 || p[2] == 1.0
        };
        let before: std::collections::BTreeSet<u32> = grid.indices.iter().copied().filter(|i| border(*i)).collect();
        let after: std::collections::BTreeSet<u32> = out.indices.iter().copied().filter(|i| border(*i)).collect();
        assert_eq!(before, after, "all 32 border vertices stay");
    }

    #[test]
    fn depth_only_keeps_positions_and_skinning() {
        let mut grid = split_grid(2);
        let count = grid.vertex_count();
        grid.streams.insert(Semantic::Joints(0), Stream { width: 4, data: [1.0, 0.0, 0.0, 0.0].repeat(count) });
        grid.streams.insert(Semantic::Weights(0), Stream { width: 4, data: [1.0, 0.0, 0.0, 0.0].repeat(count) });
        let depth = depth_only(&grid, false);
        assert_eq!(depth.signature(), vec![Semantic::Position, Semantic::Joints(0), Semantic::Weights(0)]);
        assert_eq!(depth.vertex_count(), 9);
    }
}
