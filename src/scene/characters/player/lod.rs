//! Player body LOD + shadow proxy. When a Sentinel instance is bound ([`SentinelModel`], `sentinel.rs`), its
//! levels from the LOD file (`Rig/export/lod/Sentinel_Lod.glb`, `tools/mesh_lod`) are spawned under the
//! instance and skinned to the instance's OWN joint entities (matched by name), so the one animation player
//! drives every level and the animation runs once. The base glb's meshes are hidden.
//!
//! - Levels: one entity per primitive (<= 5 per level: one per distinct material), a [`VisibilityRange`]
//!   each (dithered crossfade, `CharacterLodTuning`), `NotShadowCaster`.
//! - Shadow proxy: positions + skinning only, on the tuning's `shadow_layer`: cameras (layer 0) never draw
//!   it, every shadow-casting light gets that layer added, so it is drawn into shadow maps only
//!   (`bevy_light::check_dir_light_mesh_visibility` tests the light's layers against the mesh's).
//!
//! Dev (`--features dev`): `SENTINEL_PLAYER_LOD=off` keeps the base meshes (before/after measurements),
//! `SENTINEL_PLAYER_LOD=<n>` shows level `n` at every distance (captures of one level).
//!
//! When the LOD file is missing, stale (a joint it names is not in the instance) or a level mesh is absent,
//! nothing is spawned and the base meshes stay: full detail, the old cost, never a broken body.

use std::collections::HashMap;

use bevy::camera::visibility::{DynamicSkinnedMeshBounds, RenderLayers, VisibilityRange};
use bevy::gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode, GltfSkin};
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::pbr::gltf::standard_material_from_gltf_material;
use bevy::prelude::*;

use super::sentinel::SentinelModel;
use crate::sdk::assets::handles::sentinel_lod::SentinelLodAssets;
use crate::sdk::assets::handles::visor::VisorMask;
use crate::sdk::render::character_lod::{CharacterLodTuning, VisorGlowTuning};

/// On a Sentinel instance root whose LODs are active.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct SentinelLod {
    /// Every level's mesh entities, level by level.
    pub levels: Vec<Vec<Entity>>,
    pub shadow: Option<Entity>,
    /// Base meshes hidden in favour of the levels.
    pub replaced: Vec<Entity>,
}

/// A mesh entity of a LOD level (`level` = index in the tuning's levels).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LodMesh {
    pub level: usize,
}

/// The shadow-only proxy mesh entity.
#[derive(Component, Debug, Clone, Copy)]
pub struct ShadowProxy;

/// A base mesh hidden because a LOD level replaces it.
#[derive(Component, Debug, Clone, Copy)]
pub struct ReplacedByLod;

pub(super) fn plugin(app: &mut App) {
    app.add_observer(attach_lods).add_systems(
        PostUpdate,
        add_shadow_layer_to_lights.before(bevy::camera::visibility::VisibilitySystems::CheckVisibility),
    );
}

/// Dev override of the level choice (`SENTINEL_PLAYER_LOD`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LodOverride {
    /// Levels by distance (the tuning).
    Auto,
    /// No LODs: the base meshes show.
    Off,
    /// Only this level, at every distance.
    Force(usize),
}

/// Pure: parses `SENTINEL_PLAYER_LOD` (`off`, a level index; anything else = auto).
pub fn parse_override(value: Option<&str>) -> LodOverride {
    match value.map(str::trim) {
        Some("off" | "none") => LodOverride::Off,
        Some(text) => text.parse().map_or(LodOverride::Auto, LodOverride::Force),
        None => LodOverride::Auto,
    }
}

fn lod_override() -> LodOverride {
    if cfg!(feature = "dev") {
        parse_override(std::env::var("SENTINEL_PLAYER_LOD").ok().as_deref())
    } else {
        LodOverride::Auto
    }
}

/// Everything the attach needs from the LOD file.
#[derive(bevy::ecs::system::SystemParam)]
struct LodInputs<'w, 's> {
    lod: Option<Res<'w, SentinelLodAssets>>,
    tuning: Option<Res<'w, CharacterLodTuning>>,
    gltfs: Res<'w, Assets<Gltf>>,
    gltf_meshes: Res<'w, Assets<GltfMesh>>,
    gltf_skins: Res<'w, Assets<GltfSkin>>,
    gltf_nodes: Res<'w, Assets<GltfNode>>,
    gltf_materials: Res<'w, Assets<GltfMaterial>>,
    visor_mask: Option<Res<'w, VisorMask>>,
    children: Query<'w, 's, &'static Children>,
    names: Query<'w, 's, &'static Name>,
    meshes: Query<'w, 's, (), With<Mesh3d>>,
}

/// What to spawn (resolved before touching the world, so a stale file changes nothing).
struct Plan {
    joints: Vec<Entity>,
    inverse_bindposes: Handle<bevy::mesh::skinning::SkinnedMeshInverseBindposes>,
    /// Per level: (mesh, material index in the LOD file).
    levels: Vec<Vec<(Handle<Mesh>, Option<usize>)>>,
    shadow: Option<Handle<Mesh>>,
}

/// Pure-ish: resolves the LOD file against the instance's joint names. `Err` says why it cannot be used.
fn plan(root: Entity, inputs: &LodInputs) -> Result<Plan, String> {
    let lod = inputs.lod.as_deref().ok_or("the LOD file is not loaded (stage skipped or failed)")?;
    let tuning = inputs.tuning.as_deref().ok_or("no character LOD tuning")?;
    let gltf = inputs.gltfs.get(&lod.gltf).ok_or("the LOD glb is not loaded")?;
    let skin = gltf.skins.first().and_then(|skin| inputs.gltf_skins.get(skin)).ok_or("the LOD glb has no skin")?;
    let by_name: HashMap<&str, Entity> = std::iter::once(root)
        .chain(inputs.children.iter_descendants(root))
        .filter_map(|entity| inputs.names.get(entity).ok().map(|name| (name.as_str(), entity)))
        .collect();
    let mut joints = Vec::with_capacity(skin.joints.len());
    for joint in &skin.joints {
        let name = inputs.gltf_nodes.get(joint).map(|node| node.name.as_str()).ok_or("a LOD joint node is missing")?;
        joints.push(
            *by_name.get(name).ok_or_else(|| format!("joint {name:?} is not in the instance (stale LOD file?)"))?,
        );
    }
    let mesh_of = |name: &str| {
        gltf.named_meshes
            .get(name)
            .and_then(|handle| inputs.gltf_meshes.get(handle))
            .ok_or_else(|| format!("mesh {name:?} is not in the LOD glb"))
    };
    let mut levels = Vec::with_capacity(tuning.levels.len());
    for level in &tuning.levels {
        let primitives = mesh_of(&level.mesh)?
            .primitives
            .iter()
            .map(|primitive| {
                let material = primitive
                    .material
                    .as_ref()
                    .and_then(|material| gltf.materials.iter().position(|handle| handle == material));
                (primitive.mesh.clone(), material)
            })
            .collect();
        levels.push(primitives);
    }
    let shadow = mesh_of(&tuning.shadow_mesh)?.primitives.first().map(|primitive| primitive.mesh.clone());
    Ok(Plan { joints, inverse_bindposes: skin.inverse_bind_matrices.clone(), levels, shadow })
}

/// Pure: the in-game visor glow on a material that uses the original head atlas (`mask` lives in its UVs).
pub fn apply_visor_glow(material: &mut StandardMaterial, visor: &VisorGlowTuning, mask: Handle<Image>) {
    let [red, green, blue] = visor.color;
    material.emissive = LinearRgba::from(Color::srgb(red, green, blue)) * visor.strength;
    material.emissive_texture = Some(mask);
    material.emissive_exposure_weight = visor.exposure_weight;
}

/// Observer: a Sentinel instance was bound; spawn its levels and proxy, hide its base meshes.
fn attach_lods(
    add: On<Add<SentinelModel>>,
    mut commands: Commands,
    inputs: LodInputs,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let root = add.event().entity;
    let choice = lod_override();
    if choice == LodOverride::Off {
        info!("sentinel {root}: LODs off (SENTINEL_PLAYER_LOD=off)");
        return;
    }
    let plan = match plan(root, &inputs) {
        Ok(plan) => plan,
        Err(reason) => {
            warn!("sentinel {root}: LODs not used ({reason}); showing the full-detail base meshes");
            return;
        }
    };
    let (Some(tuning), Some(lod)) = (inputs.tuning.as_deref(), inputs.lod.as_deref()) else { return };
    let Some(gltf) = inputs.gltfs.get(&lod.gltf) else { return };
    // One StandardMaterial per LOD-file material, shared by every level.
    let mut standard: HashMap<usize, Handle<StandardMaterial>> = HashMap::new();
    let mut material_for = |index: Option<usize>| -> Handle<StandardMaterial> {
        let index = index.unwrap_or(usize::MAX);
        standard
            .entry(index)
            .or_insert_with(|| {
                let handle = gltf.materials.get(index);
                let source = handle.and_then(|handle| inputs.gltf_materials.get(handle));
                let mut material = source.map_or_else(StandardMaterial::default, standard_material_from_gltf_material);
                let name = handle.and_then(|handle| {
                    gltf.named_materials.iter().find(|(_, named)| *named == handle).map(|(name, _)| name.as_ref())
                });
                if let (Some(visor), Some(mask), Some(name)) =
                    (tuning.visor.as_ref(), inputs.visor_mask.as_deref(), name)
                    && visor.materials.iter().any(|wanted| wanted == name)
                {
                    apply_visor_glow(&mut material, visor, mask.texture.clone());
                }
                materials.add(material)
            })
            .clone()
    };
    let skinned = || SkinnedMesh { inverse_bindposes: plan.inverse_bindposes.clone(), joints: plan.joints.clone() };
    let ranges = tuning.visibility_ranges();
    let mut levels = Vec::with_capacity(plan.levels.len());
    for (level, (primitives, range)) in plan.levels.iter().zip(ranges).enumerate() {
        let range = match choice {
            LodOverride::Force(forced) if forced == level => VisibilityRange::abrupt(0.0, f32::MAX),
            LodOverride::Force(_) => continue,
            _ => range,
        };
        let mut entities = Vec::with_capacity(primitives.len());
        for (mesh, material) in primitives {
            let entity = commands
                .spawn((
                    Name::new(format!("Sentinel LOD{level}")),
                    LodMesh { level },
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material_for(*material)),
                    skinned(),
                    DynamicSkinnedMeshBounds,
                    range.clone(),
                    NotShadowCaster,
                    Transform::IDENTITY,
                    ChildOf(root),
                ))
                .id();
            entities.push(entity);
        }
        levels.push(entities);
    }
    let shadow = plan.shadow.map(|mesh| {
        commands
            .spawn((
                Name::new("Sentinel shadow proxy"),
                ShadowProxy,
                Mesh3d(mesh),
                MeshMaterial3d(material_for(None)),
                skinned(),
                DynamicSkinnedMeshBounds,
                RenderLayers::layer(tuning.shadow_layer),
                Transform::IDENTITY,
                ChildOf(root),
            ))
            .id()
    });
    let replaced: Vec<Entity> =
        inputs.children.iter_descendants(root).filter(|entity| inputs.meshes.contains(*entity)).collect();
    for entity in &replaced {
        commands.entity(*entity).insert((ReplacedByLod, Visibility::Hidden));
    }
    info!(
        "sentinel {root}: {} LOD levels + {} shadow proxy bound to {} joints; {} base meshes hidden",
        levels.len(),
        usize::from(shadow.is_some()),
        plan.joints.len(),
        replaced.len()
    );
    commands.entity(root).insert(SentinelLod { levels, shadow, replaced });
}

/// Pure: the layers a shadow-casting light needs so the proxy (on `shadow_layer`) lands in its shadow map,
/// or `None` when it already has them.
pub fn layers_with_shadow_proxy(current: Option<&RenderLayers>, shadow_layer: usize) -> Option<RenderLayers> {
    let current = current.cloned().unwrap_or_default();
    if current.intersects(&RenderLayers::layer(shadow_layer)) { None } else { Some(current.with(shadow_layer)) }
}

/// `PostUpdate`, before visibility: every light that casts shadows also sees the proxy layer.
fn add_shadow_layer_to_lights(
    mut commands: Commands,
    tuning: Option<Res<CharacterLodTuning>>,
    proxies: Query<(), With<ShadowProxy>>,
    directional: Query<(Entity, &DirectionalLight, Option<&RenderLayers>)>,
    points: Query<(Entity, &PointLight, Option<&RenderLayers>)>,
    spots: Query<(Entity, &SpotLight, Option<&RenderLayers>)>,
) {
    let Some(tuning) = tuning else { return };
    if proxies.is_empty() {
        return;
    }
    let lights = directional
        .iter()
        .map(|(entity, light, layers)| (entity, light.shadow_maps_enabled, layers))
        .chain(points.iter().map(|(entity, light, layers)| (entity, light.shadow_maps_enabled, layers)))
        .chain(spots.iter().map(|(entity, light, layers)| (entity, light.shadow_maps_enabled, layers)));
    for (entity, casts, layers) in lights {
        if casts && let Some(layers) = layers_with_shadow_proxy(layers, tuning.shadow_layer) {
            commands.entity(entity).insert(layers);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn override_parses_off_levels_and_falls_back_to_auto() {
        assert_eq!(parse_override(None), LodOverride::Auto);
        assert_eq!(parse_override(Some("off")), LodOverride::Off);
        assert_eq!(parse_override(Some(" 2 ")), LodOverride::Force(2));
        assert_eq!(parse_override(Some("auto")), LodOverride::Auto);
    }

    #[test]
    fn lights_gain_the_proxy_layer_once() {
        let added = layers_with_shadow_proxy(None, 7).unwrap();
        assert!(added.intersects(&RenderLayers::layer(0)), "keeps the default layer");
        assert!(added.intersects(&RenderLayers::layer(7)));
        assert!(layers_with_shadow_proxy(Some(&added), 7).is_none(), "already there: no change");
        let custom = RenderLayers::layer(3);
        let added = layers_with_shadow_proxy(Some(&custom), 7).unwrap();
        assert!(added.intersects(&RenderLayers::layer(3)) && !added.intersects(&RenderLayers::layer(0)));
    }

    #[test]
    fn visor_glow_is_masked_and_weighted_by_exposure() {
        let tuning = crate::sdk::render::character_lod::CharacterLodTuning::fallback();
        let visor = tuning.visor.expect("the shipped tuning has a visor glow");
        let mut material = StandardMaterial::default();
        let mask = Handle::<Image>::default();
        apply_visor_glow(&mut material, &visor, mask.clone());
        assert_eq!(material.emissive_texture, Some(mask));
        assert!((material.emissive_exposure_weight - 0.15).abs() < 1e-6);
        assert!((material.emissive.red - 4.0).abs() < 1e-4, "{:?}", material.emissive);
    }
}
