//! The region loading stages ("Entering <region>" and the region stage of "Entering the world"):
//! - `CollectionKey::RegionCatalog`: checks that the embedded region catalog is valid and lists the target
//!   region ([`RegionLoadTarget`], written by `logic::world`). Loads nothing; completes at once or fails to
//!   start with the reason (the loading screen then shows it).
//! - `CollectionKey::RegionManifest`: loads the target region's manifest (path from the catalog) and, once
//!   loaded, inserts [`LoadedRegion`].
//!
//! Extension point: terrain, foliage and zone-scene stages are added the same way (a `CollectionKey`, a
//! request function here reading the loaded manifest, a dispatch line in `stages.rs`, a RON entry).

use bevy::prelude::*;

use crate::sdk::assets::embedded::DataError;
use crate::sdk::assets::tracking::TrackedAssets;
use crate::sdk::world::{RegionCatalog, RegionId, RegionLoadTarget, RegionManifest};

/// The loaded manifest of the region being entered. Inserted when the manifest stage completes; the
/// resource's presence means "loaded".
#[derive(Resource, Debug, Clone)]
pub struct LoadedRegion {
    pub region: RegionId,
    pub manifest: Handle<RegionManifest>,
}

/// The target region and its manifest path, or why there is none.
fn target_manifest_path(world: &World) -> Result<(RegionId, String), String> {
    let Some(catalog) = world.get_resource::<RegionCatalog>() else {
        return Err(match world.get_resource::<DataError<RegionCatalog>>() {
            Some(error) => format!("region catalog is invalid: {}", error.errors),
            None => "region catalog is missing".to_owned(),
        });
    };
    let Some(target) = world.get_resource::<RegionLoadTarget>() else {
        return Err("no region selected to load".to_owned());
    };
    let Some(entry) = catalog.region(&target.region) else {
        return Err(format!("region {} is not in the catalog", target.region));
    };
    Ok((entry.id.clone(), entry.manifest.clone()))
}

/// `CollectionKey::RegionCatalog`: nothing to load; an error when the catalog or the target is unusable.
pub fn check_region_catalog(world: &mut World) -> Result<TrackedAssets, String> {
    target_manifest_path(world).map(|_| TrackedAssets::default())
}

/// `CollectionKey::RegionManifest`: starts the typed manifest load and tracks it.
pub fn request_region_manifest(world: &mut World) -> Result<TrackedAssets, String> {
    let (_, path) = target_manifest_path(world)?;
    let Some(server) = world.get_resource::<AssetServer>().cloned() else {
        return Err("no asset server".to_owned());
    };
    let handle: Handle<RegionManifest> = server.load(path);
    Ok(TrackedAssets::from_handles(&server, vec![handle.untyped()]))
}

/// The region whose manifest is loaded AND is the current load target (a stale [`LoadedRegion`] of an earlier
/// visit, or a skipped manifest stage, gives `None`).
pub fn loaded_target_region(world: &World) -> Option<RegionId> {
    let (target, _) = target_manifest_path(world).ok()?;
    let loaded = world.get_resource::<LoadedRegion>()?;
    let manifests = world.get_resource::<Assets<RegionManifest>>()?;
    (loaded.region == target && manifests.contains(loaded.manifest.id())).then_some(target)
}

/// Inserts [`LoadedRegion`] once the manifest stage completed (the asset server returns the same handle).
pub fn insert_loaded_region(world: &mut World) {
    let Ok((region, path)) = target_manifest_path(world) else {
        warn!("region manifest stage finished without a target region");
        return;
    };
    let Some(server) = world.get_resource::<AssetServer>().cloned() else {
        return;
    };
    let manifest: Handle<RegionManifest> = server.load(path);
    world.insert_resource(LoadedRegion { region, manifest });
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::{TimePlugin, TimeUpdateStrategy};

    use super::*;
    use crate::sdk::assets::embedded::EmbeddedData;
    use crate::sdk::world::validate::DataErrors;

    fn app_with(catalog: Option<RegionCatalog>, target: Option<&str>) -> App {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin { file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")), ..default() },
            TimePlugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(50)))
        .add_plugins(crate::sdk::assets::loaders::plugin);
        if let Some(catalog) = catalog {
            app.insert_resource(catalog);
        }
        if let Some(region) = target {
            app.insert_resource(RegionLoadTarget { region: RegionId::new(region).expect("id") });
        }
        app
    }

    #[test]
    fn catalog_check_reports_each_missing_input() {
        let catalog = RegionCatalog::embedded().expect("shipped catalog");
        let mut no_catalog = app_with(None, Some("test_region"));
        assert_eq!(check_region_catalog(no_catalog.world_mut()).err().as_deref(), Some("region catalog is missing"));
        no_catalog.world_mut().insert_resource(DataError::<RegionCatalog>::new(DataErrors(vec![
            crate::sdk::world::validate::WorldDataError::Empty { what: "regions" },
        ])));
        let error = check_region_catalog(no_catalog.world_mut()).expect_err("invalid catalog");
        assert!(error.starts_with("region catalog is invalid"), "{error}");

        let mut no_target = app_with(Some(catalog.clone()), None);
        assert_eq!(check_region_catalog(no_target.world_mut()).err().as_deref(), Some("no region selected to load"));

        let mut unknown = app_with(Some(catalog.clone()), Some("atlantis"));
        assert!(check_region_catalog(unknown.world_mut()).is_err());

        let mut good = app_with(Some(catalog), Some("test_region"));
        assert!(check_region_catalog(good.world_mut()).is_ok_and(|tracked| tracked.0.is_empty()));
    }

    /// The shipped test region manifest loads through the asset server and the loader.
    #[test]
    fn manifest_loads_through_the_asset_server() {
        let catalog = RegionCatalog::embedded().expect("shipped catalog");
        let mut app = app_with(Some(catalog), Some("test_region"));
        let tracked = request_region_manifest(app.world_mut()).expect("request");
        assert_eq!(tracked.0.len(), 1);
        assert_eq!(tracked.0[0].path, "Regions/TestRegion/region.ron");
        let handle = tracked.0[0].handle.clone().typed::<RegionManifest>();
        for _ in 0..10_000 {
            app.update();
            if app.world().resource::<AssetServer>().is_loaded_with_dependencies(&handle) {
                break;
            }
            std::thread::yield_now();
        }
        let manifest = app.world().resource::<Assets<RegionManifest>>().get(&handle).expect("manifest loaded");
        assert_eq!(manifest.id.as_str(), "test_region");

        insert_loaded_region(app.world_mut());
        let loaded = app.world().resource::<LoadedRegion>();
        assert_eq!((loaded.region.as_str(), loaded.manifest.id()), ("test_region", handle.id()));
    }
}
