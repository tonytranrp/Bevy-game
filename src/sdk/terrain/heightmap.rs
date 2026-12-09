//! The [`Heightmap`] asset: a square f32 grid of heights in metres, plus its layout.
//!
//! Terrain-local space (what every terrain module uses): the grid is centred on the
//! terrain root, X right, Z towards the camera, Y up. Sample `(col, row)` sits at
//! `x = -size/2 + col * spacing`, `z = -size/2 + row * spacing` (row = +Z, as in
//! `utils::math::heightfield`). Rapier's heightfield uses the same centring.

use std::sync::Arc;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::utils::math::cast::{f32_to_u32_saturating, u32_to_f32};
use crate::utils::math::heightfield::{self, GridSpec};

/// Shape and height range of a heightmap (also the `.r16` sidecar file format).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HeightmapLayout {
    /// Samples per side (at least 2).
    pub samples: u32,
    /// Side length in metres.
    pub size_m: f32,
    /// Height (m) of the lowest quantised value.
    pub height_min_m: f32,
    /// Height (m) of the highest quantised value.
    pub height_max_m: f32,
}

/// Why a heightmap is rejected.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum HeightmapError {
    /// Bad layout numbers.
    #[error("invalid heightmap layout: {0}")]
    Layout(String),
    /// Wrong number of heights or bytes.
    #[error("heightmap data holds {found} values, expected {expected}")]
    Length { expected: usize, found: usize },
    /// A height is NaN or infinite.
    #[error("heightmap has a non-finite height at index {0}")]
    NonFinite(usize),
}

impl HeightmapLayout {
    /// Checks the numbers (samples >= 2, positive size, increasing finite range).
    pub fn validate(&self) -> Result<(), HeightmapError> {
        if self.samples < 2 {
            return Err(HeightmapError::Layout(format!("samples {} < 2", self.samples)));
        }
        if !(self.size_m.is_finite() && self.size_m > 0.0) {
            return Err(HeightmapError::Layout(format!("size_m {} must be positive", self.size_m)));
        }
        if !(self.height_min_m.is_finite() && self.height_max_m.is_finite() && self.height_max_m > self.height_min_m) {
            return Err(HeightmapError::Layout(format!(
                "height range {}..{} must be finite and increasing",
                self.height_min_m, self.height_max_m
            )));
        }
        Ok(())
    }

    /// The grid shape.
    pub fn grid(&self) -> GridSpec {
        GridSpec { samples: self.samples, size_m: self.size_m }
    }
}

/// A loaded height grid (cheap to clone: the heights are shared).
#[derive(Asset, TypePath, Debug, Clone)]
pub struct Heightmap {
    layout: HeightmapLayout,
    heights: Arc<[f32]>,
}

#[expect(
    dead_code,
    reason = "terrain toolkit API (CLAUDE.md, Terrain and sky): for region loading, foliage and gameplay"
)]
impl Heightmap {
    /// Wraps heights (row-major, row = +Z, metres); checks layout, count and finiteness.
    pub fn new(layout: HeightmapLayout, heights: Vec<f32>) -> Result<Self, HeightmapError> {
        layout.validate()?;
        let expected = layout.grid().sample_count();
        if heights.len() != expected {
            return Err(HeightmapError::Length { expected, found: heights.len() });
        }
        if let Some(index) = heights.iter().position(|h| !h.is_finite()) {
            return Err(HeightmapError::NonFinite(index));
        }
        Ok(Self { layout, heights: heights.into() })
    }

    /// Decodes a `.r16` file: little-endian `u16`, row-major; 0 = `height_min_m`,
    /// 65535 = `height_max_m`.
    pub fn from_r16(layout: HeightmapLayout, bytes: &[u8]) -> Result<Self, HeightmapError> {
        layout.validate()?;
        let expected = layout.grid().sample_count();
        if bytes.len() != expected * 2 {
            return Err(HeightmapError::Length { expected: expected * 2, found: bytes.len() });
        }
        let step = (layout.height_max_m - layout.height_min_m) / 65535.0;
        // The length check above leaves no odd byte over.
        let (pairs, _) = bytes.as_chunks::<2>();
        let heights =
            pairs.iter().map(|&pair| layout.height_min_m + f32::from(u16::from_le_bytes(pair)) * step).collect();
        Self::new(layout, heights)
    }

    /// Same heights over another side length (the terrain descriptor's size override).
    pub fn with_size(&self, size_m: f32) -> Result<Self, HeightmapError> {
        let layout = HeightmapLayout { size_m, ..self.layout };
        layout.validate()?;
        Ok(Self { layout, heights: self.heights.clone() })
    }

    /// Shape and range.
    pub fn layout(&self) -> HeightmapLayout {
        self.layout
    }

    /// Samples per side.
    pub fn samples(&self) -> u32 {
        self.layout.samples
    }

    /// Side length (m).
    pub fn size_m(&self) -> f32 {
        self.layout.size_m
    }

    /// Metres between samples.
    pub fn spacing(&self) -> f32 {
        self.layout.grid().spacing()
    }

    /// The heights (row-major, row = +Z).
    pub fn heights(&self) -> &[f32] {
        &self.heights
    }

    /// Shared handle to the heights (for worker tasks).
    pub fn shared_heights(&self) -> Arc<[f32]> {
        self.heights.clone()
    }

    /// Height of sample `(col, row)` (clamped to the grid).
    pub fn sample(&self, col: u32, row: u32) -> f32 {
        heightfield::sample_clamped(&self.heights, self.layout.samples, i64::from(col), i64::from(row))
    }

    /// Terrain-local XZ of sample `(col, row)`.
    pub fn sample_position(&self, col: u32, row: u32) -> Vec2 {
        let half = self.layout.size_m * 0.5;
        let spacing = self.spacing();
        Vec2::new(-half + u32_to_f32(col) * spacing, -half + u32_to_f32(row) * spacing)
    }

    /// Continuous sample coordinates of a terrain-local XZ point (unclamped).
    pub fn local_to_sample(&self, local_xz: Vec2) -> Vec2 {
        (local_xz + Vec2::splat(self.layout.size_m * 0.5)) / self.spacing()
    }

    /// True if a terrain-local XZ point is over the grid (edges included).
    pub fn contains_local(&self, local_xz: Vec2) -> bool {
        let half = self.layout.size_m * 0.5;
        local_xz.x.abs() <= half && local_xz.y.abs() <= half && local_xz.is_finite()
    }

    /// Height on the triangulated surface (same as the LOD 0 mesh and the collider) at a
    /// terrain-local XZ point; `None` outside the grid.
    pub fn height_at_local(&self, local_xz: Vec2) -> Option<f32> {
        if !self.contains_local(local_xz) {
            return None;
        }
        let s = self.local_to_sample(local_xz);
        Some(heightfield::triangulated(&self.heights, self.layout.samples, s.x, s.y))
    }

    /// Smooth surface normal (the mesh's shading normal, bilinear between samples) at a
    /// terrain-local XZ point; `None` outside the grid.
    pub fn normal_at_local(&self, local_xz: Vec2) -> Option<Vec3> {
        if !self.contains_local(local_xz) {
            return None;
        }
        let s = self.local_to_sample(local_xz);
        let last = self.layout.samples - 1;
        let (c0, r0) = (f32_to_u32_saturating(s.x.floor()).min(last), f32_to_u32_saturating(s.y.floor()).min(last));
        let (c1, r1) = ((c0 + 1).min(last), (r0 + 1).min(last));
        let (fx, fz) = (s.x - u32_to_f32(c0), s.y - u32_to_f32(r0));
        let n = |c, r| {
            Vec3::from_array(heightfield::normal_at_sample(&self.heights, self.layout.samples, self.spacing(), c, r))
        };
        let top = n(c0, r0).lerp(n(c1, r0), fx);
        let bottom = n(c0, r1).lerp(n(c1, r1), fx);
        Some(top.lerp(bottom, fz).normalize_or(Vec3::Y))
    }

    /// Smooth normal at sample `(col, row)` (central differences).
    pub fn sample_normal(&self, col: u32, row: u32) -> Vec3 {
        Vec3::from_array(heightfield::normal_at_sample(&self.heights, self.layout.samples, self.spacing(), col, row))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    fn layout(samples: u32) -> HeightmapLayout {
        HeightmapLayout { samples, size_m: u32_to_f32(samples - 1) * 2.0, height_min_m: -10.0, height_max_m: 100.0 }
    }

    #[test]
    fn validation_errors() {
        assert!(matches!(
            Heightmap::new(layout(3), vec![0.0; 8]),
            Err(HeightmapError::Length { expected: 9, found: 8 })
        ));
        let mut heights = vec![0.0; 9];
        heights[4] = f32::NAN;
        assert_eq!(Heightmap::new(layout(3), heights).err(), Some(HeightmapError::NonFinite(4)));
        for bad in [
            HeightmapLayout { samples: 1, ..layout(3) },
            HeightmapLayout { size_m: -1.0, ..layout(3) },
            HeightmapLayout { height_max_m: -10.0, ..layout(3) },
            HeightmapLayout { height_min_m: f32::NAN, ..layout(3) },
        ] {
            assert!(matches!(bad.validate(), Err(HeightmapError::Layout(_))), "{bad:?}");
        }
        assert!(matches!(
            Heightmap::from_r16(layout(3), &[0; 17]),
            Err(HeightmapError::Length { expected: 18, found: 17 })
        ));
    }

    #[test]
    fn r16_decoding_and_positions() {
        let mut bytes = Vec::new();
        for value in [0u16, 65535, 32768, 1, 2, 3, 4, 5, 6] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let map = Heightmap::from_r16(layout(3), &bytes).expect("valid");
        assert_exact_eq!(map.sample(0, 0), -10.0);
        assert_exact_eq!(map.sample(1, 0), 100.0);
        assert!((map.sample(2, 0) - (-10.0 + 110.0 * 32768.0 / 65535.0)).abs() < 1e-4);
        assert_exact_eq!(map.spacing(), 2.0);
        assert_eq!(map.sample_position(0, 0), Vec2::new(-2.0, -2.0));
        assert_eq!(map.sample_position(2, 1), Vec2::new(2.0, 0.0));
        assert_eq!(map.local_to_sample(Vec2::new(2.0, 0.0)), Vec2::new(2.0, 1.0));
        assert!(map.contains_local(Vec2::new(2.0, -2.0)));
        assert!(!map.contains_local(Vec2::new(2.01, 0.0)));
        assert_eq!(map.height_at_local(Vec2::new(-2.0, -2.0)), Some(-10.0));
        assert_eq!(map.height_at_local(Vec2::new(3.0, 0.0)), None);
        let resized = map.with_size(40.0).expect("resized");
        assert_exact_eq!(resized.spacing(), 20.0);
        assert!(map.with_size(0.0).is_err());
    }

    #[test]
    fn flat_normals_point_up() {
        let map = Heightmap::new(layout(4), vec![7.0; 16]).expect("valid");
        assert_eq!(map.normal_at_local(Vec2::new(0.3, -1.7)), Some(Vec3::Y));
        assert_eq!(map.sample_normal(3, 3), Vec3::Y);
        assert_eq!(map.normal_at_local(Vec2::new(100.0, 0.0)), None);
    }
}
