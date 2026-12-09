//! Writes the output GLB: the source's node tree, skins (and optionally animations) copied through, the
//! de-duplicated materials / textures / images, and one new mesh + node + scene per level. The original mesh
//! nodes stay (names and hierarchy are untouched) but lose their mesh and skin.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::LodError;
use crate::geometry::{Geometry, Semantic};
use crate::glb::Glb;
use crate::materials::MaterialTable;

const FLOAT: u32 = 5126;
const UNSIGNED_BYTE: u32 = 5121;
const UNSIGNED_SHORT: u32 = 5123;
const UNSIGNED_INT: u32 = 5125;
const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;

/// One primitive of an output mesh.
#[derive(Debug, Clone)]
pub struct OutPrimitive {
    /// Output material index.
    pub material: Option<usize>,
    pub geometry: Geometry,
}

/// One output level.
#[derive(Debug, Clone)]
pub struct OutMesh {
    pub name: String,
    pub skin: Option<usize>,
    pub primitives: Vec<OutPrimitive>,
    /// Written to the mesh's `extras` (level parameters, measured error).
    pub extras: Value,
}

/// What to write.
pub struct Output<'a> {
    pub source: &'a Glb,
    pub scene_roots: &'a [usize],
    pub table: &'a MaterialTable,
    pub meshes: &'a [OutMesh],
    pub keep_animations: bool,
    pub asset_extras: Value,
}

#[derive(Default)]
struct Bin {
    data: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    /// Source buffer view -> output buffer view.
    view_map: HashMap<usize, usize>,
    /// Source accessor -> output accessor.
    accessor_map: HashMap<usize, usize>,
}

fn array<'a>(json: &'a Value, key: &str) -> &'a [Value] {
    json.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn as_index(value: Option<&Value>) -> Option<usize> {
    value.and_then(Value::as_u64).and_then(|index| usize::try_from(index).ok())
}

impl Bin {
    fn push_view(&mut self, bytes: &[u8], target: Option<u32>, stride: Option<&Value>) -> usize {
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
        let mut view = json!({"buffer": 0, "byteOffset": self.data.len(), "byteLength": bytes.len()});
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        if let Some(stride) = stride {
            view["byteStride"] = stride.clone();
        }
        self.data.extend_from_slice(bytes);
        self.views.push(view);
        self.views.len() - 1
    }

    fn copy_view(&mut self, source: &Glb, view: usize) -> Result<usize, LodError> {
        if let Some(out) = self.view_map.get(&view) {
            return Ok(*out);
        }
        let json = array(&source.json, "bufferViews")
            .get(view)
            .ok_or_else(|| LodError::Format(format!("no buffer view {view}")))?;
        let offset = as_index(json.get("byteOffset")).unwrap_or(0);
        let length = as_index(json.get("byteLength")).unwrap_or(0);
        let bytes = source
            .bin
            .get(offset..offset + length)
            .ok_or_else(|| LodError::Format(format!("buffer view {view} out of range")))?;
        let target = json.get("target").and_then(Value::as_u64).and_then(|t| u32::try_from(t).ok());
        let out = self.push_view(bytes, target, json.get("byteStride"));
        self.view_map.insert(view, out);
        Ok(out)
    }

    fn copy_accessor(&mut self, source: &Glb, accessor: usize) -> Result<usize, LodError> {
        if let Some(out) = self.accessor_map.get(&accessor) {
            return Ok(*out);
        }
        let mut json = array(&source.json, "accessors")
            .get(accessor)
            .cloned()
            .ok_or_else(|| LodError::Format(format!("no accessor {accessor}")))?;
        if let Some(view) = as_index(json.get("bufferView")) {
            json["bufferView"] = json!(self.copy_view(source, view)?);
        }
        if let Some(sparse) = json.get_mut("sparse") {
            for part in ["indices", "values"] {
                if let Some(view) = as_index(sparse.get(part).and_then(|p| p.get("bufferView"))) {
                    let out = self.copy_view(source, view)?;
                    sparse[part]["bufferView"] = json!(out);
                }
            }
        }
        self.accessors.push(json);
        let out = self.accessors.len() - 1;
        self.accessor_map.insert(accessor, out);
        Ok(out)
    }

    fn push_accessor(&mut self, bytes: &[u8], target: u32, component: u32, count: usize, kind: &str) -> usize {
        let view = self.push_view(bytes, Some(target), None);
        self.accessors.push(json!({"bufferView": view, "componentType": component, "count": count, "type": kind}));
        self.accessors.len() - 1
    }

    fn write_stream(&mut self, semantic: Semantic, geometry: &Geometry) -> Result<usize, LodError> {
        let stream =
            geometry.streams.get(&semantic).ok_or_else(|| LodError::Format(format!("missing {semantic:?}")))?;
        let count = geometry.vertex_count();
        let kind = match stream.width {
            2 => "VEC2",
            3 => "VEC3",
            _ => "VEC4",
        };
        if let Semantic::Joints(_) = semantic {
            let max = stream.data.iter().fold(0.0f32, |max, value| max.max(*value));
            if max < 256.0 {
                let bytes: Vec<u8> = stream.data.iter().map(|value| *value as u8).collect();
                return Ok(self.push_accessor(&bytes, ARRAY_BUFFER, UNSIGNED_BYTE, count, kind));
            }
            let bytes: Vec<u8> = stream.data.iter().flat_map(|value| (*value as u16).to_le_bytes()).collect();
            return Ok(self.push_accessor(&bytes, ARRAY_BUFFER, UNSIGNED_SHORT, count, kind));
        }
        if let Semantic::Weights(_) = semantic {
            // Normalised u16 (half the size of f32), each vertex's sum kept at exactly 65535.
            let bytes: Vec<u8> =
                stream.data.chunks_exact(4).flat_map(quantise_weights).flat_map(u16::to_le_bytes).collect();
            let accessor = self.push_accessor(&bytes, ARRAY_BUFFER, UNSIGNED_SHORT, count, kind);
            self.accessors[accessor]["normalized"] = json!(true);
            return Ok(accessor);
        }
        let bytes: Vec<u8> = stream.data.iter().flat_map(|value| value.to_le_bytes()).collect();
        let accessor = self.push_accessor(&bytes, ARRAY_BUFFER, FLOAT, count, kind);
        if semantic == Semantic::Position
            && let Some((min, max)) = position_range(&stream.data)
        {
            self.accessors[accessor]["min"] = json!(min);
            self.accessors[accessor]["max"] = json!(max);
        }
        Ok(accessor)
    }

    fn write_indices(&mut self, geometry: &Geometry) -> usize {
        let count = geometry.indices.len();
        if geometry.vertex_count() <= usize::from(u16::MAX) + 1 {
            let bytes: Vec<u8> = geometry.indices.iter().flat_map(|index| (*index as u16).to_le_bytes()).collect();
            self.push_accessor(&bytes, ELEMENT_ARRAY_BUFFER, UNSIGNED_SHORT, count, "SCALAR")
        } else {
            let bytes: Vec<u8> = geometry.indices.iter().flat_map(|index| index.to_le_bytes()).collect();
            self.push_accessor(&bytes, ELEMENT_ARRAY_BUFFER, UNSIGNED_INT, count, "SCALAR")
        }
    }
}

/// Four weights -> normalised u16 summing to exactly 65535 (the rounding rest goes to the largest weight).
pub fn quantise_weights(weights: &[f32]) -> [u16; 4] {
    let sum: f32 = weights.iter().map(|w| w.max(0.0)).sum();
    let mut out = [0u16; 4];
    if sum <= 0.0 {
        out[0] = u16::MAX;
        return out;
    }
    let mut total: i64 = 0;
    for (slot, weight) in out.iter_mut().zip(weights) {
        *slot = ((weight.max(0.0) / sum) * 65535.0).round().clamp(0.0, 65535.0) as u16;
        total += i64::from(*slot);
    }
    let largest = (0..4).max_by_key(|i| out[*i]).unwrap_or(0);
    let fixed = i64::from(out[largest]) + (65535 - total);
    out[largest] = u16::try_from(fixed.clamp(0, 65535)).unwrap_or(u16::MAX);
    out
}

/// Min / max over every vertex (POSITION accessors must carry them).
fn position_range(data: &[f32]) -> Option<([f32; 3], [f32; 3])> {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in data.chunks_exact(3) {
        for axis in 0..3 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    min[0].is_finite().then_some((min, max))
}

/// Builds the output GLB.
pub fn write(output: &Output) -> Result<Glb, LodError> {
    let source = output.source;
    let mut bin = Bin::default();
    let mut json = source.json.clone();
    let object = json.as_object_mut().ok_or_else(|| LodError::Format("glTF JSON is not an object".to_owned()))?;

    // Meshes.
    let mut meshes = Vec::new();
    for mesh in output.meshes {
        let mut primitives = Vec::new();
        for primitive in &mesh.primitives {
            let geometry = &primitive.geometry;
            if geometry.indices.is_empty() {
                continue;
            }
            let mut attributes = Map::new();
            for semantic in geometry.streams.keys() {
                attributes.insert(semantic.gltf_name(), json!(bin.write_stream(*semantic, geometry)?));
            }
            let indices = bin.write_indices(geometry);
            let mut out = json!({"attributes": attributes, "indices": indices, "mode": 4});
            if let Some(material) = primitive.material {
                out["material"] = json!(material);
            }
            primitives.push(out);
        }
        meshes.push(json!({"name": mesh.name, "primitives": primitives, "extras": mesh.extras}));
    }

    // Skins and animations (their accessors and views copied byte for byte).
    let mut skins = array(&source.json, "skins").to_vec();
    for skin in &mut skins {
        if let Some(accessor) = as_index(skin.get("inverseBindMatrices")) {
            skin["inverseBindMatrices"] = json!(bin.copy_accessor(source, accessor)?);
        }
    }
    let mut animations = Vec::new();
    if output.keep_animations {
        for animation in array(&source.json, "animations") {
            let mut animation = animation.clone();
            if let Some(samplers) = animation.get_mut("samplers").and_then(Value::as_array_mut) {
                for sampler in samplers {
                    for key in ["input", "output"] {
                        if let Some(accessor) = as_index(sampler.get(key)) {
                            sampler[key] = json!(bin.copy_accessor(source, accessor)?);
                        }
                    }
                }
            }
            animations.push(animation);
        }
    }

    // Images, samplers, textures, materials.
    let mut images = Vec::new();
    for image in &output.table.images {
        let mut out = array(&source.json, "images")
            .get(*image)
            .cloned()
            .ok_or_else(|| LodError::Format(format!("no image {image}")))?;
        if let Some(view) = as_index(out.get("bufferView")) {
            out["bufferView"] = json!(bin.copy_view(source, view)?);
        }
        images.push(out);
    }
    let samplers: Vec<Value> = output
        .table
        .samplers
        .iter()
        .filter_map(|sampler| array(&source.json, "samplers").get(*sampler).cloned())
        .collect();

    // Nodes: the source tree without meshes, plus one node per level.
    let mut nodes = array(&source.json, "nodes").to_vec();
    for node in &mut nodes {
        if let Some(node) = node.as_object_mut() {
            node.remove("mesh");
            node.remove("skin");
            node.remove("weights");
        }
    }
    let mut scenes = Vec::new();
    for (index, mesh) in output.meshes.iter().enumerate() {
        let mut node = json!({"name": mesh.name, "mesh": index});
        if let Some(skin) = mesh.skin {
            node["skin"] = json!(skin);
        }
        nodes.push(node);
        let mut roots: Vec<Value> = output.scene_roots.iter().map(|root| json!(root)).collect();
        roots.push(json!(nodes.len() - 1));
        scenes.push(json!({"name": mesh.name, "nodes": roots}));
    }

    let set = |object: &mut Map<String, Value>, key: &str, values: Vec<Value>| {
        if values.is_empty() {
            object.remove(key);
        } else {
            object.insert(key.to_owned(), Value::Array(values));
        }
    };
    set(object, "meshes", meshes);
    set(object, "nodes", nodes);
    set(object, "scenes", scenes);
    object.insert("scene".to_owned(), json!(0));
    set(object, "skins", skins);
    set(object, "animations", animations);
    set(object, "images", images);
    set(object, "samplers", samplers);
    set(object, "textures", output.table.textures.clone());
    set(object, "materials", output.table.materials.clone());
    set(object, "accessors", std::mem::take(&mut bin.accessors));
    set(object, "bufferViews", std::mem::take(&mut bin.views));
    while !bin.data.len().is_multiple_of(4) {
        bin.data.push(0);
    }
    object.insert("buffers".to_owned(), json!([{"byteLength": bin.data.len()}]));
    let mut asset = object.get("asset").cloned().unwrap_or_else(|| json!({"version": "2.0"}));
    asset["generator"] = json!("mesh_lod (tools/mesh_lod, meshoptimizer)");
    asset["extras"] = output.asset_extras.clone();
    object.insert("asset".to_owned(), asset);
    Ok(Glb { json, bin: bin.data })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantised_weights_sum_to_one_exactly() {
        for weights in [[1.0, 0.0, 0.0, 0.0], [0.75, 0.25, 0.0, 0.0], [0.333, 0.333, 0.334, 0.0], [0.1, 0.2, 0.3, 0.4]]
        {
            let q = quantise_weights(&weights);
            assert_eq!(q.iter().map(|w| u32::from(*w)).sum::<u32>(), 65535, "{weights:?} -> {q:?}");
            for (w, q) in weights.iter().zip(q) {
                assert!((f32::from(q) / 65535.0 - w).abs() < 2e-4);
            }
        }
        assert_eq!(quantise_weights(&[0.0; 4]), [65535, 0, 0, 0]);
    }
}
