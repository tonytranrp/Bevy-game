//! The build pipeline, in [`TerrainSystems`] (`Update`), chained:
//!
//! 1. [`begin_terrain_builds`]: once the heightmap and the descriptor's textures are loaded (failed textures
//!    dropped, `prepare.rs`), validates the descriptor, inserts [`TerrainData`], spawns the chunk entities,
//!    queues one job per chunk LOD and starts the collider and LOD-range tasks.
//! 2. [`start_mesh_tasks`]: keeps at most `max_tasks_in_flight` mesh tasks per terrain on the
//!    `AsyncComputeTaskPool`.
//! 3. [`poll_terrain_tasks`]: collects finished meshes and the LOD ranges, inserts the collider.
//! 4. [`upload_chunk_meshes`]: once the LOD ranges are in, adds finished meshes to `Assets<Mesh>` within
//!    `upload_budget_bytes_per_frame` (shared by all terrains, at least one per frame) and
//!    spawns the LOD entities; inserts [`TerrainReady`] when done.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use bevy::camera::visibility::{RenderLayers, VisibilityRange};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::tasks::futures::check_ready;
use bevy::tasks::{AsyncComputeTaskPool, Task};
use bevy_rapier3d::prelude::Collider;

use super::chunk::{TerrainChunk, TerrainLod, chunk_origin};
use super::collider::{TerrainColliderError, heightfield_collider};
use super::config::{LOD_COUNT, TerrainTuning, validate_layers};
use super::desc::{TerrainBuildProgress, TerrainDesc, TerrainFailed, TerrainReady, TerrainRoot};
use super::heightmap::Heightmap;
use super::holes::HoleMask;
use super::material::{TerrainMaterial, terrain_material};
use super::mesh::{
    ChunkBuildInput, ChunkJob, ChunkMeshData, UploadBudget, build_chunk_mesh, build_shadow_proxy, free_task_slots,
    order_jobs,
};
use super::prepare::{TerrainTextureFallback, chunk_ranges, settle_textures, texture_state};
use crate::utils::math::heightfield::ChunkLayout;

/// A chunk's shadow-only caster (`TerrainTuning::shadow_proxy`).
#[derive(Component, Debug, Clone, Copy)]
pub struct TerrainShadowProxy;

/// Directional lights also render the shadow-proxy layer (cameras never do), so proxies cast and stay unseen.
pub fn add_shadow_layer_to_lights(
    mut commands: Commands,
    tuning: Res<TerrainTuning>,
    lights: Query<(Entity, Option<&RenderLayers>), With<DirectionalLight>>,
) {
    let Some(proxy) = tuning.shadow_proxy else { return };
    let layer = usize::from(proxy.layer);
    for (light, layers) in &lights {
        let layers = layers.cloned().unwrap_or_default();
        if !layers.intersects(&RenderLayers::layer(layer)) {
            commands.entity(light).insert(layers.with(layer));
        }
    }
}

/// The terrain build systems (in `Update`). Order game systems that need a ready terrain
/// after this set, or simply wait for [`TerrainReady`].
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TerrainSystems;

/// The data a built terrain answers queries from (inserted on the root by the build).
#[derive(Component, Debug, Clone)]
#[expect(
    dead_code,
    reason = "terrain toolkit API (CLAUDE.md, Terrain and sky): for region loading, foliage and gameplay"
)]
pub struct TerrainData {
    /// The heights actually used (size override applied).
    pub map: Heightmap,
    /// Hole cells, if any.
    pub holes: Option<Arc<HoleMask>>,
    /// Chunking.
    pub layout: ChunkLayout,
    /// The shared material of all chunks.
    pub material: Handle<TerrainMaterial>,
}

/// In-flight build state (removed when the terrain is ready).
#[derive(Component)]
pub struct TerrainBuild {
    input: Arc<ChunkBuildInput>,
    pending: VecDeque<ChunkJob>,
    running: Vec<(ChunkJob, Task<ChunkMeshData>)>,
    finished: VecDeque<(ChunkJob, ChunkMeshData)>,
    collider: Option<Task<Result<Collider, TerrainColliderError>>>,
    /// Every chunk's LOD ranges (per chunk when the tuning has a screen-error target); computed on a task.
    ranges: Option<HashMap<UVec2, [VisibilityRange; LOD_COUNT]>>,
    ranges_task: Option<Task<HashMap<UVec2, [VisibilityRange; LOD_COUNT]>>>,
    max_in_flight: u32,
}

#[expect(
    dead_code,
    reason = "terrain toolkit API (CLAUDE.md, Terrain and sky): for region loading, foliage and gameplay"
)]
impl TerrainBuild {
    /// Mesh tasks currently on the task pool.
    pub fn tasks_in_flight(&self) -> usize {
        self.running.len()
    }

    /// Jobs not started yet.
    pub fn jobs_pending(&self) -> usize {
        self.pending.len()
    }
}

/// Registers the systems.
pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (add_shadow_layer_to_lights, begin_terrain_builds, start_mesh_tasks, poll_terrain_tasks, upload_chunk_meshes)
            .chain()
            .in_set(TerrainSystems),
    );
}

/// Checks a descriptor against the loaded heightmap; returns the data to build or the reason.
fn prepare(desc: &TerrainDesc, map: &Heightmap, tuning: &TerrainTuning) -> Result<(Heightmap, ChunkLayout), String> {
    let map = match desc.size_m {
        Some(size) => map.with_size(size).map_err(|error| error.to_string())?,
        None => map.clone(),
    };
    let layout = ChunkLayout::new(map.samples(), tuning.chunk_cells).ok_or_else(|| {
        format!(
            "heightmap has {} samples per side; samples - 1 must be a multiple of {}",
            map.samples(),
            tuning.chunk_cells
        )
    })?;
    if let Some(holes) = &desc.holes
        && holes.cells_per_side() != map.samples() - 1
    {
        return Err(format!("hole mask has {} cells per side, expected {}", holes.cells_per_side(), map.samples() - 1));
    }
    if let Some(layers) = &desc.layers {
        validate_layers(layers).map_err(|error| error.to_string())?;
    }
    if let Some(distances) = desc.lod_distances_m {
        let mut check = tuning.clone();
        check.lod_distances_m = distances;
        check.validate().map_err(|error| error.to_string())?;
    }
    Ok((map, layout))
}

/// Terrain roots whose build has not started (and has not failed).
type NotStarted = (With<TerrainRoot>, Without<TerrainData>, Without<TerrainFailed>);

/// Step 1 (see the module doc).
pub fn begin_terrain_builds(
    mut commands: Commands,
    tuning: Res<TerrainTuning>,
    server: Res<AssetServer>,
    maps: Res<Assets<Heightmap>>,
    materials: Option<ResMut<Assets<TerrainMaterial>>>,
    images: Option<Res<Assets<Image>>>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    roots: Query<(Entity, &TerrainDesc, &GlobalTransform), NotStarted>,
) {
    let mut materials = materials;
    for (root, desc, root_transform) in &roots {
        let Some(loaded) = maps.get(&desc.heightmap) else {
            if server.load_state(&desc.heightmap).is_failed() {
                let reason = "heightmap failed to load (see the asset error above)".to_owned();
                error!("terrain {root}: {reason}");
                commands.entity(root).insert(TerrainFailed(reason));
            }
            continue;
        };
        let (map, layout) = match prepare(desc, loaded, &tuning) {
            Ok(prepared) => prepared,
            Err(reason) => {
                error!("terrain {root}: {reason}");
                commands.entity(root).insert(TerrainFailed(reason));
                continue;
            }
        };
        // Then the textures: a bound image that never loads would hide every chunk (the material never prepares).
        let Some((textures, dropped)) =
            settle_textures(&desc.textures, |handle| texture_state(&server, images.as_deref(), handle))
        else {
            continue;
        };
        if !dropped.is_empty() {
            warn!("terrain {root}: {} failed to load; built without them", dropped.join(", "));
            commands.entity(root).insert(TerrainTextureFallback(dropped));
        }

        let layers = desc.layers.as_deref().unwrap_or(&tuning.material.layers);
        let origin = root_transform.translation();
        let material = materials.as_mut().map_or_else(Handle::default, |assets| {
            assets.add(terrain_material(&tuning.material, layers, &textures, origin, map.size_m()))
        });

        let strides = tuning.lod_strides();
        let input = Arc::new(ChunkBuildInput {
            map: map.clone(),
            holes: desc.holes.clone(),
            layout,
            strides,
            skirt_base_m: tuning.skirt_depth_m,
        });

        let mut jobs = Vec::with_capacity(layout.chunk_count() as usize * LOD_COUNT);
        for index in 0..layout.chunk_count() {
            let Some((cx, cz)) = layout.chunk_coord(index) else { continue };
            let coord = UVec2::new(cx, cz);
            let chunk_origin = chunk_origin(&map, layout, coord);
            let chunk = commands
                .spawn((
                    Name::new(format!("Terrain chunk {cx},{cz}")),
                    TerrainChunk { coord },
                    Transform::from_translation(chunk_origin),
                    ChildOf(root),
                ))
                .id();
            for (lod, &stride) in (0u8..).zip(strides.iter()) {
                jobs.push(ChunkJob { chunk, coord, lod, stride, origin: chunk_origin, shadow: false });
            }
            if let Some(proxy) = tuning.shadow_proxy {
                let stride = strides.get(usize::from(proxy.lod)).copied().unwrap_or(1);
                jobs.push(ChunkJob { chunk, coord, lod: proxy.lod, stride, origin: chunk_origin, shadow: true });
            }
        }
        let target = if desc.lod_distances_m.is_none() { tuning.screen_error } else { None };
        let fixed = desc.lod_distances_m.unwrap_or(tuning.lod_distances_m);
        let margin = tuning.crossfade_margin_m;
        let ranges_task = {
            let input = input.clone();
            AsyncComputeTaskPool::get()
                .spawn(async move { chunk_ranges(&input.map, layout, strides, target, fixed, margin) })
        };
        let focus = cameras
            .iter()
            .next()
            .map(|camera| root_transform.affine().inverse().transform_point3(camera.translation()).xz());
        order_jobs(&mut jobs, focus);

        let collider = desc.collider.then(|| {
            let (map, holes) = (map.clone(), desc.holes.clone());
            AsyncComputeTaskPool::get().spawn(async move { heightfield_collider(&map, holes.as_deref()) })
        });
        let meshes_total = u32::try_from(jobs.len()).unwrap_or(u32::MAX);
        info!(
            "terrain {root}: building {} chunks x {LOD_COUNT} LODs ({} samples, {} m)",
            layout.chunk_count(),
            map.samples(),
            map.size_m()
        );
        commands.entity(root).insert((
            TerrainData { map, holes: desc.holes.clone(), layout, material },
            TerrainBuild {
                input,
                pending: jobs.into(),
                running: Vec::new(),
                finished: VecDeque::new(),
                collider,
                ranges: None,
                ranges_task: Some(ranges_task),
                max_in_flight: tuning.max_tasks_in_flight,
            },
            TerrainBuildProgress { meshes_total, meshes_ready: 0, collider_ready: !desc.collider },
        ));
    }
}

/// Step 2 (see the module doc).
pub fn start_mesh_tasks(mut builds: Query<&mut TerrainBuild>) {
    for mut build in &mut builds {
        let slots = free_task_slots(build.running.len(), build.max_in_flight);
        for _ in 0..slots {
            let Some(job) = build.pending.pop_front() else { break };
            let input = build.input.clone();
            let task = AsyncComputeTaskPool::get().spawn(async move {
                if job.shadow {
                    build_shadow_proxy(&input, job.coord, job.stride, job.origin)
                } else {
                    build_chunk_mesh(&input, job.coord, job.stride, job.origin)
                }
            });
            build.running.push((job, task));
        }
    }
}

/// Step 3 (see the module doc).
pub fn poll_terrain_tasks(
    mut commands: Commands,
    mut builds: Query<(Entity, &mut TerrainBuild, &mut TerrainBuildProgress)>,
) {
    for (root, mut build, mut progress) in &mut builds {
        let build = &mut *build;
        let mut index = 0;
        while let Some((_, task)) = build.running.get_mut(index) {
            if let Some(data) = check_ready(task) {
                let (job, _task) = build.running.swap_remove(index);
                build.finished.push_back((job, data));
            } else {
                index += 1;
            }
        }
        if let Some(task) = build.ranges_task.as_mut()
            && let Some(ranges) = check_ready(task)
        {
            build.ranges_task = None;
            build.ranges = Some(ranges);
        }
        if let Some(task) = build.collider.as_mut()
            && let Some(result) = check_ready(task)
        {
            build.collider = None;
            match result {
                Ok(collider) => {
                    commands.entity(root).insert(collider);
                    progress.collider_ready = true;
                }
                Err(error) => {
                    error!("terrain {root}: collider: {error}");
                    commands.entity(root).insert(TerrainFailed(error.to_string()));
                }
            }
        }
    }
}

/// Step 4 (see the module doc).
pub fn upload_chunk_meshes(
    mut commands: Commands,
    tuning: Res<TerrainTuning>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut builds: Query<(Entity, &TerrainData, &mut TerrainBuild, &mut TerrainBuildProgress)>,
) {
    let mut budget = UploadBudget::new(tuning.upload_budget_bytes_per_frame as usize);
    for (root, data, mut build, mut progress) in &mut builds {
        // Meshes wait for their LOD ranges (computed on a task, `prepare.rs`).
        while build.ranges.is_some()
            && let Some((_, front)) = build.finished.front()
        {
            if !budget.admit(front.byte_len()) {
                break;
            }
            let Some((job, mesh_data)) = build.finished.pop_front() else { break };
            progress.meshes_ready += 1;
            let mesh = match mesh_data.into_mesh() {
                Ok(mesh) => mesh,
                Err(error) => {
                    error!("terrain {root}: chunk {} LOD {} mesh: {error}", job.coord, job.lod);
                    continue;
                }
            };
            if job.shadow {
                let layer = tuning.shadow_proxy.map_or(0, |proxy| usize::from(proxy.layer));
                commands.spawn((
                    Name::new("Shadow proxy"),
                    TerrainShadowProxy,
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(data.material.clone()),
                    RenderLayers::layer(layer),
                    Transform::default(),
                    ChildOf(job.chunk),
                ));
                continue;
            }
            let Some(range) = build
                .ranges
                .as_ref()
                .and_then(|ranges| ranges.get(&job.coord))
                .and_then(|r| r.get(job.lod as usize))
                .cloned()
            else {
                continue;
            };
            let mut lod = commands.spawn((
                Name::new(format!("LOD {}", job.lod)),
                TerrainLod { level: job.lod },
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(data.material.clone()),
                range,
                Transform::default(),
                ChildOf(job.chunk),
            ));
            if tuning.shadow_proxy.is_some() {
                lod.insert(NotShadowCaster);
            }
        }
        let idle = build.pending.is_empty()
            && build.running.is_empty()
            && build.finished.is_empty()
            && build.ranges_task.is_none()
            && build.collider.is_none();
        if idle && progress.is_complete() {
            info!("terrain {root}: ready ({} meshes)", progress.meshes_ready);
            commands.entity(root).remove::<TerrainBuild>().insert(TerrainReady);
        }
    }
}
