//! `assets/Cape/Cloth/cloth_spec.json`: cloth simulation settings (pins, colliders).
//! Only the header is read now; `sdk/cloth` reads the rest later.

use bevy::prelude::*;
use bevy_common_assets::json::JsonAssetPlugin;
use serde::Deserialize;

/// The cloth spec header. Unknown JSON fields are ignored.
#[derive(Asset, TypePath, Debug, Deserialize)]
#[expect(dead_code, reason = "read by the planned cloth simulation in sdk/cloth")]
pub struct ClothSpec {
    /// "cape-cloth-spec".
    pub format: String,
    /// Spec revision number.
    pub version: u32,
}

/// Registers the `ClothSpec` JSON loader.
pub fn plugin(app: &mut App) {
    // A typed handle picks this loader (bevy_asset-0.20.1/src/server/loaders.rs:155-238),
    // so it can share ".json" with `PartsManifest`.
    app.add_plugins(JsonAssetPlugin::<ClothSpec>::new(&["json"]));
}

#[cfg(test)]
mod tests {
    use bevy::asset::LoadState;
    use bevy::time::TimePlugin;

    use super::*;
    use crate::sdk::assets::loaders::parts_manifest::{self, PartsManifest};

    /// Two JSON loaders share ".json": each typed load must pick its own loader.
    #[test]
    fn typed_json_loads_pick_their_loader() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default(), TimePlugin))
            .add_plugins((parts_manifest::plugin, plugin));
        let server = app.world().resource::<AssetServer>().clone();
        let spec: Handle<ClothSpec> = server.load("Cape/Cloth/cloth_spec.json");
        let manifest: Handle<PartsManifest> = server.load("Body/manifest.json");

        let mut settled = false;
        for _ in 0..100_000 {
            app.update();
            let states = [server.load_state(&spec), server.load_state(&manifest)];
            assert!(!states.iter().any(LoadState::is_failed), "a typed json load failed: {states:?}");
            if states.iter().all(LoadState::is_loaded) {
                settled = true;
                break;
            }
            std::thread::yield_now();
        }
        assert!(settled, "json assets did not load");

        let specs = app.world().resource::<Assets<ClothSpec>>();
        let spec = specs.get(&spec).expect("cloth spec loaded");
        assert_eq!(spec.format, "cape-cloth-spec");
        let manifests = app.world().resource::<Assets<PartsManifest>>();
        assert_eq!(manifests.get(&manifest).expect("manifest loaded").0.len(), 2);
    }
}
