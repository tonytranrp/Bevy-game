//! Vertex data as named `f32` streams (one per glTF attribute) plus a triangle index list. Joint indices are
//! kept as `f32` too (exact below 2^24), so remapping, compaction and concatenation treat every attribute the
//! same way and none can be forgotten.

use std::collections::BTreeMap;

/// A glTF vertex attribute this tool understands (others make the input unsupported).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Semantic {
    Position,
    Normal,
    Tangent,
    TexCoord(u32),
    Color(u32),
    Joints(u32),
    Weights(u32),
}

impl Semantic {
    /// Components per vertex.
    pub fn width(self) -> usize {
        match self {
            Self::Position | Self::Normal => 3,
            Self::TexCoord(_) => 2,
            Self::Tangent | Self::Color(_) | Self::Joints(_) | Self::Weights(_) => 4,
        }
    }

    /// The glTF attribute name.
    pub fn gltf_name(self) -> String {
        match self {
            Self::Position => "POSITION".to_owned(),
            Self::Normal => "NORMAL".to_owned(),
            Self::Tangent => "TANGENT".to_owned(),
            Self::TexCoord(set) => format!("TEXCOORD_{set}"),
            Self::Color(set) => format!("COLOR_{set}"),
            Self::Joints(set) => format!("JOINTS_{set}"),
            Self::Weights(set) => format!("WEIGHTS_{set}"),
        }
    }
}

/// One attribute's values, `width` floats per vertex.
#[derive(Debug, Clone, PartialEq)]
pub struct Stream {
    pub width: usize,
    pub data: Vec<f32>,
}

impl Stream {
    pub fn new(semantic: Semantic) -> Self {
        Self { width: semantic.width(), data: Vec::new() }
    }

    pub fn vertex(&self, index: usize) -> &[f32] {
        self.data.get(index * self.width..(index + 1) * self.width).unwrap_or(&[])
    }
}

/// Triangles with their vertex streams (`Position` is always present).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Geometry {
    pub streams: BTreeMap<Semantic, Stream>,
    pub indices: Vec<u32>,
}

impl Geometry {
    pub fn vertex_count(&self) -> usize {
        self.streams.get(&Semantic::Position).map_or(0, |stream| stream.data.len() / 3)
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn positions(&self) -> &[f32] {
        self.streams.get(&Semantic::Position).map_or(&[], |stream| stream.data.as_slice())
    }

    /// The attribute set (for grouping primitives that can share one vertex layout).
    pub fn signature(&self) -> Vec<Semantic> {
        self.streams.keys().copied().collect()
    }

    /// Keeps only the vertices the indices use, in first-use order (the vertex-fetch-optimal order of
    /// `meshopt_optimizeVertexFetchRemap`); every stream is remapped the same way.
    ///
    /// The remap is computed here: meshopt 0.7.0's `optimize_vertex_fetch_remap` wrapper truncates the table
    /// (indexed by OLD vertex) to the new vertex count, which silently maps late vertices to 0.
    pub fn compact(&mut self) {
        let count = self.vertex_count();
        let mut remap = vec![u32::MAX; count];
        let mut used = 0usize;
        for index in &self.indices {
            if let Some(slot) = remap.get_mut(*index as usize)
                && *slot == u32::MAX
            {
                *slot = u32::try_from(used).unwrap_or(u32::MAX);
                used += 1;
            }
        }
        for stream in self.streams.values_mut() {
            let mut data = vec![0.0; used * stream.width];
            for (old, new) in remap.iter().enumerate() {
                if *new == u32::MAX {
                    continue;
                }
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
        for index in &mut self.indices {
            *index = remap.get(*index as usize).copied().unwrap_or(0);
        }
    }

    /// Reorders triangles for the post-transform vertex cache, then compacts and reorders vertices for fetch.
    pub fn optimise(&mut self) {
        let count = self.vertex_count();
        if count == 0 || self.indices.is_empty() {
            return;
        }
        meshopt::optimize_vertex_cache_in_place(&mut self.indices, count);
        self.compact();
    }

    /// Appends `other` (same signature), offsetting its indices.
    pub fn append(&mut self, other: &Geometry) {
        let offset = u32::try_from(self.vertex_count()).unwrap_or(u32::MAX);
        for (semantic, stream) in &other.streams {
            self.streams
                .entry(*semantic)
                .or_insert_with(|| Stream::new(*semantic))
                .data
                .extend_from_slice(&stream.data);
        }
        self.indices.extend(other.indices.iter().map(|index| index + offset));
    }

    /// Axis-aligned bounds of the positions the indices use: `(min, max)`.
    pub fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        let positions = self.positions();
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let mut any = false;
        for index in &self.indices {
            let base = *index as usize * 3;
            let Some(point) = positions.get(base..base + 3) else { continue };
            any = true;
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        any.then_some((min, max))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad() -> Geometry {
        let mut geometry = Geometry::default();
        geometry.streams.insert(
            Semantic::Position,
            Stream { width: 3, data: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 9.0, 9.0, 9.0] },
        );
        geometry.streams.insert(
            Semantic::TexCoord(0),
            Stream { width: 2, data: vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 5.0, 5.0] },
        );
        geometry.indices = vec![0, 1, 2, 0, 2, 3];
        geometry
    }

    #[test]
    fn compact_drops_unused_vertices_and_keeps_streams_aligned() {
        let mut geometry = quad();
        geometry.indices = vec![2, 3, 0];
        geometry.compact();
        assert_eq!(geometry.vertex_count(), 3);
        assert_eq!(geometry.streams[&Semantic::TexCoord(0)].data.len(), 6);
        for (corner, index) in geometry.indices.iter().enumerate() {
            let position = geometry.streams[&Semantic::Position].vertex(*index as usize);
            let uv = geometry.streams[&Semantic::TexCoord(0)].vertex(*index as usize);
            // In the quad, uv == position.xy for every corner.
            assert_eq!(&position[..2], uv, "corner {corner}");
        }
    }

    #[test]
    fn append_offsets_indices_and_bounds_ignore_unused_vertices() {
        let mut geometry = quad();
        assert_eq!(geometry.bounds(), Some(([0.0; 3], [1.0, 1.0, 0.0])));
        let other = quad();
        geometry.append(&other);
        assert_eq!(geometry.vertex_count(), 10);
        assert_eq!(&geometry.indices[6..], &[5, 6, 7, 5, 7, 8]);
        geometry.optimise();
        assert_eq!(geometry.vertex_count(), 8, "the two unused vertices are gone");
        assert_eq!(geometry.triangle_count(), 4);
    }
}
