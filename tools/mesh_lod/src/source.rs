//! Reads the source model into [`Part`]s: every triangle primitive of every mesh node of the default scene,
//! with its geometry in one shared space so parts can be merged:
//!
//! - skinned primitives stay in their skin's bind space (glTF ignores a skinned node's own transform);
//! - rigid primitives under a joint (bone-parented armour) are moved into the same bind space,
//!   `v' = inverse(IBM_J) * inverse(world_J) * world_node * v`, and get `JOINTS_0 = (j, 0, 0, 0)`,
//!   `WEIGHTS_0 = (1, 0, 0, 0)`: skinned to joint `J` alone they move exactly as before;
//! - in a model without skins every part is baked into scene space.
//!
//! A rigid part under an animated non-joint node, or outside every joint in a skinned model, cannot be
//! expressed this way and is an error (never a silently wrong output).

use std::collections::{BTreeMap, HashMap, HashSet};

use gltf::Semantic as GltfSemantic;
use gltf::mesh::Mode;

use crate::LodError;
use crate::geometry::{Geometry, Semantic, Stream};
use crate::math::{self, Mat4};

/// One source primitive, ready to simplify.
#[derive(Debug, Clone)]
pub struct Part {
    /// `<node name>#<primitive index>`.
    pub name: String,
    /// Source material index (`None` = glTF default material).
    pub material: Option<usize>,
    /// Skin the geometry is bound to (`None` = static scene-space geometry).
    pub skin: Option<usize>,
    pub geometry: Geometry,
}

/// The decoded model.
#[derive(Debug, Clone)]
pub struct Source {
    pub parts: Vec<Part>,
    /// Root nodes of the default scene.
    pub scene_roots: Vec<usize>,
    /// Number of skins.
    pub skins: usize,
}

fn semantic_of(semantic: &GltfSemantic) -> Option<Semantic> {
    Some(match semantic {
        GltfSemantic::Positions => Semantic::Position,
        GltfSemantic::Normals => Semantic::Normal,
        GltfSemantic::Tangents => Semantic::Tangent,
        GltfSemantic::TexCoords(set) => Semantic::TexCoord(*set),
        GltfSemantic::Colors(set) => Semantic::Color(*set),
        GltfSemantic::Joints(set) => Semantic::Joints(*set),
        GltfSemantic::Weights(set) => Semantic::Weights(*set),
        _ => return None,
    })
}

fn read_primitive(primitive: &gltf::Primitive, blob: &[u8], label: &str) -> Result<Geometry, LodError> {
    let reader = primitive.reader(|buffer| (buffer.index() == 0).then_some(blob));
    let mut geometry = Geometry::default();
    for (semantic, _) in primitive.attributes() {
        let Some(ours) = semantic_of(&semantic) else {
            return Err(LodError::Unsupported(format!("{label}: attribute {semantic:?}")));
        };
        let mut stream = Stream::new(ours);
        let missing = || LodError::Format(format!("{label}: cannot read {semantic:?}"));
        match ours {
            Semantic::Position => stream.data = reader.read_positions().ok_or_else(missing)?.flatten().collect(),
            Semantic::Normal => stream.data = reader.read_normals().ok_or_else(missing)?.flatten().collect(),
            Semantic::Tangent => stream.data = reader.read_tangents().ok_or_else(missing)?.flatten().collect(),
            Semantic::TexCoord(set) => {
                stream.data = reader.read_tex_coords(set).ok_or_else(missing)?.into_f32().flatten().collect();
            }
            Semantic::Color(set) => {
                stream.data = reader.read_colors(set).ok_or_else(missing)?.into_rgba_f32().flatten().collect();
            }
            Semantic::Joints(set) => {
                stream.data =
                    reader.read_joints(set).ok_or_else(missing)?.into_u16().flatten().map(f32::from).collect();
            }
            Semantic::Weights(set) => {
                stream.data = reader.read_weights(set).ok_or_else(missing)?.into_f32().flatten().collect();
            }
        }
        geometry.streams.insert(ours, stream);
    }
    if primitive.morph_targets().len() > 0 {
        return Err(LodError::Unsupported(format!("{label}: morph targets")));
    }
    let count = geometry.vertex_count();
    if geometry.streams.values().any(|stream| stream.data.len() != count * stream.width) {
        return Err(LodError::Format(format!("{label}: attribute counts differ")));
    }
    geometry.indices = match reader.read_indices() {
        Some(indices) => indices.into_u32().collect(),
        None => (0..u32::try_from(count).unwrap_or(u32::MAX)).collect(),
    };
    geometry.indices.truncate(geometry.indices.len() / 3 * 3);
    if geometry.indices.iter().any(|index| *index as usize >= count) {
        return Err(LodError::Format(format!("{label}: index out of range")));
    }
    Ok(geometry)
}

/// Applies `m` to positions, the normal matrix to normals, the linear part to tangents; flips the winding
/// when `m` mirrors.
fn transform_geometry(geometry: &mut Geometry, m: &Mat4) -> Result<(), LodError> {
    let normal_matrix = math::normal_matrix(m).ok_or_else(|| LodError::Format("singular node transform".to_owned()))?;
    let mirrored = math::det3(m) < 0.0;
    for (semantic, stream) in &mut geometry.streams {
        match semantic {
            Semantic::Position => {
                for v in stream.data.chunks_exact_mut(3) {
                    let p = math::transform_point(m, [v[0], v[1], v[2]]);
                    v.copy_from_slice(&p);
                }
            }
            Semantic::Normal => {
                for v in stream.data.chunks_exact_mut(3) {
                    let n = math::normalize(math::transform_vector(&normal_matrix, [v[0], v[1], v[2]]));
                    v.copy_from_slice(&n);
                }
            }
            Semantic::Tangent => {
                for v in stream.data.chunks_exact_mut(4) {
                    let t = math::normalize(math::transform_vector(m, [v[0], v[1], v[2]]));
                    v[..3].copy_from_slice(&t);
                    if mirrored {
                        v[3] = -v[3];
                    }
                }
            }
            _ => {}
        }
    }
    if mirrored {
        for triangle in geometry.indices.chunks_exact_mut(3) {
            triangle.swap(1, 2);
        }
    }
    Ok(())
}

/// Rest-pose world matrices of every node reachable from `roots`, and each node's parent.
fn world_matrices(document: &gltf::Document, roots: &[usize]) -> (HashMap<usize, Mat4>, HashMap<usize, usize>) {
    let mut world = HashMap::new();
    let mut parent = HashMap::new();
    let mut stack: Vec<(usize, Mat4)> = roots.iter().map(|root| (*root, math::IDENTITY)).collect();
    while let Some((index, parent_world)) = stack.pop() {
        let Some(node) = document.nodes().nth(index) else { continue };
        if world.contains_key(&index) {
            continue;
        }
        let here = math::mul(&parent_world, &node.transform().matrix());
        world.insert(index, here);
        for child in node.children() {
            parent.insert(child.index(), index);
            stack.push((child.index(), here));
        }
    }
    (world, parent)
}

/// Decodes `bytes` (a GLB) into parts.
pub fn read(bytes: &[u8]) -> Result<Source, LodError> {
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|error| LodError::Format(error.to_string()))?;
    let blob = gltf.blob.as_deref().unwrap_or(&[]);
    if gltf.buffers().any(|buffer| !matches!(buffer.source(), gltf::buffer::Source::Bin)) {
        return Err(LodError::Unsupported("external (.bin / data URI) buffers; export a .glb".to_owned()));
    }
    let document = &gltf.document;
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next())
        .ok_or_else(|| LodError::Format("no scene".to_owned()))?;
    let scene_roots: Vec<usize> = scene.nodes().map(|node| node.index()).collect();
    let (world, parent) = world_matrices(document, &scene_roots);

    // Joint -> (skin, joint slot, inverse bind matrix); the first skin that lists a joint wins.
    let mut joint_slot: HashMap<usize, (usize, usize, Mat4)> = HashMap::new();
    for skin in document.skins() {
        let reader = skin.reader(|buffer| (buffer.index() == 0).then_some(blob));
        let ibms: Vec<Mat4> = reader.read_inverse_bind_matrices().map(Iterator::collect).unwrap_or_default();
        for (slot, joint) in skin.joints().enumerate() {
            let ibm = ibms.get(slot).copied().unwrap_or(math::IDENTITY);
            joint_slot.entry(joint.index()).or_insert((skin.index(), slot, ibm));
        }
    }
    let animated: HashSet<usize> = document
        .animations()
        .flat_map(|animation| animation.channels().map(|channel| channel.target().node().index()).collect::<Vec<_>>())
        .collect();
    let has_skins = document.skins().len() > 0;

    let mut parts = Vec::new();
    let mut nodes: Vec<usize> = world.keys().copied().collect();
    nodes.sort_unstable();
    for index in nodes {
        let Some(node) = document.nodes().nth(index) else { continue };
        let Some(mesh) = node.mesh() else { continue };
        let node_name = node.name().map_or_else(|| format!("node{index}"), str::to_owned);
        // Where this node's geometry goes and which joint (if any) carries it.
        let placement: (Option<usize>, Option<(usize, Mat4)>) = if let Some(skin) = node.skin() {
            (Some(skin.index()), None)
        } else if has_skins {
            let mut ancestor = parent.get(&index).copied();
            let mut path_animated = None;
            let mut found = None;
            while let Some(candidate) = ancestor {
                if let Some(slot) = joint_slot.get(&candidate) {
                    found = Some((candidate, *slot));
                    break;
                }
                if animated.contains(&candidate) {
                    path_animated = Some(candidate);
                }
                ancestor = parent.get(&candidate).copied();
            }
            let Some((joint, (skin, slot, ibm))) = found else {
                return Err(LodError::Unsupported(format!("rigid mesh node {node_name:?} is not under a joint")));
            };
            if let Some(animated) = path_animated {
                return Err(LodError::Unsupported(format!(
                    "rigid mesh node {node_name:?} hangs under animated non-joint node {animated}"
                )));
            }
            let joint_world = world.get(&joint).copied().unwrap_or(math::IDENTITY);
            let node_world = world.get(&index).copied().unwrap_or(math::IDENTITY);
            let relative = math::mul(
                &math::inverse_affine(&joint_world)
                    .ok_or_else(|| LodError::Format(format!("joint {joint} has a singular transform")))?,
                &node_world,
            );
            let bind = math::inverse_affine(&ibm)
                .ok_or_else(|| LodError::Format(format!("joint {joint} has a singular inverse bind matrix")))?;
            (Some(skin), Some((slot, math::mul(&bind, &relative))))
        } else {
            (None, Some((usize::MAX, world.get(&index).copied().unwrap_or(math::IDENTITY))))
        };
        for (primitive_index, primitive) in mesh.primitives().enumerate() {
            let label = format!("{node_name}#{primitive_index}");
            if primitive.mode() != Mode::Triangles {
                return Err(LodError::Unsupported(format!("{label}: primitive mode {:?}", primitive.mode())));
            }
            let mut geometry = read_primitive(&primitive, blob, &label)?;
            if let (skin, Some((slot, matrix))) = placement {
                transform_geometry(&mut geometry, &matrix)?;
                if skin.is_some() {
                    let count = geometry.vertex_count();
                    let joint = slot as f32;
                    geometry
                        .streams
                        .insert(Semantic::Joints(0), Stream { width: 4, data: [joint, 0.0, 0.0, 0.0].repeat(count) });
                    geometry
                        .streams
                        .insert(Semantic::Weights(0), Stream { width: 4, data: [1.0, 0.0, 0.0, 0.0].repeat(count) });
                }
            } else if !geometry.streams.contains_key(&Semantic::Joints(0)) {
                return Err(LodError::Format(format!("{label}: skinned node without JOINTS_0")));
            }
            parts.push(Part { name: label, material: primitive.material().index(), skin: placement.0, geometry });
        }
    }
    Ok(Source { parts, scene_roots, skins: document.skins().len() })
}

/// Triangle / vertex totals of a list of parts.
pub fn totals(parts: &[Part]) -> (usize, usize) {
    parts.iter().fold((0, 0), |(t, v), part| (t + part.geometry.triangle_count(), v + part.geometry.vertex_count()))
}

/// Parts per (material, skin, attribute set): the groups that can merge.
pub type GroupKey = (Option<usize>, Option<usize>, Vec<Semantic>);

/// Groups part indices by [`GroupKey`], with `material_of` mapping source materials to merged ones.
pub fn group(parts: &[Part], material_of: impl Fn(Option<usize>) -> Option<usize>) -> BTreeMap<GroupKey, Vec<usize>> {
    let mut groups: BTreeMap<GroupKey, Vec<usize>> = BTreeMap::new();
    for (index, part) in parts.iter().enumerate() {
        groups.entry((material_of(part.material), part.skin, part.geometry.signature())).or_default().push(index);
    }
    groups
}
