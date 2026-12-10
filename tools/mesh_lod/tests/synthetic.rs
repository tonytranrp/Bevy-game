//! End-to-end checks of `mesh_lod::build` on small synthetic models written in the test: a skinned sphere
//! on two joints, a rigid box parented to the second joint (with its own node offset), two materials that
//! differ only by name and texture index, and one animation.

use mesh_lod::geometry::Semantic;
use mesh_lod::glb::{self, Glb};
use mesh_lod::math::{self, Mat4};
use mesh_lod::spec::{LevelSpec, LodSpec, ShadowSpec};
use serde_json::{Value, json};

/// Appends little-endian bytes as a buffer view + accessor; returns the accessor index.
struct Builder {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Builder {
    fn floats(&mut self, data: &[f32], kind: &str, min_max: bool) -> usize {
        self.raw(data.iter().flat_map(|v| v.to_le_bytes()).collect(), 5126, data.len() / width(kind), kind);
        if min_max {
            let w = width(kind);
            let mut min = vec![f32::INFINITY; w];
            let mut max = vec![f32::NEG_INFINITY; w];
            for chunk in data.chunks_exact(w) {
                for i in 0..w {
                    min[i] = min[i].min(chunk[i]);
                    max[i] = max[i].max(chunk[i]);
                }
            }
            let last = self.accessors.last_mut().unwrap();
            last["min"] = json!(min);
            last["max"] = json!(max);
        }
        self.accessors.len() - 1
    }

    fn raw(&mut self, bytes: Vec<u8>, component: u32, count: usize, kind: &str) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.views.push(json!({"buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len()}));
        self.bin.extend(bytes);
        self.accessors.push(
            json!({"bufferView": self.views.len() - 1, "componentType": component, "count": count, "type": kind}),
        );
        self.accessors.len() - 1
    }
}

fn width(kind: &str) -> usize {
    match kind {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        _ => 16,
    }
}

/// A UV sphere of radius `r` at `center`, every triangle corner its own vertex (like many exporters).
fn sphere(r: f32, center: [f32; 3], rings: usize, segments: usize) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let point = |ring: usize, segment: usize| {
        let theta = std::f32::consts::PI * ring as f32 / rings as f32;
        let phi = std::f32::consts::TAU * segment as f32 / segments as f32;
        let n = [theta.sin() * phi.cos(), theta.cos(), theta.sin() * phi.sin()];
        (
            [center[0] + r * n[0], center[1] + r * n[1], center[2] + r * n[2]],
            n,
            [segment as f32 / segments as f32, ring as f32 / rings as f32],
        )
    };
    let (mut positions, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    for ring in 0..rings {
        for segment in 0..segments {
            let quad = [
                point(ring, segment),
                point(ring + 1, segment),
                point(ring + 1, segment + 1),
                point(ring, segment + 1),
            ];
            for corner in [0usize, 2, 1, 0, 3, 2] {
                let (p, n, uv) = quad[corner];
                positions.extend(p);
                normals.extend(n);
                uvs.extend(uv);
            }
        }
    }
    (positions, normals, uvs)
}

/// The skinned test character. Joint 0 `Root` at the origin, joint 1 `Arm` at (0, 1, 0); the sphere's upper
/// half follows `Arm`; a rigid box hangs on `Arm` through a node offset of (0.5, 0, 0).
fn skinned_model() -> Vec<u8> {
    let mut b = Builder { bin: Vec::new(), views: Vec::new(), accessors: Vec::new() };
    let (positions, normals, uvs) = sphere(0.5, [0.0, 1.0, 0.0], 24, 32);
    let count = positions.len() / 3;
    let mut joints = Vec::new();
    let mut weights = Vec::new();
    for vertex in 0..count {
        let upper = positions[vertex * 3 + 1] > 1.0;
        joints.extend(if upper { [1u8, 0, 0, 0] } else { [0, 1, 0, 0] });
        weights.extend(if upper { [1.0f32, 0.0, 0.0, 0.0] } else { [0.75, 0.25, 0.0, 0.0] });
    }
    let p = b.floats(&positions, "VEC3", true);
    let n = b.floats(&normals, "VEC3", false);
    let t = b.floats(&uvs, "VEC2", false);
    let j = b.raw(joints, 5121, count, "VEC4");
    let w = b.floats(&weights, "VEC4", false);
    let (box_positions, box_normals, box_uvs) = sphere(0.1, [0.0, 0.0, 0.0], 2, 4); // an octahedron-ish blob
    let bp = b.floats(&box_positions, "VEC3", true);
    let bn = b.floats(&box_normals, "VEC3", false);
    let bt = b.floats(&box_uvs, "VEC2", false);
    // Inverse bind matrices: inverse of the joints' rest world transforms.
    let ibm: Vec<f32> = [[0.0f32, 0.0, 0.0], [0.0, -1.0, 0.0]]
        .iter()
        .flat_map(|t| [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, t[0], t[1], t[2], 1.0])
        .collect();
    let ibm = b.floats(&ibm, "MAT4", false);
    let times = b.floats(&[0.0, 1.0], "SCALAR", true);
    let rotations = b.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.38268343, 0.9238795], "VEC4", false);
    let json = json!({
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [
            {"name": "Armature", "children": [1, 3]},
            {"name": "Root", "children": [2]},
            {"name": "Arm", "translation": [0.0, 1.0, 0.0], "children": [4]},
            {"name": "Body", "mesh": 0, "skin": 0, "translation": [5.0, 5.0, 5.0]},
            {"name": "Hand", "mesh": 1, "translation": [0.5, 0.0, 0.0], "scale": [2.0, 2.0, 2.0]}
        ],
        "skins": [{"joints": [1, 2], "inverseBindMatrices": ibm}],
        "meshes": [
            {"name": "Body", "primitives": [{"attributes": {"POSITION": p, "NORMAL": n, "TEXCOORD_0": t, "JOINTS_0": j, "WEIGHTS_0": w}, "material": 0}]},
            {"name": "Hand", "primitives": [{"attributes": {"POSITION": bp, "NORMAL": bn, "TEXCOORD_0": bt}, "material": 1}]}
        ],
        "materials": [
            {"name": "A", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}},
            {"name": "B", "pbrMetallicRoughness": {"baseColorTexture": {"index": 1}}}
        ],
        "textures": [{"source": 0}, {"source": 0}],
        "images": [{"uri": "albedo.png"}],
        "animations": [{"name": "Wave", "channels": [{"sampler": 0, "target": {"node": 2, "path": "rotation"}}],
            "samplers": [{"input": times, "output": rotations}]}],
        "accessors": b.accessors,
        "bufferViews": b.views,
        "buffers": [{"byteLength": b.bin.len()}]
    });
    glb::encode(&Glb { json, bin: b.bin }).unwrap()
}

fn spec(keep_animations: bool) -> LodSpec {
    LodSpec {
        source: "synthetic".to_owned(),
        output: "out".to_owned(),
        levels: vec![
            LevelSpec {
                name: "LOD0".to_owned(),
                ratio: 1.0,
                max_error_m: 0.0,
                permissive: false,
                lock_borders: None,
                attribute_scale: 1.0,
                prune: false,
            },
            LevelSpec {
                name: "LOD1".to_owned(),
                ratio: 0.5,
                max_error_m: 0.01,
                permissive: false,
                lock_borders: None,
                attribute_scale: 1.0,
                prune: false,
            },
            LevelSpec {
                name: "LOD2".to_owned(),
                ratio: 0.2,
                max_error_m: 0.05,
                permissive: false,
                lock_borders: None,
                attribute_scale: 1.0,
                prune: false,
            },
        ],
        shadow: Some(ShadowSpec {
            name: "Shadow".to_owned(),
            ratio: 0.1,
            max_error_m: 0.1,
            keep_normals: false,
            sloppy: false,
        }),
        merge: true,
        keep_animations,
        lock_borders: true,
        normal_weight: 0.5,
        uv_weight: 0.5,
    }
}

/// Bind-pose world positions of every vertex of mesh `name` (skinning with the rest joint transforms).
fn skinned_world_positions(bytes: &[u8], name: &str) -> Vec<[f32; 3]> {
    let gltf = gltf::Gltf::from_slice(bytes).unwrap();
    let blob = gltf.blob.as_deref().unwrap();
    let node = gltf.nodes().find(|node| node.name() == Some(name)).unwrap();
    let skin = node.skin().unwrap();
    let ibms: Vec<Mat4> = skin.reader(|_| Some(blob)).read_inverse_bind_matrices().unwrap().collect();
    // Rest world matrices of the joints (the test hierarchy: Armature -> Root -> Arm).
    let world = |joint: &gltf::Node| -> Mat4 {
        let mut chain = vec![joint.transform().matrix()];
        if joint.name() == Some("Arm") {
            chain.insert(0, gltf.nodes().find(|n| n.name() == Some("Root")).unwrap().transform().matrix());
        }
        chain.iter().fold(math::IDENTITY, |acc, m| math::mul(&acc, m))
    };
    let joint_matrices: Vec<Mat4> =
        skin.joints().zip(&ibms).map(|(joint, ibm)| math::mul(&world(&joint), ibm)).collect();
    let mut out = Vec::new();
    for primitive in node.mesh().unwrap().primitives() {
        let reader = primitive.reader(|_| Some(blob));
        let positions: Vec<[f32; 3]> = reader.read_positions().unwrap().collect();
        let joints: Vec<[u16; 4]> = reader.read_joints(0).unwrap().into_u16().collect();
        let weights: Vec<[f32; 4]> = reader.read_weights(0).unwrap().into_f32().collect();
        for ((p, j), w) in positions.iter().zip(&joints).zip(&weights) {
            let mut sum = [0.0f32; 3];
            for k in 0..4 {
                let moved = math::transform_point(&joint_matrices[usize::from(j[k])], *p);
                for axis in 0..3 {
                    sum[axis] += w[k] * moved[axis];
                }
            }
            out.push(sum);
        }
    }
    out
}

fn bounds(points: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in points {
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    (min, max)
}

#[test]
fn builds_every_level_with_merged_materials_and_shared_skin() {
    let input = skinned_model();
    let (out, report) = mesh_lod::build(&input, &spec(false)).unwrap();
    let bytes = glb::encode(&out).unwrap();
    let gltf = gltf::Gltf::from_slice(&bytes).expect("the output is valid glTF");

    let names: Vec<_> = gltf.meshes().map(|mesh| mesh.name().unwrap().to_owned()).collect();
    assert_eq!(names, ["LOD0", "LOD1", "LOD2", "Shadow"]);
    assert_eq!(gltf.materials().len(), 1, "A and B show the same image: merged");
    assert_eq!(gltf.textures().len(), 1);
    assert_eq!(gltf.animations().len(), 0, "animations dropped on request");
    assert_eq!(gltf.skins().len(), 1);
    assert_eq!(gltf.scenes().len(), 4, "one scene per level");

    // One primitive per level (sphere + rigid hand merged), every vertex skinned.
    for mesh in gltf.meshes() {
        assert_eq!(mesh.primitives().len(), 1, "{:?}", mesh.name());
        let primitive = mesh.primitives().next().unwrap();
        assert!(primitive.get(&gltf::Semantic::Joints(0)).is_some());
        assert!(primitive.get(&gltf::Semantic::Weights(0)).is_some());
        let node = gltf.nodes().find(|node| node.mesh().map(|m| m.index()) == Some(mesh.index())).unwrap();
        assert_eq!(node.skin().map(|s| s.index()), Some(0), "bound to the source skin");
    }
    let shadow = gltf.meshes().last().unwrap().primitives().next().unwrap();
    assert!(shadow.get(&gltf::Semantic::TexCoords(0)).is_none() && shadow.get(&gltf::Semantic::Normals).is_none());

    // Triangle counts: LOD0 = source, then decreasing, within the ratio (error limits may stop earlier).
    let source = report.source_triangles;
    let tris: Vec<usize> = report.levels.iter().map(|level| level.triangles).collect();
    assert_eq!(tris[0], source);
    assert!(tris[1] <= source / 2 + 8 && tris[1] < tris[0], "{tris:?}");
    assert!(tris[2] < tris[1] && tris[3] < tris[2], "{tris:?}");
    assert!(report.levels[1].error_m <= 0.01 && report.levels[2].error_m <= 0.05, "{:?}", report.levels);
}

#[test]
fn rigid_parts_land_exactly_where_they_were_and_levels_keep_the_bounds() {
    let input = skinned_model();
    let (out, _) = mesh_lod::build(&input, &spec(true)).unwrap();
    let bytes = glb::encode(&out).unwrap();
    // Source world positions: the skinned sphere (skinned at rest) + the rigid hand (Arm world * node local).
    let mut expected = skinned_world_positions(&input, "Body");
    let gltf = gltf::Gltf::from_slice(&input).unwrap();
    let blob = gltf.blob.as_deref().unwrap();
    let hand = gltf.nodes().find(|n| n.name() == Some("Hand")).unwrap();
    let hand_world = math::mul(
        &[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 1.0, 0.0, 1.0]],
        &hand.transform().matrix(),
    );
    for primitive in hand.mesh().unwrap().primitives() {
        for p in primitive.reader(|_| Some(blob)).read_positions().unwrap() {
            expected.push(math::transform_point(&hand_world, p));
        }
    }
    let lod0 = skinned_world_positions(&bytes, "LOD0");
    let mut expected_sorted: Vec<[i64; 3]> = expected.iter().map(|p| p.map(|v| (v * 1e4).round() as i64)).collect();
    let mut got_sorted: Vec<[i64; 3]> = lod0.iter().map(|p| p.map(|v| (v * 1e4).round() as i64)).collect();
    expected_sorted.sort_unstable();
    expected_sorted.dedup();
    got_sorted.sort_unstable();
    got_sorted.dedup();
    assert_eq!(got_sorted, expected_sorted, "LOD0 = the source, rigid hand included, at 0.1 mm");

    let (min, max) = bounds(&expected);
    for level in ["LOD1", "LOD2", "Shadow"] {
        let (lmin, lmax) = bounds(&skinned_world_positions(&bytes, level));
        for axis in 0..3 {
            assert!(
                (lmin[axis] - min[axis]).abs() < 0.06 && (lmax[axis] - max[axis]).abs() < 0.06,
                "{level}: {lmin:?} {lmax:?} vs {min:?} {max:?}"
            );
        }
    }
    let out_gltf = gltf::Gltf::from_slice(&bytes).unwrap();
    assert_eq!(out_gltf.animations().len(), 1, "kept on request");
    let channel = out_gltf.animations().next().unwrap().channels().next().unwrap();
    assert_eq!(channel.target().node().name(), Some("Arm"), "node indices unchanged");
}

#[test]
fn output_is_deterministic() {
    let input = skinned_model();
    let a = glb::encode(&mesh_lod::build(&input, &spec(false)).unwrap().0).unwrap();
    let b = glb::encode(&mesh_lod::build(&input, &spec(false)).unwrap().0).unwrap();
    assert_eq!(a, b);
}

#[test]
fn without_merge_every_part_keeps_its_own_primitive_and_material() {
    let input = skinned_model();
    let mut unmerged = spec(false);
    unmerged.merge = false;
    let (out, report) = mesh_lod::build(&input, &unmerged).unwrap();
    assert_eq!(report.output_materials, 2);
    assert_eq!(report.levels[0].primitives, 2);
    assert!(out.json["meshes"][0]["primitives"].as_array().unwrap().len() == 2);
}

#[test]
fn source_parts_are_in_bind_space_with_one_joint_for_rigid_parts() {
    let source = mesh_lod::source::read(&skinned_model()).unwrap();
    assert_eq!(source.parts.len(), 2);
    let hand = source.parts.iter().find(|part| part.name.starts_with("Hand")).unwrap();
    let joints = &hand.geometry.streams[&Semantic::Joints(0)].data;
    assert!(joints.chunks_exact(4).all(|j| j == [1.0, 0.0, 0.0, 0.0]), "on Arm alone");
    // Bind space of joint Arm = world at rest here (IBM = inverse rest world): centre (0.5, 1, 0), radius 0.2.
    let (min, max) = hand.geometry.bounds().unwrap();
    for (axis, centre) in [0.5f32, 1.0, 0.0].iter().enumerate() {
        assert!(((min[axis] + max[axis]) / 2.0 - centre).abs() < 1e-5, "{min:?} {max:?}");
    }
    assert!((max[1] - min[1] - 0.4).abs() < 1e-5, "scale 2 applied");
}

#[test]
fn a_static_model_is_baked_into_scene_space() {
    let mut b = Builder { bin: Vec::new(), views: Vec::new(), accessors: Vec::new() };
    let (positions, normals, _) = sphere(1.0, [0.0; 3], 8, 8);
    let p = b.floats(&positions, "VEC3", true);
    let n = b.floats(&normals, "VEC3", false);
    let json = json!({
        "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "Rock", "mesh": 0, "translation": [10.0, 0.0, 0.0]}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}}]}],
        "accessors": b.accessors, "bufferViews": b.views, "buffers": [{"byteLength": b.bin.len()}]
    });
    let input = glb::encode(&Glb { json, bin: b.bin }).unwrap();
    let (out, _) = mesh_lod::build(&input, &spec(false)).unwrap();
    let bytes = glb::encode(&out).unwrap();
    let gltf = gltf::Gltf::from_slice(&bytes).unwrap();
    let lod0 = gltf.meshes().next().unwrap().primitives().next().unwrap();
    let bb = lod0.bounding_box();
    assert!((bb.min[0] - 9.0).abs() < 1e-5 && (bb.max[0] - 11.0).abs() < 1e-5, "{bb:?}");
    assert!(lod0.get(&gltf::Semantic::Joints(0)).is_none());
}

#[test]
fn dedupe_merges_materials_and_leaves_geometry_alone() {
    let input = skinned_model();
    let (out, counts) = mesh_lod::dedupe_materials(&input).unwrap();
    assert_eq!(counts, [2, 2, 1, 1]);
    let bytes = glb::encode(&out).unwrap();
    let before = gltf::Gltf::from_slice(&input).unwrap();
    let after = gltf::Gltf::from_slice(&bytes).expect("valid glTF");
    assert_eq!(after.materials().len(), 1);
    assert_eq!(after.meshes().len(), before.meshes().len());
    assert_eq!(after.animations().len(), 1);
    for mesh in after.meshes() {
        for primitive in mesh.primitives() {
            assert_eq!(primitive.material().index(), Some(0));
        }
    }
    assert_eq!(out.bin.len(), glb::parse(&input).unwrap().bin.len(), "binary chunk untouched");
}
