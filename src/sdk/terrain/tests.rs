//! Terrain integration tests (headless): seams at every LOD pairing, collider = mesh = query,
//! holes, and the bounded async build.

use std::sync::Arc;

use bevy::prelude::*;
use bevy_rapier3d::parry::query::Ray;
use bevy_rapier3d::parry::shape::HeightFieldCellStatus;

use super::TerrainPlugin;
use super::build::{TerrainBuild, TerrainData};
use super::chunk::{TerrainChunk, TerrainLod, chunk_origin};
use super::collider::heightfield_collider;
use super::config::{LOD_COUNT, TerrainTuning};
use super::desc::{TerrainBuildProgress, TerrainDesc, TerrainReady};
use super::heightmap::{Heightmap, HeightmapLayout};
use super::holes::HoleMask;
use super::mesh::{
    ChunkBuildInput, ChunkJob, ChunkMeshData, Edge, UploadBudget, build_chunk_mesh, free_task_slots, order_jobs,
};
use super::query::sample_terrain;
use crate::utils::math::cast::u32_to_f32;
use crate::utils::math::heightfield::ChunkLayout;
use crate::utils::testing::assert_exact_eq;

/// Deterministic rough heights: ridges + hash noise (steep enough to open LOD cracks).
fn rough_map(samples: u32, size_m: f32) -> Heightmap {
    let mut heights = Vec::with_capacity((samples * samples) as usize);
    for row in 0..samples {
        for col in 0..samples {
            let hash = (col.wrapping_mul(73_856_093) ^ row.wrapping_mul(19_349_663)) % 1000;
            let h = 40.0
                + 25.0 * (u32_to_f32(col) * 0.31).sin() * (u32_to_f32(row) * 0.17).cos()
                + u32_to_f32(hash) * 0.012;
            heights.push(h);
        }
    }
    Heightmap::new(HeightmapLayout { samples, size_m, height_min_m: 0.0, height_max_m: 200.0 }, heights)
        .expect("valid map")
}

fn input(map: &Heightmap, chunk_cells: u32, holes: Option<HoleMask>) -> ChunkBuildInput {
    ChunkBuildInput {
        map: map.clone(),
        holes: holes.map(Arc::new),
        layout: ChunkLayout::new(map.samples(), chunk_cells).expect("layout"),
        strides: [1, 2, 4, 8],
        skirt_base_m: 1.0,
    }
}

fn build(input: &ChunkBuildInput, coord: UVec2, stride: u32) -> (ChunkMeshData, Vec3) {
    let origin = chunk_origin(&input.map, input.layout, coord);
    (build_chunk_mesh(input, coord, stride, origin), origin)
}

/// Surface vertices on one chunk edge (terrain-local positions, normals), ordered along it.
fn edge_vertices(data: &ChunkMeshData, origin: Vec3, edge: Edge) -> Vec<(Vec3, [f32; 3])> {
    let n = data.vertices_per_side;
    let pick = |i: u32, j: u32| {
        let index = (j * n + i) as usize;
        (Vec3::from_array(data.positions[index]) + origin, data.normals[index])
    };
    (0..n)
        .map(|k| match edge {
            Edge::NegZ => pick(k, 0),
            Edge::PosZ => pick(k, n - 1),
            Edge::NegX => pick(0, k),
            Edge::PosX => pick(n - 1, k),
        })
        .collect()
}

fn edge_slot(edge: Edge) -> usize {
    Edge::ALL.iter().position(|&e| e == edge).expect("edge")
}

/// Height of the polyline `edge` (sorted along `axis`) at coordinate `t`.
fn polyline_height(edge: &[(Vec3, [f32; 3])], axis: usize, t: f32) -> f32 {
    for pair in edge.windows(2) {
        let (a, b) = (pair[0].0, pair[1].0);
        if t >= a[axis] - 1e-4 && t <= b[axis] + 1e-4 {
            let f = ((t - a[axis]) / (b[axis] - a[axis])).clamp(0.0, 1.0);
            return a.y + (b.y - a.y) * f;
        }
    }
    f32::NAN
}

#[test]
fn lod_edges_match_at_every_pairing() {
    let map = rough_map(33, 64.0); // 2 x 2 chunks of 16 cells, 2 m spacing
    let input = input(&map, 16, None);
    let neighbours = [
        (UVec2::new(0, 0), UVec2::new(1, 0), Edge::PosX, Edge::NegX, 2usize),
        (UVec2::new(0, 0), UVec2::new(0, 1), Edge::PosZ, Edge::NegZ, 0usize),
    ];
    for (coord_a, coord_b, edge_a, edge_b, axis) in neighbours {
        for lod_a in 0..LOD_COUNT {
            for lod_b in 0..LOD_COUNT {
                let (mesh_a, origin_a) = build(&input, coord_a, input.strides[lod_a]);
                let (mesh_b, origin_b) = build(&input, coord_b, input.strides[lod_b]);
                let verts_a = edge_vertices(&mesh_a, origin_a, edge_a);
                let verts_b = edge_vertices(&mesh_b, origin_b, edge_b);
                let (coarse, fine) =
                    if verts_a.len() <= verts_b.len() { (&verts_a, &verts_b) } else { (&verts_b, &verts_a) };
                for (position, normal) in coarse {
                    let twin = fine
                        .iter()
                        .find(|(p, _)| (*p - *position).length() < 1e-4)
                        .unwrap_or_else(|| panic!("LOD {lod_a}/{lod_b}: no twin for {position}"));
                    assert_exact_eq!(twin.1, *normal, "LOD {lod_a}/{lod_b}: shared vertex normals differ");
                }
                // The two chunks hang equal skirts on the shared edge, deeper than any crack.
                let depth_a = mesh_a.skirt_depths[edge_slot(edge_a)];
                let depth_b = mesh_b.skirt_depths[edge_slot(edge_b)];
                assert_exact_eq!(depth_a, depth_b, "LOD {lod_a}/{lod_b}: skirt depths differ");
                for (position, _) in fine {
                    let gap = (polyline_height(coarse, axis, position[axis]) - position.y).abs();
                    assert!(gap <= depth_a, "LOD {lod_a}/{lod_b}: crack {gap} deeper than skirt {depth_a}");
                }
            }
        }
    }
}

#[test]
fn skirts_face_outwards_and_surface_faces_up() {
    let map = rough_map(33, 64.0);
    let input = input(&map, 16, None);
    for stride in input.strides {
        let (mesh, _) = build(&input, UVec2::new(1, 1), stride);
        let n = mesh.vertices_per_side;
        let surface_triangles = ((n - 1) * (n - 1) * 2) as usize;
        assert_eq!(mesh.triangle_count(), surface_triangles + 4 * (n as usize - 1) * 2);
        for (t, tri) in mesh.indices.chunks_exact(3).enumerate() {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| Vec3::from_array(mesh.positions[i as usize]));
            let normal = (b - a).cross(c - a);
            if t < surface_triangles {
                assert!(normal.y > 0.0, "stride {stride}: surface triangle {t} faces down");
            } else {
                let centre = (a + b + c) / 3.0;
                assert!(normal.y.abs() < 1e-3 * normal.length().max(1.0), "skirts are vertical");
                assert!(normal.xz().dot(centre.xz()) > 0.0, "stride {stride}: skirt triangle {t} faces inwards");
            }
        }
    }
}

/// Barycentric height of the LOD 0 mesh (terrain-local) at `p`, from its surface triangles.
fn mesh_height(mesh: &ChunkMeshData, origin: Vec3, point: Vec2) -> Option<f32> {
    let surface = mesh.surface_vertices;
    for tri in mesh.indices.chunks_exact(3) {
        if tri.iter().any(|&i| i >= surface) {
            continue;
        }
        let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| Vec3::from_array(mesh.positions[i as usize]) + origin);
        let (v0, v1, v2) = (b.xz() - a.xz(), c.xz() - a.xz(), point - a.xz());
        let denominator = v0.x * v1.y - v1.x * v0.y;
        // Barycentric weights of b and c.
        let (weight_b, weight_c) =
            ((v2.x * v1.y - v1.x * v2.y) / denominator, (v0.x * v2.y - v2.x * v0.y) / denominator);
        if weight_b >= -1e-5 && weight_c >= -1e-5 && weight_b + weight_c <= 1.0 + 1e-5 {
            return Some(a.y + weight_b * (b.y - a.y) + weight_c * (c.y - a.y));
        }
    }
    None
}

fn collider_height(collider: &bevy_rapier3d::prelude::Collider, local_xz: Vec2) -> Option<f32> {
    let ray = Ray::new(Vec3::new(local_xz.x, 1000.0, local_xz.y), Vec3::NEG_Y);
    collider.raw.cast_local_ray(&ray, 2000.0, true).map(|toi| 1000.0 - toi)
}

#[test]
fn collider_mesh_and_query_agree() {
    let map = rough_map(65, 128.0); // one chunk of 64 cells, 2 m spacing
    let input = input(&map, 64, None);
    let (mesh, origin) = build(&input, UVec2::ZERO, 1);
    let collider = heightfield_collider(&map, None).expect("collider");
    let root = GlobalTransform::from(Transform::from_xyz(10.0, -5.0, 20.0).with_rotation(Quat::from_rotation_y(0.4)));
    let data = TerrainData { map: map.clone(), holes: None, layout: input.layout, material: Handle::default() };
    let mut checked = 0;
    for i in 0..300u32 {
        // Points spread over the grid, including some exactly on sample lines.
        let local =
            Vec2::new(u32_to_f32((i * 37) % 127) - 63.5 + u32_to_f32(i % 3) * 0.25, u32_to_f32((i * 53) % 127) - 63.0);
        let mesh_h = mesh_height(&mesh, origin, local).expect("inside the mesh");
        let collider_h = collider_height(&collider, local).expect("collider hit");
        let expected = map.height_at_local(local).expect("inside");
        let world = root.transform_point(Vec3::new(local.x, 0.0, local.y)).xz();
        let sample = sample_terrain(Entity::PLACEHOLDER, &data, &root, world).expect("query hit");
        let query_local = root.affine().inverse().transform_point3(sample.position);
        assert!((mesh_h - expected).abs() < 1e-3, "mesh {mesh_h} vs map {expected} at {local}");
        assert!((collider_h - expected).abs() < 1e-3, "collider {collider_h} vs map {expected} at {local}");
        assert!((query_local.y - expected).abs() < 1e-3, "query {} vs map {expected} at {local}", query_local.y);
        assert!((query_local.xz() - local).length() < 1e-3);
        assert!(sample.normal.is_normalized() && sample.normal.y > 0.0);
        checked += 1;
    }
    assert_eq!(checked, 300);
    assert!(sample_terrain(Entity::PLACEHOLDER, &data, &root, Vec2::new(500.0, 500.0)).is_none(), "outside");
}

#[test]
fn holes_remove_mesh_triangles_and_collider_cells() {
    let map = rough_map(33, 64.0);
    let mut holes = HoleMask::new(32);
    for (col, row) in [(3, 4), (4, 4), (20, 20), (30, 0)] {
        holes.set(col, row, true);
    }
    let input = input(&map, 16, Some(holes.clone()));
    // LOD 0 of chunk (0, 0) loses exactly the 2 x 2 triangles of its two hole cells.
    let (mesh, origin) = build(&input, UVec2::ZERO, 1);
    let full = 16 * 16 * 2 + 4 * 16 * 2;
    assert_eq!(mesh.triangle_count(), full - 4);
    for local in [Vec2::new(-32.0 + 3.5 * 2.0, -32.0 + 4.5 * 2.0), Vec2::new(-32.0 + 4.2 * 2.0, -32.0 + 4.9 * 2.0)] {
        assert!(mesh_height(&mesh, origin, local).is_none(), "hole at {local} still has mesh");
    }
    // A coarse LOD drops each coarse cell over a hole: coarse cell (0, 0) touches the -Z and
    // -X edges, so its two skirt quads go too.
    let (coarse, _) = build(&input, UVec2::ZERO, 8);
    assert_eq!(coarse.triangle_count(), 2 * 2 * 2 - 2 + 4 * 2 * 2 - 4);
    // Chunk (1, 0) holds hole (30, 0) on its -Z edge: one surface cell and one skirt quad go.
    let (edge_chunk, _) = build(&input, UVec2::new(1, 0), 1);
    assert_eq!(edge_chunk.triangle_count(), full - 2 - 2);

    let collider = heightfield_collider(&map, Some(&holes)).expect("collider");
    let field = collider.raw.as_heightfield().expect("heightfield");
    assert_eq!(field.cell_status(4, 3), HeightFieldCellStatus::CELL_REMOVED, "row 4, column 3");
    assert_eq!(field.cell_status(3, 4), HeightFieldCellStatus::default());
    assert!(collider_height(&collider, Vec2::new(-32.0 + 3.5 * 2.0, -32.0 + 4.5 * 2.0)).is_none());
    assert!(collider_height(&collider, Vec2::new(-32.0 + 8.5 * 2.0, -32.0 + 8.5 * 2.0)).is_some());
    assert!(heightfield_collider(&map, Some(&HoleMask::new(31))).is_err());

    let data = TerrainData {
        map: map.clone(),
        holes: Some(Arc::new(holes)),
        layout: input.layout,
        material: Handle::default(),
    };
    let root = GlobalTransform::IDENTITY;
    assert!(
        sample_terrain(Entity::PLACEHOLDER, &data, &root, Vec2::new(-32.0 + 3.5 * 2.0, -32.0 + 4.5 * 2.0)).is_none()
    );
    assert!(
        sample_terrain(Entity::PLACEHOLDER, &data, &root, Vec2::new(-32.0 + 8.5 * 2.0, -32.0 + 8.5 * 2.0)).is_some()
    );
}

#[test]
fn scheduling_helpers() {
    assert_eq!(free_task_slots(0, 8), 8);
    assert_eq!(free_task_slots(8, 8), 0);
    assert_eq!(free_task_slots(9, 8), 0);
    let mut budget = UploadBudget::new(100);
    assert!(budget.admit(60));
    assert!(budget.admit(40));
    assert!(!budget.admit(1));
    let mut tiny = UploadBudget::new(10);
    assert!(tiny.admit(500), "the first mesh always goes");
    assert!(!tiny.admit(1));
    assert_eq!(tiny.admitted(), 1);

    let job = |lod: u8, x: f32| ChunkJob {
        chunk: Entity::PLACEHOLDER,
        coord: UVec2::ZERO,
        lod,
        stride: 1,
        origin: Vec3::new(x, 0.0, 0.0),
        shadow: false,
    };
    let mut jobs = vec![job(0, 5.0), job(3, 100.0), job(0, 1.0), job(3, 2.0), job(1, 0.0)];
    order_jobs(&mut jobs, Some(Vec2::ZERO));
    let order: Vec<(u8, f32)> = jobs.iter().map(|j| (j.lod, j.origin.x)).collect();
    assert_eq!(order, vec![(3, 2.0), (3, 100.0), (1, 0.0), (0, 1.0), (0, 5.0)]);
}

#[test]
fn terrain_builds_with_bounded_tasks() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TerrainPlugin)).init_asset::<Mesh>();
    let mut tuning = TerrainTuning::parse(TerrainTuning::embedded_text()).expect("tuning");
    tuning.max_tasks_in_flight = 3;
    tuning.upload_budget_bytes_per_frame = 1; // one mesh per frame
    let max = tuning.max_tasks_in_flight as usize;
    app.insert_resource(tuning);

    let map = rough_map(257, 512.0); // 2 x 2 chunks of 128 cells
    let handle = app.world_mut().resource_mut::<Assets<Heightmap>>().add(map);
    let root = app.world_mut().spawn(TerrainDesc::new(handle)).id();

    let mut ready = false;
    let mut peak = 0;
    for _ in 0..20_000 {
        app.update();
        if let Some(build) = app.world().get::<TerrainBuild>(root) {
            peak = peak.max(build.tasks_in_flight());
            assert!(build.tasks_in_flight() <= max, "{} tasks in flight", build.tasks_in_flight());
        }
        if app.world().get::<TerrainReady>(root).is_some() {
            ready = true;
            break;
        }
        std::thread::yield_now();
    }
    assert!(ready, "terrain did not finish");
    assert!(peak >= 1);
    let world = app.world_mut();
    let progress = *world.get::<TerrainBuildProgress>(root).expect("progress");
    // 4 chunks x 4 LODs + one shadow proxy each.
    assert_eq!(progress.meshes_total, 20);
    assert_eq!(progress.meshes_ready, 20);
    assert!(progress.is_complete() && (progress.fraction() - 1.0).abs() < 1e-6);
    assert!(world.get::<bevy_rapier3d::prelude::Collider>(root).is_some());
    assert!(world.get::<TerrainBuild>(root).is_none());
    let chunks = world.query::<&TerrainChunk>().iter(world).count();
    let lods = world.query::<(&TerrainLod, &Mesh3d, &ChildOf)>().iter(world).count();
    assert_eq!((chunks, lods), (4, 16));
    // Visible LODs cast no shadows; the proxies (shadow-only layer) do.
    let casting =
        world.query_filtered::<(), (With<TerrainLod>, Without<bevy::light::NotShadowCaster>)>().iter(world).count();
    let proxies = world
        .query_filtered::<&bevy::camera::visibility::RenderLayers, With<super::build::TerrainShadowProxy>>()
        .iter(world)
        .filter(|layers| layers.intersects(&bevy::camera::visibility::RenderLayers::layer(7)))
        .count();
    assert_eq!((casting, proxies), (0, 4));
}

#[test]
fn bad_descriptors_fail_cleanly() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TerrainPlugin)).init_asset::<Mesh>();
    // 100 samples: 99 cells is not a multiple of 128.
    let odd = Heightmap::new(
        HeightmapLayout { samples: 100, size_m: 99.0, height_min_m: 0.0, height_max_m: 1.0 },
        vec![0.0; 100 * 100],
    )
    .expect("valid map");
    let odd = app.world_mut().resource_mut::<Assets<Heightmap>>().add(odd);
    let good = app.world_mut().resource_mut::<Assets<Heightmap>>().add(rough_map(129, 128.0));
    let a = app.world_mut().spawn(TerrainDesc::new(odd)).id();
    let b = app.world_mut().spawn(TerrainDesc::new(good).with_holes(HoleMask::new(7))).id();
    app.update();
    app.update();
    assert!(app.world().get::<super::TerrainFailed>(a).is_some());
    assert!(app.world().get::<super::TerrainFailed>(b).is_some());
    assert!(app.world().get::<TerrainData>(a).is_none());
}

/// Regression (indexing removed from the transposition): Parry element (row, col) is sample (col, row).
#[test]
fn collider_heights_are_column_major() {
    let samples = 5;
    let heights: Vec<f32> =
        (0..samples * samples).map(|i| u32_to_f32(i % samples) + 10.0 * u32_to_f32(i / samples)).collect();
    let map = Heightmap::new(HeightmapLayout { samples, size_m: 8.0, height_min_m: 0.0, height_max_m: 50.0 }, heights)
        .expect("valid");
    let collider = heightfield_collider(&map, None).expect("collider");
    let field = collider.raw.as_heightfield().expect("heightfield");
    for row in 0..samples {
        for col in 0..samples {
            assert_exact_eq!(
                field.heights()[(row as usize, col as usize)],
                map.sample(col, row),
                "row {row} col {col}"
            );
        }
    }
}

/// Regression (`as u16` removed): small meshes get 16-bit indices; an index that does not fit
/// keeps 32 bits instead of being truncated.
#[test]
fn mesh_indices_never_truncate() {
    use bevy::mesh::Indices;
    let triangle = ChunkMeshData {
        positions: vec![[0.0; 3]; 3],
        normals: vec![[0.0, 1.0, 0.0]; 3],
        uvs: vec![[0.0; 2]; 3],
        indices: vec![0, 1, 2],
        ..default()
    };
    assert_eq!(triangle.byte_len(), 3 * 32 + 3 * 2);
    let mesh = triangle.clone().into_mesh().expect("mesh");
    assert!(matches!(mesh.indices(), Some(Indices::U16(indices)) if *indices == [0, 1, 2]));
    let broken = ChunkMeshData { indices: vec![0, 1, 70_000], ..triangle };
    let mesh = broken.into_mesh().expect("mesh");
    assert!(matches!(mesh.indices(), Some(Indices::U32(indices)) if *indices == [0, 1, 70_000]));
}

/// Regression (skirt indexing removed): every skirt vertex copies its surface vertex, lowered
/// by the edge's skirt depth.
#[test]
fn skirt_vertices_copy_their_surface_vertex() {
    let map = rough_map(65, 128.0);
    let input = input(&map, 64, None);
    for stride in [1, 4] {
        let (mesh, _) = build(&input, UVec2::ZERO, stride);
        let n = mesh.vertices_per_side as usize;
        let surface = mesh.surface_vertices as usize;
        assert_eq!(mesh.positions.len(), surface + 4 * n, "stride {stride}: one skirt vertex per edge vertex");
        for (slot, edge) in Edge::ALL.into_iter().enumerate() {
            let depth = mesh.skirt_depths[slot];
            let first = surface + slot * n;
            for k in 0..n {
                let low = mesh.positions[first + k];
                // The matching surface vertex has the same x/z, `depth` higher.
                let low_xz = Vec2::new(low[0], low[2]);
                let top = mesh.positions[..surface]
                    .iter()
                    .position(|p| Vec2::new(p[0], p[2]).distance(low_xz) < 1e-6)
                    .expect("surface vertex above the skirt vertex");
                assert!((mesh.positions[top][1] - depth - low[1]).abs() < 1e-4, "{edge:?} k {k}");
                assert_exact_eq!(mesh.normals[first + k], mesh.normals[top]);
                assert_exact_eq!(mesh.uvs[first + k], mesh.uvs[top]);
            }
        }
    }
}

/// Review R2-1: a splat map that cannot load must not hide the terrain. The build waits for the textures, then
/// drops the failed ones (procedural bands), marks the root and still finishes.
#[test]
fn failed_splat_maps_fall_back_to_the_procedural_bands() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TerrainPlugin)).init_asset::<Mesh>().init_asset::<Image>();
    let map = app.world_mut().resource_mut::<Assets<Heightmap>>().add(rough_map(129, 128.0));
    let loaded = app.world_mut().resource_mut::<Assets<Image>>().add(Image::default());
    let missing: Handle<Image> = app.world().resource::<AssetServer>().load("terrain/no_such_splat.png");
    let mut desc = TerrainDesc::new(map);
    desc.textures.splat_maps = [Some(loaded), Some(missing)];
    let root = app.world_mut().spawn(desc).id();
    let mut ready = false;
    for _ in 0..20_000 {
        app.update();
        if app.world().get::<TerrainReady>(root).is_some() {
            ready = true;
            break;
        }
        std::thread::yield_now();
    }
    assert!(ready, "the terrain still builds");
    let fallback = app.world().get::<super::prepare::TerrainTextureFallback>(root).expect("marked");
    assert_eq!(fallback.0, ["splat maps"]);
}

/// The shadow proxy is the coarse LOD lowered by that LOD's worst interior error (so it never rises above the
/// full surface it stands for), with the same vertex layout.
#[test]
fn shadow_proxy_is_the_coarse_lod_lowered_by_its_error() {
    let map = rough_map(129, 128.0);
    let layout = ChunkLayout::new(129, 128).expect("layout");
    let input = super::mesh::ChunkBuildInput {
        map: map.clone(),
        holes: None,
        layout,
        strides: [1, 2, 4, 8],
        skirt_base_m: 2.0,
    };
    let origin = chunk_origin(&map, layout, UVec2::ZERO);
    let lod = super::mesh::build_chunk_mesh(&input, UVec2::ZERO, 4, origin);
    let proxy = super::mesh::build_shadow_proxy(&input, UVec2::ZERO, 4, origin);
    let error = crate::utils::math::heightfield::lod_interior_error(map.heights(), 129, (0, 0), 128, 4);
    assert!(error > 0.0, "a rough map has an error at stride 4");
    assert_eq!((proxy.positions.len(), proxy.indices.len()), (lod.positions.len(), lod.indices.len()));
    for (p, l) in proxy.positions.iter().zip(&lod.positions) {
        assert!((l[1] - p[1] - error).abs() < 1e-4);
        assert_exact_eq!([p[0], p[2]], [l[0], l[2]]);
    }
}
