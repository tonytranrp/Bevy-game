//! Erosion: droplet hydraulic erosion (Beyer 2015 / Lague 2019 with the two fixes from Lague's issue #15:
//! speed `sqrt(max(0, v^2 - dh * g))`, brush centred on the droplet's fractional position) and thermal
//! talus relaxation.
//!
//! Determinism: droplet starts come from a counter hash (`splitmix64(seed, pass, tile, i)`), never a shared
//! RNG stream; tiles of 256 cells run in four phases (2 x 2 colouring) on a local copy padded by the
//! droplet reach, and same-phase tiles never overlap, so the result does not depend on the thread count.
//! The thermal pass is Jacobi (outflow computed first, inflow gathered), fully parallel and exact.

use super::field::{Shape, threads};
use super::recipe::Erosion;

const TILE: usize = 256;

/// SplitMix64 finaliser of a counter (the droplet RNG).
pub fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn unit01(x: u64) -> f32 {
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// What a pass changed (metres).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ErosionStats {
    pub eroded_m3: f64,
    pub deposited_m3: f64,
    pub max_change_m: f32,
    pub mean_change_m: f32,
}

/// A tile's working copy: `origin` = global (col, row) of local (0, 0).
struct Local {
    origin: (usize, usize),
    w: usize,
    h: usize,
    heights: Vec<f32>,
    /// The heights as copied in (cells the droplets never touched are not written back: no rounding noise).
    original: Vec<f32>,
    mask: Vec<f32>,
}

impl Local {
    fn at(&self, c: usize, r: usize) -> f32 {
        self.heights[r * self.w + c]
    }

    /// Height and gradient at a fractional position (bilinear).
    fn height_gradient(&self, x: f32, y: f32) -> (f32, f32, f32) {
        let (c, r) = (x as usize, y as usize);
        let (u, v) = (x - c as f32, y - r as f32);
        let (nw, ne, sw, se) = (self.at(c, r), self.at(c + 1, r), self.at(c, r + 1), self.at(c + 1, r + 1));
        let gx = (ne - nw) * (1.0 - v) + (se - sw) * v;
        let gy = (sw - nw) * (1.0 - u) + (se - ne) * u;
        let height = nw * (1.0 - u) * (1.0 - v) + ne * u * (1.0 - v) + sw * (1.0 - u) * v + se * u * v;
        (height, gx, gy)
    }
}

/// Runs one droplet on a tile copy (heights already divided by the height scale).
fn droplet(local: &mut Local, params: &Erosion, start: (f32, f32), stats: &mut (f64, f64)) {
    let (mut x, mut y) = start;
    let (mut dx, mut dy) = (0.0f32, 0.0f32);
    let (mut speed, mut water, mut sediment) = (1.0f32, 1.0f32, 0.0f32);
    let radius = params.radius as i64;
    let limit_x = (local.w - 2) as f32;
    let limit_y = (local.h - 2) as f32;
    for _ in 0..params.lifetime {
        let (old_h, gx, gy) = local.height_gradient(x, y);
        dx = dx * params.inertia - gx * (1.0 - params.inertia);
        dy = dy * params.inertia - gy * (1.0 - params.inertia);
        let length = (dx * dx + dy * dy).sqrt();
        if length < 1e-9 {
            break;
        }
        dx /= length;
        dy /= length;
        let (old_x, old_y) = (x, y);
        x += dx;
        y += dy;
        if !(x >= 1.0 && y >= 1.0 && x < limit_x && y < limit_y) {
            break;
        }
        let (new_h, _, _) = local.height_gradient(x, y);
        let dh = new_h - old_h;
        let capacity = (-dh).max(params.min_slope) * speed * water * params.capacity;
        if sediment > capacity || dh > 0.0 {
            let amount = if dh > 0.0 { dh.min(sediment) } else { (sediment - capacity) * params.deposit };
            sediment -= amount;
            let (c, r) = (old_x as usize, old_y as usize);
            let (u, v) = (old_x - c as f32, old_y - r as f32);
            for (cc, rr, w) in [
                (c, r, (1.0 - u) * (1.0 - v)),
                (c + 1, r, u * (1.0 - v)),
                (c, r + 1, (1.0 - u) * v),
                (c + 1, r + 1, u * v),
            ] {
                let i = rr * local.w + cc;
                local.heights[i] += amount * w;
            }
            stats.1 += f64::from(amount);
        } else {
            let wanted = ((capacity - sediment) * params.erode).min(-dh);
            // Brush centred on the fractional old position.
            let (cx, cy) = (old_x.round() as i64, old_y.round() as i64);
            let mut cells = [(0usize, 0.0f32); 64];
            let mut count = 0;
            let mut total = 0.0f32;
            for ry in -radius..=radius {
                for rx in -radius..=radius {
                    let (c, r) = (cx + rx, cy + ry);
                    if c < 0 || r < 0 || c as usize >= local.w || r as usize >= local.h || count >= cells.len() {
                        continue;
                    }
                    let d = ((c as f32 - old_x).powi(2) + (r as f32 - old_y).powi(2)).sqrt();
                    let w = (params.radius as f32 - d).max(0.0);
                    if w > 0.0 {
                        let i = r as usize * local.w + c as usize;
                        cells[count] = (i, w * local.mask[i]);
                        total += w;
                        count += 1;
                    }
                }
            }
            if total > 0.0 {
                let mut taken = 0.0f32;
                for (i, w) in &cells[..count] {
                    let amount = wanted * w / total;
                    let amount = amount.min(local.heights[*i].max(0.0));
                    local.heights[*i] -= amount;
                    taken += amount;
                }
                sediment += taken;
                stats.0 += f64::from(taken);
            }
        }
        speed = (speed * speed - dh * params.gravity).max(0.0).sqrt();
        water *= 1.0 - params.evaporate;
    }
}

/// Droplet erosion over `heights` (metres), with `mask` (0..1, 0 = never eroded) per sample.
pub fn droplets(
    shape: Shape,
    heights: &mut [f32],
    mask: &[f32],
    params: &Erosion,
    seed: i32,
    pass: u64,
) -> ErosionStats {
    let n = shape.samples;
    let reach = params.lifetime as usize + params.radius as usize + 2;
    let tiles = n.div_ceil(TILE);
    let scale = params.height_scale_m.max(1e-3);
    let before = heights.to_vec();
    let mut totals = (0.0f64, 0.0f64);
    for phase in 0..4usize {
        let list: Vec<(usize, usize)> = (0..tiles)
            .flat_map(|ty| (0..tiles).map(move |tx| (tx, ty)))
            .filter(|(tx, ty)| (tx % 2) + 2 * (ty % 2) == phase)
            .collect();
        let snapshot: &[f32] = heights;
        let results: Vec<(Local, (f64, f64))> = std::thread::scope(|scope| {
            let chunk = list.len().div_ceil(threads()).max(1);
            let handles: Vec<_> = list
                .chunks(chunk)
                .map(|tiles_of_thread| {
                    scope.spawn(move || {
                        tiles_of_thread
                            .iter()
                            .map(|(tx, ty)| {
                                let (c0, r0) = ((tx * TILE).saturating_sub(reach), (ty * TILE).saturating_sub(reach));
                                let (c1, r1) = (((tx + 1) * TILE + reach).min(n), ((ty + 1) * TILE + reach).min(n));
                                let (w, h) = (c1 - c0, r1 - r0);
                                let mut local = Local {
                                    origin: (c0, r0),
                                    w,
                                    h,
                                    heights: vec![0.0; w * h],
                                    original: Vec::new(),
                                    mask: vec![0.0; w * h],
                                };
                                for r in 0..h {
                                    for c in 0..w {
                                        local.heights[r * w + c] = snapshot[(r0 + r) * n + c0 + c] / scale;
                                        local.mask[r * w + c] = mask[(r0 + r) * n + c0 + c];
                                    }
                                }
                                local.original = local.heights.clone();
                                let tile_cells = (TILE.min(n - tx * TILE) * TILE.min(n - ty * TILE)) as f32;
                                let count = (tile_cells * params.droplets_per_cell) as u64;
                                let tile_id = (ty * tiles + tx) as u64;
                                let mut stats = (0.0, 0.0);
                                for i in 0..count {
                                    let key = (seed as u64) ^ (pass << 56) ^ (tile_id << 40) ^ i;
                                    let a = splitmix64(key);
                                    let b = splitmix64(a);
                                    let sx = (tx * TILE) as f32 + unit01(a) * TILE as f32 - c0 as f32;
                                    let sy = (ty * TILE) as f32 + unit01(b) * TILE as f32 - r0 as f32;
                                    if sx >= 1.0 && sy >= 1.0 && sx < (w - 2) as f32 && sy < (h - 2) as f32 {
                                        droplet(&mut local, params, (sx, sy), &mut stats);
                                    }
                                }
                                (local, stats)
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles.into_iter().flat_map(|handle| handle.join().unwrap_or_default()).collect()
        });
        for (local, stats) in results {
            totals.0 += stats.0;
            totals.1 += stats.1;
            for r in 0..local.h {
                for c in 0..local.w {
                    let j = r * local.w + c;
                    if local.heights[j].to_bits() != local.original[j].to_bits() {
                        heights[(local.origin.1 + r) * n + local.origin.0 + c] = local.heights[j] * scale;
                    }
                }
            }
        }
    }
    let mut max_change = 0.0f32;
    let mut sum = 0.0f64;
    for (a, b) in heights.iter().zip(&before) {
        let change = (a - b).abs();
        max_change = max_change.max(change);
        sum += f64::from(change);
    }
    let cell = f64::from(shape.spacing() * shape.spacing()) * f64::from(scale);
    ErosionStats {
        eroded_m3: totals.0 * cell,
        deposited_m3: totals.1 * cell,
        max_change_m: max_change,
        mean_change_m: (sum / heights.len() as f64) as f32,
    }
}

/// Thermal talus: material above `talus_deg` (per cell distance) slides to lower neighbours; cells steeper
/// than 50 deg count as rock and use 60 deg. `mask` 0 = untouched.
pub fn thermal(shape: Shape, heights: &mut [f32], mask: &[f32], params: &Erosion) {
    let n = shape.samples;
    let spacing = shape.spacing();
    let soil = params.talus_deg.to_radians().tan();
    let rock = 60f32.to_radians().tan();
    let neighbours: [(i64, i64, f32); 8] = [
        (-1, 0, 1.0),
        (1, 0, 1.0),
        (0, -1, 1.0),
        (0, 1, 1.0),
        (-1, -1, 1.414),
        (1, -1, 1.414),
        (-1, 1, 1.414),
        (1, 1, 1.414),
    ];
    let excess_of = |h: &[f32], c: usize, r: usize, nc: usize, nr: usize, d: f32| -> f32 {
        let here = h[r * n + c];
        let slope_limit = {
            let steep = (h[r * n + c] - h[nr * n + nc]).abs() / (d * spacing) > 50f32.to_radians().tan();
            if steep { rock } else { soil }
        };
        (here - h[nr * n + nc] - slope_limit * d * spacing).max(0.0)
    };
    for _ in 0..params.thermal_iterations {
        let snapshot = heights.to_vec();
        // Outflow per cell: (amount, total excess).
        let mut out = vec![(0.0f32, 0.0f32); n * n];
        super::field::par_fill(shape, &mut out, |c, r, _| {
            let mut total = 0.0f32;
            let mut max = 0.0f32;
            for (dc, dr, d) in neighbours {
                let (nc, nr) = (c as i64 + dc, r as i64 + dr);
                if nc < 0 || nr < 0 || nc as usize >= n || nr as usize >= n {
                    continue;
                }
                let e = excess_of(&snapshot, c, r, nc as usize, nr as usize, d);
                total += e;
                max = max.max(e);
            }
            (params.thermal_rate * max * 0.5 * mask[r * n + c], total)
        });
        super::field::par_update(shape, heights, |c, r, _, h| {
            let (amount, _) = out[r * n + c];
            let mut delta = -amount;
            for (dc, dr, d) in neighbours {
                let (nc, nr) = (c as i64 + dc, r as i64 + dr);
                if nc < 0 || nr < 0 || nc as usize >= n || nr as usize >= n {
                    continue;
                }
                let (nc, nr) = (nc as usize, nr as usize);
                let (their_amount, their_total) = out[nr * n + nc];
                if their_amount > 0.0 && their_total > 0.0 {
                    let e = excess_of(&snapshot, nc, nr, c, r, d);
                    delta += their_amount * e / their_total;
                }
            }
            *h += delta;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> Erosion {
        Erosion {
            droplets_per_cell: 0.5,
            lifetime: 30,
            inertia: 0.05,
            capacity: 4.0,
            min_slope: 0.01,
            erode: 0.3,
            deposit: 0.3,
            evaporate: 0.02,
            gravity: 4.0,
            radius: 2,
            height_scale_m: 15.0,
            talus_deg: 35.0,
            thermal_iterations: 40,
            thermal_rate: 0.5,
        }
    }

    fn cone(shape: Shape, peak: f32, slope: f32) -> Vec<f32> {
        let mut h = vec![0.0; shape.count()];
        super::super::field::par_fill(shape, &mut h, |_, _, p| {
            (peak - slope * (p[0] * p[0] + p[1] * p[1]).sqrt()).max(0.0)
        });
        h
    }

    #[test]
    fn droplets_are_deterministic_and_finite() {
        let shape = Shape { samples: 257, size_m: 256.0 };
        let mask = vec![1.0; shape.count()];
        let mut a = cone(shape, 60.0, 0.5);
        let mut b = a.clone();
        let sa = droplets(shape, &mut a, &mask, &params(), 7, 0);
        let sb = droplets(shape, &mut b, &mask, &params(), 7, 0);
        assert_eq!(a, b);
        assert!(a.iter().all(|h| h.is_finite()));
        assert!(sa.eroded_m3 > 0.0 && sa == sb);
        assert!(sa.deposited_m3 <= sa.eroded_m3 * 1.0001 + 1e-6, "{sa:?}");
    }

    #[test]
    fn masked_cells_are_not_eroded() {
        let shape = Shape { samples: 129, size_m: 128.0 };
        let mask = vec![0.0; shape.count()];
        let mut h = cone(shape, 40.0, 0.6);
        let before = h.clone();
        droplets(shape, &mut h, &mask, &params(), 1, 0);
        assert!(h.iter().zip(&before).all(|(a, b)| a >= b), "only deposits where the mask is 0");
    }

    #[test]
    fn thermal_relaxes_a_steep_soil_cone_toward_the_talus_angle() {
        let shape = Shape { samples: 129, size_m: 128.0 };
        let mask = vec![1.0; shape.count()];
        let mut h = cone(shape, 8.0, 1.0); // 45 deg, an 8 m flank
        let volume: f32 = h.iter().sum();
        thermal(shape, &mut h, &mask, &Erosion { thermal_iterations: 150, ..params() });
        let after: f32 = h.iter().sum();
        assert!((after - volume).abs() / volume < 1e-3, "mass kept ({volume} -> {after})");
        let max_slope = (1..20).map(|r| super::super::field::slope_deg(shape, &h, 64 + r, 64)).fold(0.0f32, f32::max);
        assert!(max_slope < 44.0, "slope relaxed ({max_slope})");
    }
}
