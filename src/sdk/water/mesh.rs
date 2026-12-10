//! Water surface meshes (pure): a lake polygon triangulated by ear clipping at its level, and a river ribbon
//! along its centreline (UV `u` across 0..1, `v` = distance downstream / width, so the shader can scroll
//! ripples with the flow). Normals point up; the material perturbs them.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// The point at `index` (origin when out of range; callers only pass valid indices).
fn at<const N: usize>(points: &[[f32; N]], index: usize) -> [f32; N] {
    points.get(index).copied().unwrap_or([0.0; N])
}

/// Twice the signed area of a polygon in x-z.
fn signed_area(points: &[[f32; 2]]) -> f32 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (at(points, i), at(points, (i + 1) % n));
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f32>()
}

fn inside_triangle(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> bool {
    let cross = |o: [f32; 2], u: [f32; 2], v: [f32; 2]| (u[0] - o[0]) * (v[1] - o[1]) - (u[1] - o[1]) * (v[0] - o[0]);
    let (d1, d2, d3) = (cross(a, b, p), cross(b, c, p), cross(c, a, p));
    let negative = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let positive = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(negative && positive)
}

fn index_u32(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(0)
}

/// Makes every triangle face up (+Y): `y` of `(b - a) x (c - a)` with points in x-z is
/// `(bz - az)(cx - ax) - (bx - ax)(cz - az)`.
fn face_up(indices: &mut [u32], xz: impl Fn(u32) -> [f32; 2]) {
    for triangle in indices.chunks_exact_mut(3) {
        if let [ia, ib, ic] = triangle {
            let (a, b, c) = (xz(*ia), xz(*ib), xz(*ic));
            let y = (b[1] - a[1]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[1] - a[1]);
            if y < 0.0 {
                std::mem::swap(ib, ic);
            }
        }
    }
}

/// Ear-clipping triangulation of a simple polygon; triangles face up (+Y).
pub fn triangulate(points: &[[f32; 2]]) -> Vec<u32> {
    let count = points.len();
    if count < 3 {
        return Vec::new();
    }
    let ccw = signed_area(points) > 0.0;
    let mut remaining: Vec<usize> = (0..count).collect();
    let mut out = Vec::with_capacity((count - 2) * 3);
    let mut guard = 0;
    while remaining.len() > 3 && guard < count * count {
        guard += 1;
        let len = remaining.len();
        let mut clipped = None;
        for i in 0..len {
            let (ia, ib, ic) = (
                remaining.get((i + len - 1) % len).copied().unwrap_or(0),
                remaining.get(i).copied().unwrap_or(0),
                remaining.get((i + 1) % len).copied().unwrap_or(0),
            );
            let (pa, pb, pc) = (at(points, ia), at(points, ib), at(points, ic));
            let turn = (pb[0] - pa[0]) * (pc[1] - pa[1]) - (pb[1] - pa[1]) * (pc[0] - pa[0]);
            if (turn > 0.0) != ccw || turn.abs() < 1e-9 {
                continue;
            }
            if remaining.iter().any(|&k| k != ia && k != ib && k != ic && inside_triangle(at(points, k), pa, pb, pc)) {
                continue;
            }
            out.extend([ia, ib, ic].map(index_u32));
            clipped = Some(i);
            break;
        }
        let Some(i) = clipped else { break };
        remaining.remove(i);
    }
    if remaining.len() == 3 {
        out.extend(remaining.iter().map(|&v| index_u32(v)));
    }
    face_up(&mut out, |v| at(points, v as usize));
    out
}

fn mesh(positions: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, indices: Vec<u32>) -> Mesh {
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// A flat lake surface at `level` over the `shore` polygon (world x-z metres); UVs are world x-z / 16 m.
pub fn lake_mesh(shore: &[[f32; 2]], level: f32) -> Mesh {
    let positions = shore.iter().map(|p| [p[0], level, p[1]]).collect();
    let uvs = shore.iter().map(|p| [p[0] / 16.0, p[1] / 16.0]).collect();
    mesh(positions, uvs, triangulate(shore))
}

/// A river ribbon: `points` = `(x, z, surface, width)`, the ribbon `width * widen` wide (covers the banks).
pub fn river_mesh(points: &[[f32; 4]], widen: f32) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(points.len() * 2);
    let mut uvs = Vec::with_capacity(points.len() * 2);
    let mut indices = Vec::new();
    let mut along = 0.0f32;
    let last = points.len().saturating_sub(1);
    for (i, p) in points.iter().enumerate() {
        let prev = at(points, i.saturating_sub(1));
        let next = at(points, (i + 1).min(last));
        let (dx, dz) = (next[0] - prev[0], next[1] - prev[1]);
        let length = (dx * dx + dz * dz).sqrt().max(1e-6);
        // Left of the flow direction in x-z.
        let (lx, lz) = (dz / length, -dx / length);
        let half = p[3] * widen * 0.5;
        if i > 0 {
            along += ((p[0] - prev[0]).powi(2) + (p[1] - prev[1]).powi(2)).sqrt();
        }
        // UVs in metres: u across the ribbon, v = distance along the centreline (monotonic downstream; the shader
        // scrolls river ripples along +v).
        positions.push([p[0] + lx * half, p[2], p[1] + lz * half]);
        positions.push([p[0] - lx * half, p[2], p[1] - lz * half]);
        uvs.push([0.0, along]);
        uvs.push([half * 2.0, along]);
        if i > 0 {
            let base = index_u32(i * 2);
            indices.extend([base - 2, base, base - 1, base - 1, base, base + 1]);
        }
    }
    face_up(&mut indices, |v| {
        let p = at(&positions, v as usize);
        [p[0], p[2]]
    });
    mesh(positions, uvs, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up_facing(positions: &[[f32; 3]], indices: &[u32]) -> bool {
        indices.chunks_exact(3).all(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|v| Vec3::from(positions[v as usize]));
            (b - a).cross(c - a).y > 0.0
        })
    }

    #[test]
    fn concave_polygon_triangulates_fully_and_faces_up() {
        // An L shape (concave), both windings.
        let mut shape = vec![[0.0, 0.0], [4.0, 0.0], [4.0, 1.0], [1.0, 1.0], [1.0, 4.0], [0.0, 4.0]];
        for _ in 0..2 {
            let indices = triangulate(&shape);
            assert_eq!(indices.len(), (shape.len() - 2) * 3);
            let positions: Vec<[f32; 3]> = shape.iter().map(|p| [p[0], 0.0, p[1]]).collect();
            assert!(up_facing(&positions, &indices));
            let area: f32 = indices
                .chunks_exact(3)
                .map(|t| {
                    let [a, b, c] = [t[0], t[1], t[2]].map(|v| Vec3::from(positions[v as usize]));
                    (b - a).cross(c - a).length() * 0.5
                })
                .sum();
            assert!((area - 7.0).abs() < 1e-4, "{area}");
            shape.reverse();
        }
    }

    #[test]
    fn river_ribbon_has_two_vertices_per_point_and_faces_up() {
        let points = [[0.0, 0.0, 5.0, 10.0], [0.0, 20.0, 4.0, 10.0], [10.0, 40.0, 3.0, 12.0]];
        let mesh = river_mesh(&points, 1.2);
        let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).unwrap().to_vec();
        assert_eq!(positions.len(), 6);
        let Some(Indices::U32(indices)) = mesh.indices() else { panic!("u32 indices") };
        assert_eq!(indices.len(), 12);
        assert!(up_facing(&positions, indices));
        let width = Vec3::from(positions[0]).distance(Vec3::from(positions[1]));
        assert!((width - 12.0).abs() < 1e-3, "{width}");
        // Review R2-5: v is the distance downstream (monotonic even where the river widens), u metres across.
        let uvs = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(bevy::mesh::VertexAttributeValues::Float32x2(uvs)) => uvs.clone(),
            _ => panic!("uvs"),
        };
        let v: Vec<f32> = uvs.iter().step_by(2).map(|uv| uv[1]).collect();
        assert!(v.windows(2).all(|pair| pair[1] > pair[0]), "{v:?}");
        assert!((v[2] - (20.0 + 500.0f32.sqrt())).abs() < 1e-3);
        assert!((uvs[5][0] - 14.4).abs() < 1e-3, "u spans the ribbon width in metres");
    }
}
