//! A square scalar field over the region (row-major, row = +Z, column = +X, centred on the origin) and the
//! row-parallel helper every stage uses. Each sample is computed independently, so the thread count never
//! changes the result.

use super::geom::P2;

/// Samples per side and spacing of a region grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    pub samples: usize,
    pub size_m: f32,
}

impl Shape {
    pub fn spacing(self) -> f32 {
        self.size_m / (self.samples - 1) as f32
    }

    /// World position of a sample.
    pub fn world(self, col: usize, row: usize) -> P2 {
        let half = self.size_m * 0.5;
        [col as f32 * self.spacing() - half, row as f32 * self.spacing() - half]
    }

    /// Nearest sample to a world position (clamped).
    pub fn cell(self, p: P2) -> (usize, usize) {
        let half = self.size_m * 0.5;
        let to = |v: f32| (((v + half) / self.spacing()).round().max(0.0) as usize).min(self.samples - 1);
        (to(p[0]), to(p[1]))
    }

    pub fn count(self) -> usize {
        self.samples * self.samples
    }
}

/// Threads used by the row-parallel stages.
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 32)
}

/// Fills `out` (one value per sample) with `f(col, row, world)`, rows split across threads.
pub fn par_fill<T: Send, F>(shape: Shape, out: &mut [T], f: F)
where
    F: Fn(usize, usize, P2) -> T + Sync,
{
    let samples = shape.samples;
    let rows_per_thread = samples.div_ceil(threads()).max(1);
    std::thread::scope(|scope| {
        for (block, rows) in out.chunks_mut(rows_per_thread * samples).enumerate() {
            let f = &f;
            scope.spawn(move || {
                for (local, row_out) in rows.chunks_mut(samples).enumerate() {
                    let row = block * rows_per_thread + local;
                    for (col, value) in row_out.iter_mut().enumerate() {
                        *value = f(col, row, shape.world(col, row));
                    }
                }
            });
        }
    });
}

/// Like [`par_fill`], but `f` also gets the current value to update.
pub fn par_update<T: Send, F>(shape: Shape, values: &mut [T], f: F)
where
    F: Fn(usize, usize, P2, &mut T) + Sync,
{
    let samples = shape.samples;
    let rows_per_thread = samples.div_ceil(threads()).max(1);
    std::thread::scope(|scope| {
        for (block, rows) in values.chunks_mut(rows_per_thread * samples).enumerate() {
            let f = &f;
            scope.spawn(move || {
                for (local, row_values) in rows.chunks_mut(samples).enumerate() {
                    let row = block * rows_per_thread + local;
                    for (col, value) in row_values.iter_mut().enumerate() {
                        f(col, row, shape.world(col, row), value);
                    }
                }
            });
        }
    });
}

/// Bilinear sample of a field at a world position (clamped to the grid).
pub fn sample(shape: Shape, field: &[f32], p: P2) -> f32 {
    let half = shape.size_m * 0.5;
    let max = (shape.samples - 1) as f32;
    let fx = ((p[0] + half) / shape.spacing()).clamp(0.0, max);
    let fz = ((p[1] + half) / shape.spacing()).clamp(0.0, max);
    let (c0, r0) = (fx.floor() as usize, fz.floor() as usize);
    let (c1, r1) = ((c0 + 1).min(shape.samples - 1), (r0 + 1).min(shape.samples - 1));
    let (tx, tz) = (fx - c0 as f32, fz - r0 as f32);
    let at = |c: usize, r: usize| field[r * shape.samples + c];
    let top = at(c0, r0) + (at(c1, r0) - at(c0, r0)) * tx;
    let bottom = at(c0, r1) + (at(c1, r1) - at(c0, r1)) * tx;
    top + (bottom - top) * tz
}

/// Slope in degrees at a sample (central differences).
pub fn slope_deg(shape: Shape, field: &[f32], col: usize, row: usize) -> f32 {
    let n = shape.samples;
    let at = |c: usize, r: usize| field[r * n + c];
    let (c0, c1) = (col.saturating_sub(1), (col + 1).min(n - 1));
    let (r0, r1) = (row.saturating_sub(1), (row + 1).min(n - 1));
    let dx = (at(c1, row) - at(c0, row)) / ((c1 - c0).max(1) as f32 * shape.spacing());
    let dz = (at(col, r1) - at(col, r0)) / ((r1 - r0).max(1) as f32 * shape.spacing());
    (dx * dx + dz * dz).sqrt().atan().to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_and_cell_round_trip_and_parallel_fill_is_ordered() {
        let shape = Shape { samples: 129, size_m: 128.0 };
        assert_eq!(shape.world(0, 0), [-64.0, -64.0]);
        assert_eq!(shape.cell([0.0, 0.0]), (64, 64));
        let mut out = vec![0.0f32; shape.count()];
        par_fill(shape, &mut out, |col, row, _| (row * 1000 + col) as f32);
        assert_eq!(out[129 * 5 + 7], 5007.0);
        let plane: Vec<f32> = (0..shape.count()).map(|i| (i % 129) as f32).collect();
        assert!((sample(shape, &plane, [0.5, 3.0]) - 64.5).abs() < 1e-4);
        assert!((slope_deg(shape, &plane, 10, 10) - 45.0).abs() < 1e-3);
    }
}
