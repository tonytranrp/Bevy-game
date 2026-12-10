//! What each `StageKind` does: start loading, finish (insert resources), fall back
//! when skipped, retry. Exposed as `Command`s so `logic::loading` can queue them.
//!
//! None of these panic: a missing asset server or input becomes a
//! [`StageStartError`] on the stage entity (start) or a logged no-op (the others).

use std::collections::HashSet;

use bevy::asset::{AssetPath, LoadState};
use bevy::prelude::*;
use bevy_asset_loader::{asset_collection::AssetCollection, dynamic_asset::DynamicAssets};

use crate::sdk::assets::handles::{
    CollectionHandles,
    character::{CharacterManifests, CharacterParts, request_character_parts},
    cloth::ClothAssets,
    game::GameAssets,
    menu::MenuSceneAssets,
    region::{check_region_catalog, insert_loaded_region, request_region_manifest},
    sentinel_lod::SentinelLodAssets,
    sentinel_rig::SentinelRigAssets,
    ui::UiFonts,
    visor::VisorMask,
};
use crate::sdk::assets::plan::{CollectionKey, StageKind};
use crate::sdk::assets::tracking::{ItemStatus, RetriedFailures, TrackedAssets, TrackedSummary, failure_of};
use crate::sdk::render::warmup::{PipelineGate, RenderPipelineStatus};
use crate::sdk::terrain::prebuild::{GroundPrebuildRequested, TerrainBuildGate};

/// Inserted on a stage entity when it cannot start (logic turns it into `MissingInput`).
#[derive(Component, Debug, Clone)]
pub struct StageStartError(pub String);

/// Starts loading for `kind`: inserts `TrackedAssets` + `TrackedSummary` (asset stages),
/// a `PipelineGate` (pipeline stage), nothing (stub), or `StageStartError`.
pub fn start_stage(stage: Entity, kind: StageKind, now_secs: f32) -> impl Command {
    move |world: &mut World| {
        let started: Result<Option<TrackedAssets>, String> = match &kind {
            StageKind::Collections(keys) => load_collections(world, keys).map(Some),
            StageKind::CharacterParts => request_character_parts(world).map(Some),
            StageKind::PipelineWarmup { confirm_frames, max_wait_secs } => {
                world.init_resource::<RenderPipelineStatus>();
                if let Ok(mut entity) = world.get_entity_mut(stage) {
                    entity.insert(PipelineGate::new(*confirm_frames, *max_wait_secs, now_secs));
                }
                Ok(None)
            }
            StageKind::TerrainBuild => {
                start_terrain_gate(world, stage, now_secs);
                Ok(None)
            }
            StageKind::Stub => Ok(None),
        };
        let Ok(mut entity) = world.get_entity_mut(stage) else {
            return;
        };
        match started {
            Ok(Some(tracked)) => {
                entity.remove::<(StageStartError, RetriedFailures)>();
                entity.insert((tracked, TrackedSummary::default()));
            }
            Ok(None) => {
                entity.remove::<StageStartError>();
            }
            Err(reason) => {
                entity.insert(StageStartError(reason));
            }
        }
    }
}

/// A `TerrainBuild` stage: when the target region's manifest is loaded, asks the region scene for its ground
/// (`GroundPrebuildRequested`) and follows it; with no loaded region (e.g. an invalid catalog skipped into the
/// fallback level) the gate has nothing to build and the stage completes at once.
fn start_terrain_gate(world: &mut World, stage: Entity, now_secs: f32) {
    let region = crate::sdk::assets::handles::region::loaded_target_region(world);
    if region.is_some() {
        world.insert_resource(GroundPrebuildRequested);
    } else {
        info!("terrain stage: no region is loaded, nothing to build");
    }
    if let Ok(mut entity) = world.get_entity_mut(stage) {
        entity.insert(TerrainBuildGate::new(region.map(|region| region.to_string()), now_secs));
    }
}

/// Inserts the stage's resources once everything is loaded.
pub fn finish_stage(kind: StageKind) -> impl Command {
    move |world: &mut World| {
        let StageKind::Collections(keys) = &kind else {
            return;
        };
        if !world.contains_resource::<AssetServer>() {
            warn!("finish_stage: no AssetServer, collections {keys:?} not inserted");
            return;
        }
        world.init_resource::<DynamicAssets>();
        for key in keys {
            match key {
                CollectionKey::UiFonts => insert_collection::<UiFonts>(world),
                CollectionKey::CharacterManifests => insert_collection::<CharacterManifests>(world),
                CollectionKey::CapeCloth => insert_collection::<ClothAssets>(world),
                CollectionKey::MenuScene => insert_collection::<MenuSceneAssets>(world),
                CollectionKey::GameAssets => insert_collection::<GameAssets>(world),
                CollectionKey::VisorMask => insert_collection::<VisorMask>(world),
                CollectionKey::RegionCatalog => {}
                CollectionKey::RegionManifest => insert_loaded_region(world),
                CollectionKey::SentinelRig => insert_collection::<SentinelRigAssets>(world),
                CollectionKey::SentinelLod => insert_collection::<SentinelLodAssets>(world),
            }
        }
    }
}

/// Puts a safe replacement in place when the player skips a stage:
/// fonts -> the built-in default font, menu scene -> empty, cloth -> none (consumers
/// use `Option<Res<ClothAssets>>`), parts -> only the parts that did not fail.
/// Manifests and game assets are not skippable (plan); the region stages get nothing either (no region = the
/// fallback level of `scene/world/levels`); the visor
/// mask gets nothing either (no `VisorMask` resource = the visor does not glow).
pub fn apply_skip_fallback(kind: StageKind) -> impl Command {
    move |world: &mut World| match &kind {
        StageKind::Collections(keys) => {
            for key in keys {
                match key {
                    CollectionKey::UiFonts if !world.contains_resource::<UiFonts>() => {
                        world.insert_resource(UiFonts::fallback());
                    }
                    CollectionKey::MenuScene
                        if !world.contains_resource::<MenuSceneAssets>()
                            && world.contains_resource::<AssetServer>() =>
                    {
                        world.init_resource::<DynamicAssets>();
                        insert_collection::<MenuSceneAssets>(world);
                    }
                    _ => {}
                }
            }
        }
        StageKind::CharacterParts => keep_unfailed_parts(world),
        StageKind::PipelineWarmup { .. } | StageKind::TerrainBuild | StageKind::Stub => {}
    }
}

/// Asks the asset server to load every unfinished item of `stage` again: the failed ones and the ones whose own
/// file never finished loading (a stalled stage has no failed item: a hung loader is restarted). The root file of
/// each path is reloaded (a forced load: a new load task even while the old one still runs; a glTF reload also
/// re-requests its failed dependencies, e.g. a texture). An item whose file loaded and that only waits for its
/// dependencies is left alone (reloading it would only throw that work away). The items go back to `Loading`.
pub fn retry_unfinished_items(stage: Entity) -> impl Command {
    move |world: &mut World| {
        // A terrain stage has nothing to reload: build the ground again (the scene replaces the old root).
        if world.get_entity(stage).is_ok_and(|entity| entity.contains::<TerrainBuildGate>()) {
            let now = world.get_resource::<Time<Real>>().map_or(0.0, Time::elapsed_secs);
            start_terrain_gate(world, stage, now);
            return;
        }
        let Some(server) = world.get_resource::<AssetServer>().cloned() else {
            return;
        };
        let Ok(mut entity) = world.get_entity_mut(stage) else {
            return;
        };
        let mut previous = entity.take::<RetriedFailures>().unwrap_or_default();
        let Some(mut tracked) = entity.get_mut::<TrackedAssets>() else {
            return;
        };
        let mut reloaded: HashSet<String> = HashSet::new();
        let mut failures_now = Vec::new();
        for (index, item) in tracked.0.iter_mut().enumerate() {
            let file_loaded = matches!(server.get_load_state(item.handle.id()), Some(LoadState::Loaded));
            if item.status == ItemStatus::Loaded || (item.status == ItemStatus::Loading && file_loaded) {
                continue;
            }
            if let Some(error) = failure_of(&server, item.handle.id()) {
                failures_now.push((index, error));
            }
            let root = AssetPath::parse(&item.path).without_label().into_owned();
            if !item.path.is_empty() && reloaded.insert(root.to_string()) {
                server.reload(root);
            }
            item.status = ItemStatus::Loading;
            item.newly_failed = false;
        }
        previous.0.retain(|(index, _)| !failures_now.iter().any(|(new_index, _)| new_index == index));
        previous.0.extend(failures_now);
        entity.insert(previous);
    }
}

fn load_collections(world: &mut World, keys: &[CollectionKey]) -> Result<TrackedAssets, String> {
    let Some(server) = world.get_resource::<AssetServer>().cloned() else {
        return Err("no asset server".to_owned());
    };
    world.init_resource::<DynamicAssets>();
    let mut handles = Vec::new();
    for key in keys {
        handles.extend(match key {
            CollectionKey::UiFonts => typed_handles::<UiFonts>(world),
            CollectionKey::CharacterManifests => typed_handles::<CharacterManifests>(world),
            CollectionKey::CapeCloth => typed_handles::<ClothAssets>(world),
            CollectionKey::MenuScene => typed_handles::<MenuSceneAssets>(world),
            CollectionKey::GameAssets => typed_handles::<GameAssets>(world),
            CollectionKey::VisorMask => typed_handles::<VisorMask>(world),
            CollectionKey::RegionCatalog => check_region_catalog(world).map(|_| Vec::new())?,
            CollectionKey::RegionManifest => {
                request_region_manifest(world)?.0.into_iter().map(|item| item.handle).collect()
            }
            CollectionKey::SentinelRig => typed_handles::<SentinelRigAssets>(world),
            CollectionKey::SentinelLod => typed_handles::<SentinelLodAssets>(world),
        });
    }
    Ok(TrackedAssets::from_handles(&server, handles))
}

/// Starts typed loads of a collection's fields (the derived `create` calls
/// `AssetServer::load` per field) and returns the handles. The collection itself is
/// inserted only by `finish_stage`, so its resource means "loaded".
/// Callers make sure `AssetServer` and `DynamicAssets` exist.
fn typed_handles<C: AssetCollection + CollectionHandles>(world: &mut World) -> Vec<UntypedHandle> {
    C::create(world).handles()
}

/// Callers make sure `AssetServer` and `DynamicAssets` exist (the derived `create`
/// needs both).
fn insert_collection<C: AssetCollection>(world: &mut World) {
    let collection = C::create(world);
    world.insert_resource(collection);
}

/// Skipped parts stage: drop the parts whose scene failed (e.g. a missing glTF) so the
/// showcase only spawns good ones; a part whose only problem is a missing texture is
/// kept and drawn without it. Inserts an empty `CharacterParts` when the stage never
/// got that far.
fn keep_unfailed_parts(world: &mut World) {
    let Some(server) = world.get_resource::<AssetServer>().cloned() else {
        world.init_resource::<CharacterParts>();
        return;
    };
    let Some(current) = world.get_resource::<CharacterParts>() else {
        world.insert_resource(CharacterParts::default());
        return;
    };
    let kept: Vec<_> =
        current.parts.iter().filter(|part| failure_of(&server, part.scene.id().untyped()).is_none()).cloned().collect();
    if kept.len() != current.parts.len() {
        world.insert_resource(CharacterParts::from_parts(kept));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::{TimePlugin, TimeUpdateStrategy};

    use super::*;
    use crate::sdk::assets::tracking;

    /// A one-triangle glTF whose material uses the texture `tex.jpg` (a separate file).
    const GLTF_WITH_TEXTURE: &str = r#"{
  "asset": { "version": "2.0" },
  "scene": 0,
  "scenes": [ { "nodes": [0] } ],
  "nodes": [ { "mesh": 0 } ],
  "meshes": [ { "primitives": [ { "attributes": { "POSITION": 0 }, "material": 0 } ] } ],
  "materials": [ { "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } } ],
  "textures": [ { "source": 0 } ],
  "images": [ { "uri": "tex.jpg" } ],
  "buffers": [ { "byteLength": 36, "uri": "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA" } ],
  "bufferViews": [ { "buffer": 0, "byteOffset": 0, "byteLength": 36 } ],
  "accessors": [ { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                   "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0] } ]
}"#;

    fn real_texture() -> Vec<u8> {
        let path = format!("{}/assets/Arms/textures/Image_0.jpg", env!("CARGO_MANIFEST_DIR"));
        std::fs::read(path).expect("a real jpg texture from the repo")
    }

    /// Assets from `dir`, without the file watcher. With `--features dev` (Bevy's `file_watcher`) the
    /// watcher would see the test write `tex.jpg` and reload it on its own thread, in real time: that
    /// reload could read the half-written file and fail with a new error, racing the retry under test
    /// (the cause of the old flaky `retry_reloads_failed_dependency`). Retries are what these tests check.
    fn test_asset_plugin(dir: &tempfile::TempDir) -> AssetPlugin {
        AssetPlugin {
            file_path: dir.path().to_string_lossy().into_owned(),
            watch_for_changes_override: Some(false),
            ..default()
        }
    }

    fn update_until(app: &mut App, max_updates: usize, what: &str, done: impl Fn(&World) -> bool) {
        for _ in 0..max_updates {
            app.update();
            if done(app.world()) {
                return;
            }
            std::thread::yield_now();
        }
        panic!("{what}: not reached within {max_updates} updates");
    }

    /// An asset whose first load never finishes (a hung loader or a dead IO thread); later loads succeed.
    #[derive(Asset, TypePath, Debug)]
    struct Stuck;

    #[derive(TypePath, Default)]
    struct StuckLoader {
        attempts: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl bevy::asset::AssetLoader for StuckLoader {
        type Asset = Stuck;
        type Settings = ();
        type Error = std::io::Error;

        async fn load(
            &self,
            _reader: &mut dyn bevy::asset::io::Reader,
            _settings: &Self::Settings,
            _load_context: &mut bevy::asset::LoadContext<'_>,
        ) -> Result<Self::Asset, Self::Error> {
            if self.attempts.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                std::future::pending::<()>().await;
            }
            Ok(Stuck)
        }

        fn extensions(&self) -> &[&str] {
            &["stuck"]
        }
    }

    /// F4: retrying a stalled stage restarts the items still loading (a stall has no failed item), so a load
    /// that hung can finish on the retry.
    #[test]
    fn retry_restarts_a_stalled_load() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join("hung.stuck"), b"x").expect("write");
        let loader = StuckLoader::default();
        let attempts = loader.attempts.clone();
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), test_asset_plugin(&dir), TimePlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
            .init_asset::<Stuck>()
            .register_asset_loader(loader)
            .add_plugins(tracking::plugin);
        let server = app.world().resource::<AssetServer>().clone();
        let handle: Handle<Stuck> = server.load("hung.stuck");
        let tracked = TrackedAssets::from_handles(&server, vec![handle.untyped()]);
        let stage = app.world_mut().spawn((tracked, TrackedSummary::default())).id();

        let started = attempts.clone();
        update_until(&mut app, 100_000, "first attempt started", move |_| {
            started.load(std::sync::atomic::Ordering::SeqCst) >= 1
        });
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(item_status(app.world(), stage), ItemStatus::Loading, "stalled: nothing failed, nothing loads");

        app.world_mut().commands().queue(retry_unfinished_items(stage));
        app.world_mut().flush();
        update_until(&mut app, 100_000, "loaded after the retry", |world| {
            item_status(world, stage) == ItemStatus::Loaded
        });
        assert_eq!(attempts.load(std::sync::atomic::Ordering::SeqCst), 2, "the retry started a second load");
    }

    fn item_status(world: &World, stage: Entity) -> ItemStatus {
        world.get::<TrackedAssets>(stage).expect("tracked").0.first().expect("one item").status.clone()
    }

    /// PLAN R1: a glTF whose texture is missing fails (as a dependency failure of the
    /// root glTF); after the texture appears, `retry_unfinished_items` must bring it to
    /// `Loaded`. Also pins down why parts track the root and not `#Scene0`.
    #[test]
    fn retry_reloads_failed_dependency() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join("part.gltf"), GLTF_WITH_TEXTURE).expect("write gltf");

        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            test_asset_plugin(&dir),
            TimePlugin,
            bevy::image::ImagePlugin::default(),
            bevy::mesh::MeshPlugin,
            bevy::world_serialization::WorldSerializationPlugin,
            bevy::gltf::GltfPlugin::default(),
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
        .add_plugins(tracking::plugin);
        // Headless: the real image loader is normally registered by the render plugin.
        app.register_asset_loader(bevy::image::ImageLoader::new(bevy::image::CompressedImageFormats::NONE));
        app.finish();
        app.cleanup();

        let server = app.world().resource::<AssetServer>().clone();
        let scene: Handle<WorldAsset> = server.load("part.gltf#Scene0");
        let root: Handle<bevy::gltf::Gltf> = server.load("part.gltf");
        let tracked = TrackedAssets::from_handles(&server, vec![root.clone().untyped()]);
        assert_eq!(tracked.0[0].path, "part.gltf");
        let stage = app.world_mut().spawn((tracked, TrackedSummary::default())).id();

        update_until(&mut app, 100_000, "first failure", |world| {
            matches!(item_status(world, stage), ItemStatus::Failed(_))
        });
        assert!(
            server.is_loaded_with_dependencies(&scene),
            "#Scene0 reports loaded although its texture failed: track the root glTF"
        );

        std::fs::write(dir.path().join("tex.jpg"), real_texture()).expect("write texture");
        app.world_mut().commands().queue(retry_unfinished_items(stage));
        app.world_mut().flush();
        assert_eq!(item_status(app.world(), stage), ItemStatus::Loading);

        update_until(&mut app, 100_000, "settled after retry", |world| {
            item_status(world, stage) != ItemStatus::Loading
        });
        assert_eq!(item_status(app.world(), stage), ItemStatus::Loaded);
        assert!(server.is_loaded_with_dependencies(&root));
    }

    /// A missing root file that appears later is loaded by a retry too, and a file
    /// that is still missing fails again (a new failure is reported, not hidden).
    #[test]
    fn retry_reloads_failed_root_and_reports_new_failures() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), test_asset_plugin(&dir), TimePlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
            .add_plugins((crate::sdk::assets::loaders::plugin, tracking::plugin));

        let server = app.world().resource::<AssetServer>().clone();
        let spec: Handle<crate::sdk::assets::loaders::cloth_spec::ClothSpec> = server.load("spec.json");
        let tracked = TrackedAssets::from_handles(&server, vec![spec.untyped()]);
        let stage = app.world_mut().spawn((tracked, TrackedSummary::default())).id();

        let failed = |world: &World| matches!(item_status(world, stage), ItemStatus::Failed(_));
        update_until(&mut app, 100_000, "first failure", failed);

        // Retry while still missing: fails again (fresh error), not stuck in Loading.
        app.world_mut().commands().queue(retry_unfinished_items(stage));
        app.world_mut().flush();
        update_until(&mut app, 100_000, "second failure", failed);
        assert!(app.world().get::<TrackedAssets>(stage).expect("tracked").0[0].newly_failed);

        std::fs::write(dir.path().join("spec.json"), r#"{ "format": "cape-cloth-spec", "version": 1 }"#)
            .expect("write spec");
        app.world_mut().commands().queue(retry_unfinished_items(stage));
        app.world_mut().flush();
        update_until(&mut app, 100_000, "loaded after retry", |world| item_status(world, stage) == ItemStatus::Loaded);
        let summary = app.world().get::<TrackedSummary>(stage).expect("summary");
        assert_eq!((summary.loaded, summary.failed), (1, 0));
    }

    #[test]
    fn start_stage_reports_missing_inputs_and_skip_installs_fallbacks() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .add_plugins(crate::sdk::assets::loaders::plugin)
            .init_asset::<Font>();
        let stage = app.world_mut().spawn_empty().id();

        // Parts without manifests: a start error, no panic.
        app.world_mut().commands().queue(start_stage(stage, StageKind::CharacterParts, 0.0));
        app.world_mut().flush();
        assert!(app.world().get::<StageStartError>(stage).is_some());
        assert!(app.world().get::<TrackedAssets>(stage).is_none());

        // Collections start: handles tracked with their paths.
        app.world_mut().commands().queue(start_stage(
            stage,
            StageKind::Collections(vec![CollectionKey::UiFonts, CollectionKey::MenuScene]),
            0.0,
        ));
        app.world_mut().flush();
        assert!(app.world().get::<StageStartError>(stage).is_none());
        let tracked = app.world().get::<TrackedAssets>(stage).expect("tracked");
        let paths: Vec<&str> = tracked.0.iter().map(|item| item.path.as_str()).collect();
        assert_eq!(paths, ["fonts/Horizon.ttf"]);

        // Skips: default font, empty menu scene, empty parts.
        for kind in [
            StageKind::Collections(vec![CollectionKey::UiFonts, CollectionKey::MenuScene]),
            StageKind::CharacterParts,
            StageKind::Collections(vec![CollectionKey::CapeCloth]),
        ] {
            app.world_mut().commands().queue(apply_skip_fallback(kind));
        }
        app.world_mut().flush();
        let fonts = app.world().resource::<UiFonts>();
        assert_eq!(fonts.display_font, Handle::<Font>::default());
        assert!(app.world().contains_resource::<MenuSceneAssets>());
        assert!(app.world().resource::<CharacterParts>().parts.is_empty());
        assert!(!app.world().contains_resource::<ClothAssets>());

        // Stub and pipeline stages.
        app.world_mut().commands().queue(start_stage(stage, StageKind::Stub, 0.0));
        app.world_mut().commands().queue(start_stage(
            stage,
            StageKind::PipelineWarmup { confirm_frames: 5, max_wait_secs: 20.0 },
            3.0,
        ));
        app.world_mut().flush();
        assert!(app.world().contains_resource::<RenderPipelineStatus>());
        let gate = app.world().get::<PipelineGate>(stage).expect("gate");
        assert_eq!((gate.confirm_frames, gate.started_at_secs), (5, 3.0));
    }
}
