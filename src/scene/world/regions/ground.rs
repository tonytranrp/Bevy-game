//! The region's ground and sky, spawned on `RegionEntered` (everything `RegionScoped`).
//!
//! - Ground: a terrain root (`TerrainDesc`) from the manifest's terrain section (heightmap path, size override =
//!   the region size, collider and LOD distances as the manifest says), marked `RegionGround`.
//! - If that terrain fails (the heightmap is not baked yet, is a Git LFS pointer, or is unusable) the root is
//!   replaced by the PLACEHOLDER ground (`placeholder.rs`): `warn!` plus a notification. The game still reaches
//!   its region: no panic, no endless loading screen, never an empty world.
//! - Prebuild: a loading stage `TerrainBuild` asks for the ground early (`GroundPrebuildRequested`): it is spawned
//!   with `PrebuiltGround` while the loading screen shows and reused on arrival (no wait for the ground after it).
//! - Grass: the manifest's `terrain.grass_density` mask as `GrassCover` over the terrain (`sdk::foliage`).
//! - Water: the manifest's `terrain.water` file as `WaterSurfaces` (lakes, rivers; `sdk::water`).
//! - Sky: one `Sky` (atmosphere, sun, moon); the game camera picks it up by itself (`scene/camera/spawn.rs`).
//!   The sun follows the world clock and the region's latitude (`logic/time_weather/sky.rs`).

use bevy::prelude::*;

use crate::events::messages::ui::ShowNotification;
use crate::events::messages::world::RegionEntered;
use crate::logic::world::CurrentRegion;
use crate::sdk::assets::handles::region::LoadedRegion;
use crate::sdk::foliage::grass::GrassCover;
use crate::sdk::sky::Sky;
use crate::sdk::terrain::prebuild::{GroundPrebuildRequested, PrebuiltGround};
use crate::sdk::terrain::prepare::TerrainTextureFallback;
use crate::sdk::terrain::{Heightmap, TerrainDesc, TerrainFailed};
use crate::sdk::water::WaterSurfaces;
use crate::sdk::world::{RegionCatalog, RegionGround, RegionId, RegionManifest, RegionScoped};

use super::placeholder::placeholder_heightmap;
use crate::sdk::world::config::RegionVisuals;

/// The manifest's splat maps, loaded linear (they are weights, not colours); none when it names none.
pub fn splat_maps(manifest: &RegionManifest, server: &AssetServer) -> [Option<Handle<Image>>; 2] {
    let load = |path: &String| -> Handle<Image> {
        server
            .load_builder()
            .with_settings(|settings: &mut bevy::image::ImageLoaderSettings| settings.is_srgb = false)
            .load(path.clone())
    };
    match &manifest.terrain.splat_maps {
        Some([first, second]) => [Some(load(first)), Some(load(second))],
        None => [None, None],
    }
}

/// The terrain description of a manifest (the heightmap handle comes from the caller).
pub fn terrain_desc(manifest: &RegionManifest, heightmap: Handle<Heightmap>) -> TerrainDesc {
    let mut desc = TerrainDesc::new(heightmap);
    desc.size_m = Some(manifest.terrain.size_m);
    desc.collider = manifest.terrain.collider;
    desc.lod_distances_m = manifest.terrain.lod_distances_m;
    desc
}

/// The region's display name (catalog), or its id.
pub fn region_name(catalog: Option<&RegionCatalog>, region: &crate::sdk::world::RegionId) -> String {
    catalog
        .and_then(|catalog| catalog.region(region))
        .map_or_else(|| region.to_string(), |entry| entry.display_name.clone())
}

/// The ground root of `region` (terrain + splats, `RegionGround`, `RegionScoped`); returns its heightmap.
fn spawn_ground(
    commands: &mut Commands,
    manifest: &RegionManifest,
    region: &RegionId,
    server: &AssetServer,
    prebuilt: bool,
) -> Handle<Heightmap> {
    let heightmap: Handle<Heightmap> = server.load(manifest.terrain.heightmap.clone());
    let mut desc = terrain_desc(manifest, heightmap.clone());
    desc.textures.splat_maps = splat_maps(manifest, server);
    let mut root = commands.spawn((
        Name::new(format!("Terrain {region}")),
        desc,
        RegionGround { placeholder: false },
        RegionScoped(region.clone()),
    ));
    if prebuilt {
        root.insert(PrebuiltGround { region: region.to_string() });
    }
    heightmap
}

/// Answers `GroundPrebuildRequested` (loading stage `TerrainBuild`, `sdk::terrain::prebuild`): spawns the ground of
/// the region being loaded, so it builds behind the loading screen. A stale or earlier prebuilt root goes first.
pub(super) fn prebuild_ground(
    mut commands: Commands,
    request: Option<Res<GroundPrebuildRequested>>,
    loaded: Option<Res<LoadedRegion>>,
    manifests: Res<Assets<RegionManifest>>,
    server: Res<AssetServer>,
    existing: Query<Entity, With<PrebuiltGround>>,
) {
    if request.is_none() {
        return;
    }
    let Some(manifest) = loaded.as_deref().and_then(|loaded| manifests.get(&loaded.manifest).map(|m| (loaded, m)))
    else {
        return;
    };
    let (loaded, manifest) = manifest;
    commands.remove_resource::<GroundPrebuildRequested>();
    for root in &existing {
        commands.entity(root).despawn();
    }
    spawn_ground(&mut commands, manifest, &loaded.region, &server, true);
    info!("region {}: ground prebuilding during the loading screen", loaded.region);
}

/// On `RegionEntered`: the terrain root (or the one prebuilt while loading), grass, water and the sky.
pub(super) fn present_region(
    mut commands: Commands,
    mut entered: MessageReader<RegionEntered>,
    current: Res<CurrentRegion>,
    server: Res<AssetServer>,
    prebuilt: Query<(Entity, &PrebuiltGround, &TerrainDesc)>,
) {
    let Some(visit) = current.just_entered(&mut entered) else {
        return;
    };
    let manifest = &visit.manifest;
    let mut reused = None;
    for (root, ground, desc) in &prebuilt {
        if ground.region == visit.region.as_str() && reused.is_none() {
            reused = Some(desc.heightmap.clone());
            commands.entity(root).remove::<PrebuiltGround>();
        } else {
            commands.entity(root).despawn();
        }
    }
    let heightmap = match reused {
        Some(heightmap) => heightmap,
        None => spawn_ground(&mut commands, manifest, &visit.region, &server, false),
    };
    commands.spawn((Name::new(format!("Sky {}", visit.region)), Sky, RegionScoped(visit.region.clone())));
    if let Some(path) = &manifest.terrain.grass_density {
        let density = server
            .load_builder()
            .with_settings(|settings: &mut bevy::image::ImageLoaderSettings| settings.is_srgb = false)
            .load(path.clone());
        commands.spawn((
            Name::new(format!("Grass {}", visit.region)),
            GrassCover { heightmap, density },
            RegionScoped(visit.region.clone()),
        ));
    }
    if let Some(path) = &manifest.terrain.water {
        commands.spawn((
            Name::new(format!("Water {}", visit.region)),
            WaterSurfaces { data: server.load(path.clone()) },
            RegionScoped(visit.region.clone()),
        ));
    }
}

/// A failed region ground is replaced by the placeholder (once; a failed placeholder is only reported).
pub(super) fn replace_failed_ground(
    mut commands: Commands,
    failed: Query<(Entity, &RegionGround, &RegionScoped, &TerrainFailed), Added<TerrainFailed>>,
    current: Res<CurrentRegion>,
    catalog: Option<Res<RegionCatalog>>,
    visuals: Res<RegionVisuals>,
    mut maps: ResMut<Assets<Heightmap>>,
    mut notes: MessageWriter<ShowNotification>,
) {
    for (root, ground, scope, TerrainFailed(reason)) in &failed {
        let name = region_name(catalog.as_deref(), &scope.0);
        let seconds = visuals.feedback.notification_secs;
        if ground.placeholder {
            error!("region {}: the placeholder ground failed too: {reason}", scope.0);
            notes.write(ShowNotification { text: format!("The ground of {name} could not be built"), seconds });
            continue;
        }
        let Some(visit) = current.visit().filter(|visit| visit.region == scope.0) else {
            continue;
        };
        commands.entity(root).despawn();
        match placeholder_heightmap(&visit.manifest, visuals.placeholder_ground) {
            Ok(map) => {
                warn!("region {}: terrain unavailable ({reason}); using the placeholder ground", scope.0);
                let mut desc = terrain_desc(&visit.manifest, maps.add(map));
                desc.collider = true;
                commands.spawn((
                    Name::new(format!("Placeholder ground {} (terrain not baked)", scope.0)),
                    desc,
                    RegionGround { placeholder: true },
                    RegionScoped(scope.0.clone()),
                ));
                notes.write(ShowNotification {
                    text: format!("Terrain of {name} is not baked yet: placeholder ground"),
                    seconds,
                });
            }
            Err(error) => {
                error!("region {}: no placeholder ground either: {error}", scope.0);
                notes.write(ShowNotification { text: format!("The ground of {name} could not be built"), seconds });
            }
        }
    }
}

/// A terrain built without some of its textures (`sdk::terrain::prepare`: they failed to load): one toast.
pub(super) fn toast_texture_fallback(
    grounds: Query<(&TerrainTextureFallback, &RegionScoped), Added<TerrainTextureFallback>>,
    catalog: Option<Res<RegionCatalog>>,
    visuals: Res<RegionVisuals>,
    mut notes: MessageWriter<ShowNotification>,
) {
    for (TerrainTextureFallback(dropped), scope) in &grounds {
        let name = region_name(catalog.as_deref(), &scope.0);
        warn!("region {}: terrain without {}", scope.0, dropped.join(", "));
        notes.write(ShowNotification {
            text: format!("Terrain textures of {name} are missing: plain ground colours"),
            seconds: visuals.feedback.notification_secs,
        });
    }
}

/// Despawns every ground root prebuilt for a region that was never entered (e.g. the loading screen was left).
pub(super) fn drop_prebuilt_ground(mut commands: Commands, prebuilt: Query<Entity, With<PrebuiltGround>>) {
    for root in &prebuilt {
        commands.entity(root).despawn();
    }
}
