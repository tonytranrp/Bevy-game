//! Offline LOD + shadow-proxy generator for skinned glTF characters (never linked into the game).
//!
//! `build` turns one source GLB into one output GLB that holds every level:
//! 1. [`source`]: every triangle primitive of the default scene, in one bind space (rigid bone-parented parts
//!    become one-joint skinned parts, so they merge with the skinned ones and still move exactly as before);
//! 2. [`materials`]: identical materials / textures / images merged (the export repeats them per object);
//! 3. parts that share a merged material (and skin and attribute set) are concatenated, exact duplicate
//!    vertices welded;
//! 4. [`simplify`]: per level, meshoptimizer edge collapse to `ratio` of the triangles or `max_error_m`
//!    (absolute, metres), whichever comes first, with normals + UVs in the error and open borders locked;
//!    then vertex-cache / vertex-fetch optimisation and compaction of every attribute stream;
//! 5. the shadow proxy: all materials in one primitive, positions + skinning only, simplified harder;
//! 6. [`write`]: the node tree, skin(s) and (optionally) animations copied through; one mesh, node and scene
//!    per level, named after the level (`LOD0`, `LOD1`, ..., `Shadow`). Mesh `extras` carry the measured error.
//!
//! The game binds the levels to the base model's skeleton by joint name (`scene/characters/player/lod.rs`),
//! so the animation runs once whatever level shows.

pub mod geometry;
pub mod glb;
pub mod materials;
pub mod math;
pub mod report;
pub mod simplify;
pub mod source;
pub mod spec;
pub mod write;

use std::fmt;
use std::path::PathBuf;

use serde_json::{Value, json};

use geometry::Geometry;
use report::{LevelReport, Report};
use spec::LodSpec;
use write::{OutMesh, OutPrimitive};

/// Everything that can go wrong.
#[derive(Debug)]
pub enum LodError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The input is not a readable GLB.
    Format(String),
    /// The input uses something this tool does not handle (it refuses instead of writing a wrong model).
    Unsupported(String),
    /// The spec is invalid.
    Spec(String),
}

impl fmt::Display for LodError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Format(message) => write!(f, "bad input: {message}"),
            Self::Unsupported(message) => write!(f, "unsupported input: {message}"),
            Self::Spec(message) => write!(f, "bad spec: {message}"),
        }
    }
}

impl std::error::Error for LodError {}

/// Extensions the output can carry unchanged (material / scene level; nothing that changes geometry storage).
const PASS_THROUGH_EXTENSIONS: &[&str] = &[
    "KHR_materials_emissive_strength",
    "KHR_materials_ior",
    "KHR_materials_specular",
    "KHR_materials_transmission",
    "KHR_materials_unlit",
    "KHR_materials_volume",
    "KHR_materials_clearcoat",
    "KHR_texture_transform",
    "KHR_lights_punctual",
];

/// FNV-1a 64 of the input (recorded in the output so a stale LOD file can be detected).
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// One merge unit: geometry that becomes one primitive per level.
struct Unit {
    material: Option<usize>,
    geometry: Geometry,
}

/// Builds the LOD file from GLB bytes. Returns the output GLB and the report (file size not filled in).
pub fn build(bytes: &[u8], spec: &LodSpec) -> Result<(glb::Glb, Report), LodError> {
    spec.validate()?;
    let input = glb::parse(bytes)?;
    let required: Vec<&str> = input
        .json
        .get("extensionsRequired")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if let Some(unknown) = required.iter().find(|name| !PASS_THROUGH_EXTENSIONS.contains(name)) {
        return Err(LodError::Unsupported(format!("required extension {unknown}")));
    }
    let source = source::read(bytes)?;
    let mut skins: Vec<Option<usize>> = source.parts.iter().map(|part| part.skin).collect();
    skins.sort_unstable();
    skins.dedup();
    if skins.len() > 1 {
        return Err(LodError::Unsupported(format!("parts on {} different skins (one skin per model)", skins.len())));
    }
    let skin = skins.first().copied().flatten();

    let mut used: Vec<usize> = Vec::new();
    for part in &source.parts {
        if let Some(material) = part.material
            && !used.contains(&material)
        {
            used.push(material);
        }
    }
    let table = materials::build(&input.json, &input.bin, &used, spec.merge)?;
    let material_of = |material: Option<usize>| material.and_then(|m| table.material_of.get(&m).copied());

    let mut units: Vec<Unit> = Vec::new();
    if spec.merge {
        for ((material, _, _), members) in source::group(&source.parts, material_of) {
            let mut geometry = Geometry::default();
            for member in members {
                if let Some(part) = source.parts.get(member) {
                    geometry.append(&part.geometry);
                }
            }
            units.push(Unit { material, geometry });
        }
    } else {
        for part in &source.parts {
            units.push(Unit { material: material_of(part.material), geometry: part.geometry.clone() });
        }
    }
    for unit in &mut units {
        // UVs of a material without textures are never sampled: dropping them removes their seams, which
        // lets the welder and the simplifier treat the surface as connected.
        let textured = unit.material.and_then(|m| table.materials.get(m)).is_some_and(materials::uses_textures);
        if !textured {
            unit.geometry.streams.retain(|semantic, _| !matches!(semantic, geometry::Semantic::TexCoord(_)));
        }
        simplify::weld(&mut unit.geometry);
    }

    let (source_triangles, source_vertices) = source::totals(&source.parts);
    let mut report = Report {
        source_triangles,
        source_vertices,
        source_primitives: source.parts.len(),
        source_materials: input.json.get("materials").and_then(Value::as_array).map_or(0, Vec::len),
        source_textures: input.json.get("textures").and_then(Value::as_array).map_or(0, Vec::len),
        output_materials: table.materials.len(),
        output_textures: table.textures.len(),
        output_images: table.images.len(),
        levels: Vec::new(),
        file_bytes: 0,
    };
    let mut meshes = Vec::new();
    for level in &spec.levels {
        let params = simplify::Params {
            ratio: level.ratio,
            max_error_m: level.max_error_m,
            lock_borders: level.lock_borders.unwrap_or(spec.lock_borders),
            normal_weight: spec.normal_weight * level.attribute_scale,
            uv_weight: spec.uv_weight * level.attribute_scale,
            prune: level.prune,
            permissive: level.permissive,
        };
        let mut primitives = Vec::new();
        let mut error = 0.0f32;
        for unit in &units {
            let (mut geometry, unit_error) = simplify::simplify(&unit.geometry, &params);
            geometry.optimise();
            error = error.max(unit_error);
            primitives.push(OutPrimitive { material: unit.material, geometry });
        }
        meshes.push(level_mesh(&level.name, skin, primitives, level.ratio, level.max_error_m, error, &mut report));
    }
    if let Some(shadow) = &spec.shadow {
        let mut geometry = Geometry::default();
        for unit in &units {
            geometry.append(&simplify::depth_only(&unit.geometry, shadow.keep_normals));
        }
        simplify::weld(&mut geometry);
        let params = simplify::Params {
            ratio: shadow.ratio,
            max_error_m: shadow.max_error_m,
            lock_borders: false,
            normal_weight: 0.0,
            uv_weight: 0.0,
            prune: true,
            permissive: false,
        };
        let (mut geometry, error) = if shadow.sloppy {
            simplify::simplify_sloppy(&geometry, &params)
        } else {
            simplify::simplify(&geometry, &params)
        };
        geometry.optimise();
        let primitives = vec![OutPrimitive { material: None, geometry }];
        meshes.push(level_mesh(&shadow.name, skin, primitives, shadow.ratio, shadow.max_error_m, error, &mut report));
    }

    let asset_extras = json!({"mesh_lod": {
        "source": spec.source,
        "source_bytes": bytes.len(),
        "source_fnv1a64": format!("{:016x}", fnv1a64(bytes)),
        "spec": serde_json::to_value(spec).unwrap_or(Value::Null),
    }});
    let output = write::Output {
        source: &input,
        scene_roots: &source.scene_roots,
        table: &table,
        meshes: &meshes,
        keep_animations: spec.keep_animations,
        asset_extras,
    };
    Ok((write::write(&output)?, report))
}

fn level_mesh(
    name: &str,
    skin: Option<usize>,
    primitives: Vec<OutPrimitive>,
    ratio: f32,
    max_error_m: f32,
    error: f32,
    report: &mut Report,
) -> OutMesh {
    let primitives: Vec<OutPrimitive> =
        primitives.into_iter().filter(|primitive| !primitive.geometry.indices.is_empty()).collect();
    let triangles: usize = primitives.iter().map(|p| p.geometry.triangle_count()).sum();
    let vertices: usize = primitives.iter().map(|p| p.geometry.vertex_count()).sum();
    let mut materials: Vec<Option<usize>> = primitives.iter().map(|p| p.material).collect();
    materials.sort_unstable();
    materials.dedup();
    report.levels.push(LevelReport {
        name: name.to_owned(),
        triangles,
        vertices,
        primitives: primitives.len(),
        materials: materials.len(),
        error_m: error,
    });
    let extras = json!({"lod": {
        "ratio": ratio,
        "max_error_m": max_error_m,
        "error_m": error,
        "triangles": triangles,
    }});
    OutMesh { name: name.to_owned(), skin, primitives, extras }
}

/// Rewrites a GLB so identical materials and textures are stored once (`materials::build` with de-duplication)
/// and every primitive points at the merged material. Meshes, nodes, skins, animations and the binary chunk
/// are untouched. Bevy decodes and uploads every glTF *texture* separately, so this alone takes the Sentinel
/// export from 147 texture uploads (~2.3 GB of VRAM) to 9. Returns the new GLB and (materials, textures)
/// before and after.
pub fn dedupe_materials(bytes: &[u8]) -> Result<(glb::Glb, [usize; 4]), LodError> {
    let mut input = glb::parse(bytes)?;
    let count = |key: &str| input.json.get(key).and_then(Value::as_array).map_or(0, Vec::len);
    let before = [count("materials"), count("textures")];
    let all: Vec<usize> = (0..before[0]).collect();
    let table = materials::build(&input.json, &input.bin, &all, true)?;
    let images: Vec<Value> = table
        .images
        .iter()
        .filter_map(|image| input.json.get("images").and_then(|images| images.get(*image)).cloned())
        .collect();
    let samplers: Vec<Value> = table
        .samplers
        .iter()
        .filter_map(|sampler| input.json.get("samplers").and_then(|samplers| samplers.get(*sampler)).cloned())
        .collect();
    let Some(object) = input.json.as_object_mut() else {
        return Err(LodError::Format("glTF JSON is not an object".to_owned()));
    };
    if let Some(meshes) = object.get_mut("meshes").and_then(Value::as_array_mut) {
        for primitive in
            meshes.iter_mut().filter_map(|mesh| mesh.get_mut("primitives")).filter_map(Value::as_array_mut).flatten()
        {
            if let Some(old) = primitive.get("material").and_then(Value::as_u64).and_then(|m| usize::try_from(m).ok())
                && let Some(new) = table.material_of.get(&old)
            {
                primitive["material"] = json!(new);
            }
        }
    }
    let after = [table.materials.len(), table.textures.len()];
    for (key, values) in
        [("materials", table.materials), ("textures", table.textures), ("images", images), ("samplers", samplers)]
    {
        if values.is_empty() {
            object.remove(key);
        } else {
            object.insert(key.to_owned(), Value::Array(values));
        }
    }
    Ok((input, [before[0], before[1], after[0], after[1]]))
}
