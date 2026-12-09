//! The little affine-matrix maths the tool needs (glTF column-major `[[f32; 4]; 4]`, `m[column][row]`),
//! computed in `f64` so chained node transforms do not drift.

/// A column-major 4x4 matrix.
pub type Mat4 = [[f32; 4]; 4];

pub const IDENTITY: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// `a * b` (apply `b` first).
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for (column, out_column) in out.iter_mut().enumerate() {
        for (row, cell) in out_column.iter_mut().enumerate() {
            let mut sum = 0.0f64;
            for k in 0..4 {
                sum += f64::from(a[k][row]) * f64::from(b[column][k]);
            }
            *cell = sum as f32;
        }
    }
    out
}

/// Determinant of the upper-left 3x3 (the linear part).
pub fn det3(m: &Mat4) -> f64 {
    let a = |c: usize, r: usize| f64::from(m[c][r]);
    a(0, 0) * (a(1, 1) * a(2, 2) - a(2, 1) * a(1, 2)) - a(1, 0) * (a(0, 1) * a(2, 2) - a(2, 1) * a(0, 2))
        + a(2, 0) * (a(0, 1) * a(1, 2) - a(1, 1) * a(0, 2))
}

/// Inverse of an affine matrix (last row 0 0 0 1); `None` when the linear part is singular.
pub fn inverse_affine(m: &Mat4) -> Option<Mat4> {
    let det = det3(m);
    if det.abs() < 1e-12 {
        return None;
    }
    let a = |c: usize, r: usize| f64::from(m[c][r]);
    // inv[c][r] of the 3x3 = cofactor(r, c) / det.
    let mut inv = [[0.0f64; 3]; 3];
    for (c, inv_column) in inv.iter_mut().enumerate() {
        for (r, cell) in inv_column.iter_mut().enumerate() {
            // Cofactor of element (row c, column r) of the original = minor excluding row c, column r.
            let rows: Vec<usize> = (0..3).filter(|x| *x != c).collect();
            let cols: Vec<usize> = (0..3).filter(|x| *x != r).collect();
            let minor = a(cols[0], rows[0]) * a(cols[1], rows[1]) - a(cols[1], rows[0]) * a(cols[0], rows[1]);
            let sign = if (r + c) % 2 == 0 { 1.0 } else { -1.0 };
            *cell = sign * minor / det;
        }
    }
    let t = [a(3, 0), a(3, 1), a(3, 2)];
    let mut out = IDENTITY;
    for c in 0..3 {
        for r in 0..3 {
            out[c][r] = inv[c][r] as f32;
        }
    }
    for r in 0..3 {
        let value = -(inv[0][r] * t[0] + inv[1][r] * t[1] + inv[2][r] * t[2]);
        out[3][r] = value as f32;
    }
    Some(out)
}

/// `m * (p, 1)`.
pub fn transform_point(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for (row, cell) in out.iter_mut().enumerate() {
        let value = f64::from(m[0][row]) * f64::from(p[0])
            + f64::from(m[1][row]) * f64::from(p[1])
            + f64::from(m[2][row]) * f64::from(p[2])
            + f64::from(m[3][row]);
        *cell = value as f32;
    }
    out
}

/// `m * (v, 0)` (directions, e.g. tangents).
pub fn transform_vector(m: &Mat4, v: [f32; 3]) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for (row, cell) in out.iter_mut().enumerate() {
        let value = f64::from(m[0][row]) * f64::from(v[0])
            + f64::from(m[1][row]) * f64::from(v[1])
            + f64::from(m[2][row]) * f64::from(v[2]);
        *cell = value as f32;
    }
    out
}

/// The normal matrix (inverse transpose of the linear part), as a `Mat4` with no translation.
pub fn normal_matrix(m: &Mat4) -> Option<Mat4> {
    let inverse = inverse_affine(m)?;
    let mut out = IDENTITY;
    for c in 0..3 {
        for r in 0..3 {
            out[c][r] = inverse[r][c];
        }
    }
    Some(out)
}

/// `v / |v|` (unchanged when zero).
pub fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length > 0.0 { [v[0] / length, v[1] / length, v[2] / length] } else { v }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &Mat4, b: &Mat4) -> bool {
        a.iter().flatten().zip(b.iter().flatten()).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn inverse_of_a_rotated_scaled_translated_matrix() {
        // Rotation 90 deg about Z, scale 2, translation (1, 2, 3).
        let m: Mat4 = [[0.0, 2.0, 0.0, 0.0], [-2.0, 0.0, 0.0, 0.0], [0.0, 0.0, 2.0, 0.0], [1.0, 2.0, 3.0, 1.0]];
        let inverse = inverse_affine(&m).unwrap();
        assert!(close(&mul(&m, &inverse), &IDENTITY));
        assert!(close(&mul(&inverse, &m), &IDENTITY));
        let p = transform_point(&m, [1.0, 0.0, 0.0]);
        assert!((p[0] - 1.0).abs() < 1e-6 && (p[1] - 4.0).abs() < 1e-6 && (p[2] - 3.0).abs() < 1e-6, "{p:?}");
        assert!(det3(&m) > 0.0);
        assert!(inverse_affine(&[[0.0; 4]; 4]).is_none());
    }

    #[test]
    fn normal_matrix_keeps_normals_perpendicular_under_non_uniform_scale() {
        let m: Mat4 = [[2.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        // A surface along (1, 1, 0) with normal (1, -1, 0).
        let tangent = transform_vector(&m, [1.0, 1.0, 0.0]);
        let normal = transform_vector(&normal_matrix(&m).unwrap(), [1.0, -1.0, 0.0]);
        let dot = tangent[0] * normal[0] + tangent[1] * normal[1] + tangent[2] * normal[2];
        assert!(dot.abs() < 1e-6);
    }
}
