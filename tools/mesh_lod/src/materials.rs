//! De-duplicates materials, textures, samplers and images. Exporters often write one texture (and one
//! material) per object even when they all show the same image: the Sentinel export has 53 materials and 153
//! textures over 9 images, and Bevy decodes and uploads every glTF *texture* separately (147 copies of three
//! 2048 x 2048 maps, ~2.3 GB of VRAM). Two materials are the same when their JSON is equal after dropping
//! names and replacing texture indices by the (image bytes, sampler) they resolve to.

use std::collections::HashMap;

use serde_json::Value;

use crate::LodError;

/// The merged material set.
#[derive(Debug, Clone, Default)]
pub struct MaterialTable {
    /// Source material index -> output material index (only for materials that were asked for).
    pub material_of: HashMap<usize, usize>,
    /// Output materials (texture indices already rewritten to output textures).
    pub materials: Vec<Value>,
    /// Output textures (`source` / `sampler` rewritten to output images / samplers).
    pub textures: Vec<Value>,
    /// Output image `i` is source image `images[i]`.
    pub images: Vec<usize>,
    /// Output sampler `i` is source sampler `samplers[i]`.
    pub samplers: Vec<usize>,
}

fn array<'a>(json: &'a Value, key: &str) -> &'a [Value] {
    json.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn without_name(value: &Value) -> Value {
    let mut value = value.clone();
    if let Some(object) = value.as_object_mut() {
        object.remove("name");
    }
    value
}

fn as_index(value: Option<&Value>) -> Option<usize> {
    value.and_then(Value::as_u64).and_then(|index| usize::try_from(index).ok())
}

/// Identity of an image: its bytes (embedded) or its URI.
fn image_key(image: &Value, json: &Value, bin: &[u8]) -> String {
    if let Some(view) = as_index(image.get("bufferView")) {
        let bytes = array(json, "bufferViews").get(view).and_then(|view| {
            let offset = as_index(view.get("byteOffset")).unwrap_or(0);
            let length = as_index(view.get("byteLength"))?;
            bin.get(offset..offset + length)
        });
        // FNV-1a 64 over the bytes plus the length: collisions would need equal length too.
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in bytes.unwrap_or(&[]) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        let mime = image.get("mimeType").and_then(Value::as_str).unwrap_or("");
        format!("bin:{mime}:{}:{hash:016x}", bytes.map_or(0, <[u8]>::len))
    } else {
        format!("uri:{}", image.get("uri").and_then(Value::as_str).unwrap_or(""))
    }
}

/// Builder state while walking the used materials.
struct Builder<'a> {
    json: &'a Value,
    image_keys: Vec<String>,
    table: MaterialTable,
    image_out: HashMap<String, usize>,
    sampler_out: HashMap<String, usize>,
    texture_out: HashMap<String, usize>,
    material_out: HashMap<String, usize>,
}

impl Builder<'_> {
    fn image(&mut self, source: usize) -> Result<usize, LodError> {
        let key = self.image_keys.get(source).cloned().ok_or_else(|| LodError::Format(format!("no image {source}")))?;
        if let Some(out) = self.image_out.get(&key) {
            return Ok(*out);
        }
        let out = self.table.images.len();
        self.table.images.push(source);
        self.image_out.insert(key, out);
        Ok(out)
    }

    fn sampler(&mut self, source: usize) -> Result<usize, LodError> {
        let sampler =
            array(self.json, "samplers").get(source).ok_or_else(|| LodError::Format(format!("no sampler {source}")))?;
        let key = without_name(sampler).to_string();
        if let Some(out) = self.sampler_out.get(&key) {
            return Ok(*out);
        }
        let out = self.table.samplers.len();
        self.table.samplers.push(source);
        self.sampler_out.insert(key, out);
        Ok(out)
    }

    fn texture(&mut self, source: usize) -> Result<usize, LodError> {
        let texture =
            array(self.json, "textures").get(source).ok_or_else(|| LodError::Format(format!("no texture {source}")))?;
        if texture.get("extensions").is_some() {
            return Err(LodError::Unsupported(format!("texture {source} has extensions (image references unknown)")));
        }
        let mut out_texture = without_name(texture);
        if let Some(object) = out_texture.as_object_mut() {
            if let Some(image) = as_index(object.get("source")) {
                object.insert("source".to_owned(), Value::from(self.image(image)?));
            }
            if let Some(sampler) = as_index(object.get("sampler")) {
                object.insert("sampler".to_owned(), Value::from(self.sampler(sampler)?));
            }
        }
        let key = out_texture.to_string();
        if let Some(out) = self.texture_out.get(&key) {
            return Ok(*out);
        }
        let out = self.table.textures.len();
        self.table.textures.push(out_texture);
        self.texture_out.insert(key, out);
        Ok(out)
    }

    /// Rewrites every `index` of a texture-info object (a value under a key ending in `Texture`).
    fn rewrite(&mut self, value: &mut Value) -> Result<(), LodError> {
        if let Some(object) = value.as_object_mut() {
            for (key, child) in object.iter_mut() {
                if key.ends_with("Texture")
                    && let Some(info) = child.as_object_mut()
                    && let Some(index) = as_index(info.get("index"))
                {
                    let out = self.texture(index)?;
                    info.insert("index".to_owned(), Value::from(out));
                }
                self.rewrite(child)?;
            }
        } else if let Some(items) = value.as_array_mut() {
            for item in items {
                self.rewrite(item)?;
            }
        }
        Ok(())
    }

    fn material(&mut self, source: usize) -> Result<usize, LodError> {
        if let Some(out) = self.table.material_of.get(&source) {
            return Ok(*out);
        }
        let material = array(self.json, "materials")
            .get(source)
            .ok_or_else(|| LodError::Format(format!("no material {source}")))?;
        let mut canonical = without_name(material);
        self.rewrite(&mut canonical)?;
        let key = canonical.to_string();
        let out = if let Some(out) = self.material_out.get(&key) {
            *out
        } else {
            let out = self.table.materials.len();
            let mut named = canonical;
            if let (Some(object), Some(name)) = (named.as_object_mut(), material.get("name")) {
                object.insert("name".to_owned(), name.clone());
            }
            self.table.materials.push(named);
            self.material_out.insert(key, out);
            out
        };
        self.table.material_of.insert(source, out);
        Ok(out)
    }
}

/// True when a material samples any texture (a texture-info object anywhere in its JSON).
pub fn uses_textures(material: &Value) -> bool {
    match material {
        Value::Object(object) => object
            .iter()
            .any(|(key, child)| (key.ends_with("Texture") && child.get("index").is_some()) || uses_textures(child)),
        Value::Array(items) => items.iter().any(uses_textures),
        _ => false,
    }
}

/// Builds the merged table for the source materials in `used` (in that order); with `dedupe` off every
/// material keeps its own entry (textures are still shared).
pub fn build(json: &Value, bin: &[u8], used: &[usize], dedupe: bool) -> Result<MaterialTable, LodError> {
    let image_keys = array(json, "images").iter().map(|image| image_key(image, json, bin)).collect();
    let mut builder = Builder {
        json,
        image_keys,
        table: MaterialTable::default(),
        image_out: HashMap::new(),
        sampler_out: HashMap::new(),
        texture_out: HashMap::new(),
        material_out: HashMap::new(),
    };
    for source in used {
        if !dedupe {
            builder.material_out.clear();
        }
        builder.material(*source)?;
    }
    Ok(builder.table)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn model() -> (Value, Vec<u8>) {
        let bin = vec![1, 2, 3, 4, 1, 2, 3, 4, 9, 9, 9, 9];
        let json = json!({
            "bufferViews": [
                {"buffer": 0, "byteOffset": 0, "byteLength": 4},
                {"buffer": 0, "byteOffset": 4, "byteLength": 4},
                {"buffer": 0, "byteOffset": 8, "byteLength": 4}
            ],
            "images": [
                {"bufferView": 0, "mimeType": "image/png", "name": "a"},
                {"bufferView": 1, "mimeType": "image/png", "name": "a copy"},
                {"bufferView": 2, "mimeType": "image/png", "name": "b"}
            ],
            "samplers": [{"magFilter": 9729}, {"magFilter": 9729, "name": "same"}],
            "textures": [{"source": 0, "sampler": 0}, {"source": 1, "sampler": 1}, {"source": 2, "sampler": 0}],
            "materials": [
                {"name": "m0", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}},
                {"name": "m1", "pbrMetallicRoughness": {"baseColorTexture": {"index": 1}}},
                {"name": "m2", "pbrMetallicRoughness": {"baseColorTexture": {"index": 2}}},
                {"name": "m3", "normalTexture": {"index": 1, "scale": 1.0}}
            ]
        });
        (json, bin)
    }

    #[test]
    fn identical_materials_through_identical_images_merge() {
        let (json, bin) = model();
        let table = build(&json, &bin, &[0, 1, 2, 3], true).unwrap();
        assert_eq!(table.material_of[&0], table.material_of[&1], "same image bytes, same sampler");
        assert_ne!(table.material_of[&0], table.material_of[&2]);
        assert_eq!(table.materials.len(), 3);
        assert_eq!(table.images, vec![0, 2], "the copy of image a is dropped");
        assert_eq!(table.samplers, vec![0]);
        assert_eq!(table.textures.len(), 2);
        assert_eq!(table.materials[0]["name"], "m0");
        assert_eq!(table.materials[2]["normalTexture"]["index"], 0, "rewritten to the output texture");
        assert!(uses_textures(&table.materials[0]));
        assert!(!uses_textures(&json!({"pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1]}})));
    }

    #[test]
    fn without_dedupe_materials_stay_separate_but_share_textures() {
        let (json, bin) = model();
        let table = build(&json, &bin, &[0, 1], false).unwrap();
        assert_eq!(table.materials.len(), 2);
        assert_eq!(table.textures.len(), 1);
    }
}
