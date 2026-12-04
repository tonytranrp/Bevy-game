//! Tracks a list of asset handles: loaded / failed counts and the last finished file,
//! for loading screens.
//!
//! A loading stage entity carries [`TrackedAssets`] (the handles) and
//! [`TrackedSummary`] (counts). [`poll_tracked_assets`] asks the `AssetServer` about
//! every handle that is still loading, once per frame, and writes the summary only
//! when it changed.

use std::sync::Arc;

use bevy::asset::{AssetLoadError, LoadState, RecursiveDependencyLoadState, UntypedAssetId};
use bevy::prelude::*;

use crate::sdk::schedule::GameSet;

/// Load status of one tracked asset.
#[derive(Debug, Clone, PartialEq)]
pub enum ItemStatus {
    /// Not finished yet (also after a retry was requested).
    Loading,
    /// The asset and all its dependencies are loaded.
    Loaded,
    /// The asset or one of its dependencies failed; the asset server's error text.
    Failed(String),
}

/// One asset a stage waits for.
#[derive(Debug, Clone)]
pub struct TrackedItem {
    /// Keeps the asset alive and identifies it.
    pub handle: UntypedHandle,
    /// Asset path as text, e.g. `Arms/Left/01_Shoulder/Left_01_Shoulder.gltf#Scene0`.
    pub path: String,
    /// Current status (only moves away from `Loading` in [`poll_tracked_assets`]).
    pub status: ItemStatus,
    /// Set when this item turned `Failed`; cleared by the reader that reports it.
    pub newly_failed: bool,
}

/// The assets a loading stage waits for.
#[derive(Component, Debug, Clone, Default)]
pub struct TrackedAssets(pub Vec<TrackedItem>);

/// Counts derived from [`TrackedAssets`], updated every frame (only when they change).
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct TrackedSummary {
    /// Number of tracked items.
    pub total: u32,
    /// Items loaded with all dependencies.
    pub loaded: u32,
    /// Items that failed (and were not retried since).
    pub failed: u32,
    /// File name (no folders, no label) of the last asset that finished.
    pub last_loaded: Option<String>,
    /// Real time of the last finish or failure (stall detection). Also set when the
    /// counts change because of a retry.
    pub last_change_secs: f32,
}

/// Failures that were already reported when a retry was requested
/// (`stages::retry_failed_items`), per item index.
///
/// The asset server resets a retried asset's state asynchronously, so for a frame or
/// two it may still report the old failure. An item whose failure is the very same
/// error (same `Arc`) is still treated as loading; a new failure has a new error.
#[derive(Component, Debug, Clone, Default)]
pub struct RetriedFailures(pub Vec<(usize, Arc<AssetLoadError>)>);

impl RetriedFailures {
    fn is_stale(&self, index: usize, error: &Arc<AssetLoadError>) -> bool {
        self.0
            .iter()
            .any(|(stale_index, stale)| *stale_index == index && Arc::ptr_eq(stale, error))
    }
}

impl TrackedAssets {
    /// Tracks `handles`, reading their paths from the asset server.
    pub fn from_handles(server: &AssetServer, handles: Vec<UntypedHandle>) -> Self {
        Self(
            handles
                .into_iter()
                .map(|handle| TrackedItem {
                    path: server
                        .get_path(handle.id())
                        .map(|path| path.to_string())
                        .unwrap_or_default(),
                    handle,
                    status: ItemStatus::Loading,
                    newly_failed: false,
                })
                .collect(),
        )
    }

    /// The summary counts of the current item statuses (time fields untouched).
    fn counts(&self) -> (u32, u32, u32) {
        let count = |wanted: fn(&ItemStatus) -> bool| {
            u32::try_from(self.0.iter().filter(|item| wanted(&item.status)).count()).unwrap_or(u32::MAX)
        };
        (
            u32::try_from(self.0.len()).unwrap_or(u32::MAX),
            count(|status| matches!(status, ItemStatus::Loaded)),
            count(|status| matches!(status, ItemStatus::Failed(_))),
        )
    }
}

/// Polls the asset server for every tracked item that is still loading.
/// `GameSet::Input`, `run_if(any_with_component::<TrackedAssets>)`.
pub fn poll_tracked_assets(
    server: Res<AssetServer>,
    time: Res<Time<Real>>,
    mut tracked: Query<(
        &mut TrackedAssets,
        &mut TrackedSummary,
        Option<&mut RetriedFailures>,
    )>,
) {
    let now = time.elapsed_secs();
    for (mut assets, mut summary, retried) in &mut tracked {
        // Read pass first: no change-detection noise when nothing happened.
        let mut updates: Vec<(usize, ItemStatus)> = Vec::new();
        let mut settled: Vec<usize> = Vec::new();
        for (index, item) in assets.0.iter().enumerate() {
            if item.status != ItemStatus::Loading {
                continue;
            }
            let id = item.handle.id();
            if server.is_loaded_with_dependencies(id) {
                updates.push((index, ItemStatus::Loaded));
                settled.push(index);
                continue;
            }
            match failure_of(&server, id) {
                Some(error) if retried.as_ref().is_some_and(|stale| stale.is_stale(index, &error)) => {}
                Some(error) => {
                    updates.push((index, ItemStatus::Failed(error.to_string())));
                    settled.push(index);
                }
                // The state moved on from any earlier failure.
                None => settled.push(index),
            }
        }

        if let Some(mut retried) = retried
            && retried.0.iter().any(|(index, _)| settled.contains(index))
        {
            retried.0.retain(|(index, _)| !settled.contains(index));
        }

        let mut last_loaded = summary.last_loaded.clone();
        if !updates.is_empty() {
            for (index, status) in updates {
                let Some(item) = assets.0.get_mut(index) else {
                    continue;
                };
                match status {
                    ItemStatus::Loaded => last_loaded = Some(file_name(&item.path)),
                    ItemStatus::Failed(_) => item.newly_failed = true,
                    ItemStatus::Loading => {}
                }
                item.status = status;
            }
        }

        let (total, loaded, failed) = assets.counts();
        let counts_changed = (total, loaded, failed) != (summary.total, summary.loaded, summary.failed);
        let new_summary = TrackedSummary {
            total,
            loaded,
            failed,
            last_loaded,
            last_change_secs: if counts_changed { now } else { summary.last_change_secs },
        };
        summary.set_if_neq(new_summary);
    }
}

/// The error of a failed asset (or of its first failed dependency), if any.
pub(crate) fn failure_of(server: &AssetServer, id: UntypedAssetId) -> Option<Arc<AssetLoadError>> {
    match server.get_recursive_dependency_load_state(id) {
        Some(RecursiveDependencyLoadState::Failed(error)) => Some(error),
        _ => match server.get_load_state(id) {
            Some(LoadState::Failed(error)) => Some(error),
            _ => None,
        },
    }
}

/// `Arms/Left/01_Shoulder/Left_01_Shoulder.gltf#Scene0` -> `Left_01_Shoulder.gltf`.
pub fn file_name(path: &str) -> String {
    let without_label = path.split('#').next().unwrap_or(path);
    without_label
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(without_label)
        .to_owned()
}

/// Adds [`poll_tracked_assets`].
pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        poll_tracked_assets
            .in_set(GameSet::Input)
            .run_if(any_with_component::<TrackedAssets>),
    );
}

#[cfg(test)]
mod tests {
    use bevy::time::{TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;

    use super::*;
    use crate::sdk::assets::loaders::parts_manifest::{self, PartsManifest};

    fn update_until(app: &mut App, max_updates: usize, done: impl Fn(&World) -> bool) {
        for _ in 0..max_updates {
            app.update();
            if done(app.world()) {
                return;
            }
            std::thread::yield_now();
        }
        panic!("tracked assets did not settle within {max_updates} updates");
    }

    #[test]
    fn file_name_strips_folders_and_label() {
        assert_eq!(file_name("Arms/Left/01_Shoulder/Left_01_Shoulder.gltf#Scene0"), "Left_01_Shoulder.gltf");
        assert_eq!(file_name("fonts/Horizon.ttf"), "Horizon.ttf");
        assert_eq!(file_name("plain.json"), "plain.json");
        assert_eq!(file_name(""), "");
    }

    #[test]
    fn poll_counts_loaded_and_failed() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default(), TimePlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
            .add_plugins((parts_manifest::plugin, plugin));

        let server = app.world().resource::<AssetServer>().clone();
        let good: Handle<PartsManifest> = server.load("Arms/manifest.json");
        let missing: Handle<PartsManifest> = server.load("does_not_exist.json");
        let tracked = TrackedAssets::from_handles(&server, vec![good.untyped(), missing.untyped()]);
        assert_eq!(tracked.0[1].path, "does_not_exist.json");
        let stage = app.world_mut().spawn((tracked, TrackedSummary::default())).id();

        update_until(&mut app, 100_000, |world| {
            world
                .get::<TrackedSummary>(stage)
                .is_some_and(|summary| summary.loaded + summary.failed == 2)
        });

        let summary = app.world().get::<TrackedSummary>(stage).cloned().expect("summary");
        assert_eq!((summary.total, summary.loaded, summary.failed), (2, 1, 1));
        assert_eq!(summary.last_loaded.as_deref(), Some("manifest.json"));

        let items = &app.world().get::<TrackedAssets>(stage).expect("tracked").0;
        assert_eq!(items[0].status, ItemStatus::Loaded);
        assert!(!items[0].newly_failed);
        assert!(matches!(items[1].status, ItemStatus::Failed(ref text) if !text.is_empty()));
        assert!(items[1].newly_failed);

        // The reader clears the flag; a settled failure is never reported again.
        if let Some(mut tracked) = app.world_mut().get_mut::<TrackedAssets>(stage) {
            for item in &mut tracked.0 {
                item.newly_failed = false;
            }
        }
        for _ in 0..5 {
            app.update();
        }
        let items = &app.world().get::<TrackedAssets>(stage).expect("tracked").0;
        assert!(!items[1].newly_failed);
        assert_eq!(app.world().get::<TrackedSummary>(stage), Some(&summary));
    }
}
