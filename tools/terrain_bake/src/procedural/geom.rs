//! 2D geometry for the procedural generator (world metres, x = east, z = south): blend curves, polylines
//! resampled by arc length with closest-point queries through a bucket grid, and polygon distance.

/// A 2D point `(x, z)` in metres.
pub type P2 = [f32; 2];

pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Perlin's smootherstep (zero first and second derivatives at both ends); max slope 1.875.
pub fn smootherstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn dist(a: P2, b: P2) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Closest point on segment `a-b` to `p`: `(t in 0..1, distance)`.
pub fn segment_closest(a: P2, b: P2, p: P2) -> (f32, f32) {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let length2 = dx * dx + dz * dz;
    let t = if length2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / length2).clamp(0.0, 1.0) } else { 0.0 };
    let q = [a[0] + dx * t, a[1] + dz * t];
    (t, dist(p, q))
}

/// Catmull-Rom (centripetal-ish uniform) through `points`, `steps` samples per span, ends included.
pub fn catmull_rom(points: &[P2], steps: usize) -> Vec<P2> {
    if points.len() < 3 || steps == 0 {
        return points.to_vec();
    }
    let at = |i: isize| -> P2 {
        let i = i.clamp(0, points.len() as isize - 1) as usize;
        points[i]
    };
    let mut out = Vec::new();
    for span in 0..points.len() - 1 {
        let (p0, p1, p2, p3) = (at(span as isize - 1), at(span as isize), at(span as isize + 1), at(span as isize + 2));
        for step in 0..steps {
            let t = step as f32 / steps as f32;
            let (t2, t3) = (t * t, t * t * t);
            let mut q = [0.0; 2];
            for axis in 0..2 {
                q[axis] = 0.5
                    * ((2.0 * p1[axis])
                        + (-p0[axis] + p2[axis]) * t
                        + (2.0 * p0[axis] - 5.0 * p1[axis] + 4.0 * p2[axis] - p3[axis]) * t2
                        + (-p0[axis] + 3.0 * p1[axis] - 3.0 * p2[axis] + p3[axis]) * t3);
            }
            out.push(q);
        }
    }
    out.extend(points.last());
    out
}

/// A polyline with per-vertex arc length and a bucket grid for closest-point queries.
#[derive(Debug, Clone)]
pub struct Polyline {
    pub points: Vec<P2>,
    /// Arc length at each point.
    pub arc: Vec<f32>,
    cell: f32,
    origin: P2,
    cols: usize,
    rows: usize,
    /// Segment indices per bucket (segments dilated by `reach`).
    buckets: Vec<Vec<u32>>,
}

/// The answer of a closest-point query.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Closest {
    /// Arc length of the closest point.
    pub s: f32,
    /// Unsigned distance.
    pub d: f32,
    /// Side: > 0 when `p` is left of the direction of travel (x-z plane, z south: "left" = cross > 0).
    pub side: f32,
}

impl Polyline {
    /// Resamples `points` to ~`step` metre spacing and indexes segments within `reach` metres of each
    /// `cell`-metre bucket (queries further than `reach` return `None`).
    pub fn new(points: &[P2], step: f32, reach: f32) -> Self {
        let mut dense = vec![points[0]];
        for pair in points.windows(2) {
            let length = dist(pair[0], pair[1]);
            let pieces = (length / step).ceil().max(1.0) as usize;
            for k in 1..=pieces {
                let t = k as f32 / pieces as f32;
                dense.push([lerp(pair[0][0], pair[1][0], t), lerp(pair[0][1], pair[1][1], t)]);
            }
        }
        let mut arc = vec![0.0f32; dense.len()];
        for i in 1..dense.len() {
            arc[i] = arc[i - 1] + dist(dense[i - 1], dense[i]);
        }
        let cell = 32.0f32;
        let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &dense {
            for axis in 0..2 {
                min[axis] = min[axis].min(p[axis] - reach);
                max[axis] = max[axis].max(p[axis] + reach);
            }
        }
        let cols = ((max[0] - min[0]) / cell).ceil() as usize + 1;
        let rows = ((max[1] - min[1]) / cell).ceil() as usize + 1;
        let mut buckets = vec![Vec::new(); cols * rows];
        for (segment, pair) in dense.windows(2).enumerate() {
            let lo = [pair[0][0].min(pair[1][0]) - reach, pair[0][1].min(pair[1][1]) - reach];
            let hi = [pair[0][0].max(pair[1][0]) + reach, pair[0][1].max(pair[1][1]) + reach];
            let c0 = ((lo[0] - min[0]) / cell).floor().max(0.0) as usize;
            let c1 = (((hi[0] - min[0]) / cell).floor() as usize).min(cols - 1);
            let r0 = ((lo[1] - min[1]) / cell).floor().max(0.0) as usize;
            let r1 = (((hi[1] - min[1]) / cell).floor() as usize).min(rows - 1);
            for row in r0..=r1 {
                for col in c0..=c1 {
                    buckets[row * cols + col].push(segment as u32);
                }
            }
        }
        Self { points: dense, arc, cell, origin: min, cols, rows, buckets }
    }

    pub fn length(&self) -> f32 {
        self.arc.last().copied().unwrap_or(0.0)
    }

    /// Point at arc length `s` (clamped).
    pub fn at(&self, s: f32) -> P2 {
        let s = s.clamp(0.0, self.length());
        let i = self.arc.partition_point(|a| *a < s).clamp(1, self.points.len().max(2) - 1);
        let (a, b) = (self.points[i - 1], self.points[i]);
        let span = self.arc[i] - self.arc[i - 1];
        let t = if span > 0.0 { (s - self.arc[i - 1]) / span } else { 0.0 };
        [lerp(a[0], b[0], t), lerp(a[1], b[1], t)]
    }

    /// Closest point within the build `reach`, or `None`.
    pub fn closest(&self, p: P2) -> Option<Closest> {
        let col = ((p[0] - self.origin[0]) / self.cell).floor();
        let row = ((p[1] - self.origin[1]) / self.cell).floor();
        if col < 0.0 || row < 0.0 || col as usize >= self.cols || row as usize >= self.rows {
            return None;
        }
        let bucket = &self.buckets[row as usize * self.cols + col as usize];
        let mut best: Option<(f32, usize, f32)> = None;
        for segment in bucket {
            let i = *segment as usize;
            let (t, d) = segment_closest(self.points[i], self.points[i + 1], p);
            if best.is_none_or(|(bd, _, _)| d < bd) {
                best = Some((d, i, t));
            }
        }
        best.map(|(d, i, t)| {
            let (a, b) = (self.points[i], self.points[i + 1]);
            let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            Closest { s: lerp(self.arc[i], self.arc[i + 1], t), d, side: cross.signum() }
        })
    }

    /// Brute-force closest point (tests and small lines).
    pub fn closest_brute(&self, p: P2) -> Closest {
        let mut best = (f32::MAX, 0, 0.0);
        for (i, pair) in self.points.windows(2).enumerate() {
            let (t, d) = segment_closest(pair[0], pair[1], p);
            if d < best.0 {
                best = (d, i, t);
            }
        }
        let (a, b) = (self.points[best.1], self.points[best.1 + 1]);
        let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        Closest { s: lerp(self.arc[best.1], self.arc[best.1 + 1], best.2), d: best.0, side: cross.signum() }
    }
}

/// Signed distance to a closed polygon (negative inside).
pub fn polygon_sdf(polygon: &[P2], p: P2) -> f32 {
    let mut d = f32::MAX;
    let mut inside = false;
    let n = polygon.len();
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        d = d.min(segment_closest(a, b, p).1);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    if inside { -d } else { d }
}

/// Signed distance to a rounded rectangle centred at `c` with half extents `h` and corner radius `r`.
pub fn rounded_rect_sdf(c: P2, h: P2, r: f32, p: P2) -> f32 {
    let q = [(p[0] - c[0]).abs() - h[0] + r, (p[1] - c[1]).abs() - h[1] + r];
    let outside = (q[0].max(0.0).powi(2) + q[1].max(0.0).powi(2)).sqrt();
    outside + q[0].max(q[1]).min(0.0) - r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_query_matches_brute_force() {
        let line =
            Polyline::new(&catmull_rom(&[[0.0, 0.0], [100.0, 50.0], [150.0, 200.0], [60.0, 300.0]], 8), 1.0, 80.0);
        let mut state = 12345u32;
        let mut next = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1u32 << 24) as f32
        };
        for _ in 0..2000 {
            let p = [next() * 300.0 - 50.0, next() * 400.0 - 50.0];
            let brute = line.closest_brute(p);
            if brute.d > 79.0 {
                continue;
            }
            let fast = line.closest(p).expect("within reach");
            assert!((fast.d - brute.d).abs() < 1e-3, "{p:?}: {fast:?} vs {brute:?}");
        }
    }

    #[test]
    fn arc_length_and_point_at() {
        let line = Polyline::new(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], 1.0, 5.0);
        assert!((line.length() - 20.0).abs() < 1e-4);
        let p = line.at(15.0);
        assert!((p[0] - 10.0).abs() < 1e-4 && (p[1] - 5.0).abs() < 1e-4);
        let c = line.closest([5.0, 2.0]).unwrap();
        assert!((c.s - 5.0).abs() < 1e-4 && (c.d - 2.0).abs() < 1e-4);
    }

    #[test]
    fn signed_distances() {
        let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert!((polygon_sdf(&square, [5.0, 5.0]) + 5.0).abs() < 1e-4);
        assert!((polygon_sdf(&square, [15.0, 5.0]) - 5.0).abs() < 1e-4);
        assert!((rounded_rect_sdf([0.0, 0.0], [10.0, 5.0], 2.0, [0.0, 0.0]) + 5.0).abs() < 1e-4);
        assert!((rounded_rect_sdf([0.0, 0.0], [10.0, 5.0], 2.0, [13.0, 0.0]) - 3.0).abs() < 1e-4);
        assert!(smootherstep(0.0, 1.0, 0.5) == 0.5 && smootherstep(0.0, 1.0, 2.0) == 1.0);
    }
}
