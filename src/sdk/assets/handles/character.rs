//! The character: part manifests (loaded during `AppState::Boot`) and the static armour
//! parts built from them ([`CharacterParts`], loaded by the boot "armour parts" stage).

use bevy::{gltf::Gltf, prelude::*};
use bevy_asset_loader::prelude::*;

use crate::sdk::assets::loaders::parts_manifest::PartsManifest;
use crate::sdk::assets::tracking::TrackedAssets;

/// glTF scene label loaded for every part.
const PART_SCENE_LABEL: &str = "Scene0";
/// Manifest entries under this folder are simulated cloth, not static parts.
const CLOTH_FOLDER: &str = "Cloth/";

#[derive(AssetCollection, Resource)]
pub struct CharacterManifests {
    #[asset(path = "Arms/manifest.json")]
    pub arms: Handle<PartsManifest>,
    #[asset(path = "Legs/manifest.json")]
    pub legs: Handle<PartsManifest>,
    #[asset(path = "Body/manifest.json")]
    pub body: Handle<PartsManifest>,
    #[asset(path = "Cape/manifest.json")]
    pub cape: Handle<PartsManifest>,
}

impl CharacterManifests {
    /// `(region folder, manifest)` pairs, in a fixed order.
    pub fn regions(&self) -> [(&'static str, &Handle<PartsManifest>); 4] {
        [("Arms", &self.arms), ("Legs", &self.legs), ("Body", &self.body), ("Cape", &self.cape)]
    }
}

impl crate::sdk::assets::handles::CollectionHandles for CharacterManifests {
    fn handles(&self) -> Vec<UntypedHandle> {
        self.regions().into_iter().map(|(_, handle)| handle.clone().untyped()).collect()
    }
}

/// One static armour part, ready to spawn with `WorldAssetRoot(part.scene.clone())`.
#[derive(Debug, Clone)]
pub struct CharacterPart {
    /// Region folder: "Arms", "Legs", "Body" or "Cape".
    pub region: &'static str,
    /// Blender object name, e.g. "Left_01_Shoulder".
    pub object_name: String,
    /// Path inside the region folder, from the manifest.
    pub file: String,
    /// Pivot height in glTF space (y up), from `pivot_gltf_yup`.
    pub pivot_y: f32,
    /// The part's `#Scene0`.
    pub scene: Handle<WorldAsset>,
}

/// Every static part (cloth excluded), sorted feet first. Inserted when the parts
/// stage starts; holding the handles keeps the parts loaded for the main menu.
#[derive(Resource, Debug, Clone, Default)]
pub struct CharacterParts {
    /// Parts in ascending `pivot_y`.
    pub parts: Vec<CharacterPart>,
    /// Lowest pivot height (0.0 when there are no parts).
    pub min_pivot_y: f32,
    /// Highest pivot height (0.0 when there are no parts).
    pub max_pivot_y: f32,
}

impl CharacterParts {
    /// Builds the resource and its pivot range from parts sorted feet first.
    pub fn from_parts(parts: Vec<CharacterPart>) -> Self {
        let (min_pivot_y, max_pivot_y) = pivot_range(parts.iter().map(|part| part.pivot_y));
        Self { parts, min_pivot_y, max_pivot_y }
    }
}

/// What to load for one part (pure, testable without an asset server).
#[derive(Debug, Clone, PartialEq)]
pub struct PartRequest {
    /// Region folder.
    pub region: &'static str,
    /// Blender object name.
    pub object_name: String,
    /// Path inside the region folder.
    pub file: String,
    /// Pivot height in glTF space (y up).
    pub pivot_y: f32,
    /// "<Region>/<file>#Scene0".
    pub path: String,
}

/// Builds the part list from loaded manifests: skips `Cloth/` (simulated cape),
/// sorts by pivot height (feet first). Entries without a pivot sort at height 0.
pub fn plan_parts(manifests: &[(&'static str, &PartsManifest)]) -> Vec<PartRequest> {
    let mut requests: Vec<PartRequest> = manifests
        .iter()
        .flat_map(|&(region, manifest)| {
            manifest
                .0
                .iter()
                .filter(|entry| !entry.file.starts_with(CLOTH_FOLDER))
                .map(move |entry| PartRequest {
                    region,
                    object_name: entry.object_name.clone(),
                    file: entry.file.clone(),
                    pivot_y: entry.pivot_gltf_yup.map_or(0.0, |[_, y, _]| y),
                    path: format!("{region}/{}#{PART_SCENE_LABEL}", entry.file),
                })
        })
        .collect();
    requests.sort_by(|a, b| a.pivot_y.total_cmp(&b.pivot_y));
    requests
}

/// Used by `stages::start_stage` for `StageKind::CharacterParts`: reads the loaded
/// manifests, starts every part load, inserts [`CharacterParts`], returns the tracked
/// list. Errors (manifests not loaded, no asset server) are returned as text.
///
/// The tracked handle of each part is its root glTF (`Handle<Gltf>`, same load as the
/// `#Scene0` sub-asset): only the root's recursive dependency state includes the
/// textures. The `#Scene0` sub-asset reports `Loaded` while a texture is still loading
/// or has failed (verified by `stages::tests::retry_reloads_failed_dependency`).
pub fn request_character_parts(world: &mut World) -> Result<TrackedAssets, String> {
    let requests = {
        let Some(manifests) = world.get_resource::<CharacterManifests>() else {
            return Err("character manifests are not loaded".to_owned());
        };
        let Some(store) = world.get_resource::<Assets<PartsManifest>>() else {
            return Err("no manifest storage (PartsManifest asset not registered)".to_owned());
        };
        let mut pairs = Vec::new();
        for (region, handle) in manifests.regions() {
            let Some(manifest) = store.get(handle) else {
                return Err(format!("manifest for {region} is not loaded"));
            };
            pairs.push((region, manifest));
        }
        plan_parts(&pairs)
    };

    let Some(server) = world.get_resource::<AssetServer>().cloned() else {
        return Err("no asset server".to_owned());
    };
    let parts: Vec<CharacterPart> = requests
        .into_iter()
        .map(|request| CharacterPart {
            scene: server.load(request.path),
            region: request.region,
            object_name: request.object_name,
            file: request.file,
            pivot_y: request.pivot_y,
        })
        .collect();
    let handles = parts
        .iter()
        .map(|part| server.load::<Gltf>(format!("{}/{}", part.region, part.file)).untyped())
        .collect();
    world.insert_resource(CharacterParts::from_parts(parts));
    Ok(TrackedAssets::from_handles(&server, handles))
}

/// (min, max) of the heights; (0, 0) when empty.
fn pivot_range(heights: impl Iterator<Item = f32>) -> (f32, f32) {
    heights
        .fold(None, |range: Option<(f32, f32)>, y| match range {
            None => Some((y, y)),
            Some((low, high)) => Some((low.min(y), high.max(y))),
        })
        .unwrap_or((0.0, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_manifest(region: &str) -> PartsManifest {
        let path = format!("{}/assets/{region}/manifest.json", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(&path).expect("manifest file");
        serde_json::from_str(&text).expect("manifest parses")
    }

    #[test]
    fn plan_parts_from_real_manifests() {
        let regions = ["Arms", "Legs", "Body", "Cape"];
        let manifests: Vec<PartsManifest> = regions.iter().map(|region| read_manifest(region)).collect();
        let total_entries: usize = manifests.iter().map(|manifest| manifest.0.len()).sum();
        assert_eq!(total_entries, 138);
        assert!(manifests.iter().flat_map(|m| &m.0).all(|entry| entry.pivot_gltf_yup.is_some()));

        let pairs: Vec<(&'static str, &PartsManifest)> =
            regions.iter().copied().zip(manifests.iter()).collect();
        let parts = plan_parts(&pairs);

        assert_eq!(parts.len(), 137);
        assert!(parts.iter().all(|part| !part.file.starts_with("Cloth/")));
        assert!(parts.windows(2).all(|pair| pair[0].pivot_y <= pair[1].pivot_y));
        assert!(parts.iter().all(|part| part.path == format!("{}/{}#Scene0", part.region, part.file)));

        let first = parts.first().expect("parts").pivot_y;
        let last = parts.last().expect("parts").pivot_y;
        assert!((first - (-0.926)).abs() < 0.01, "lowest pivot {first}");
        assert!((last - 0.662).abs() < 0.01, "highest pivot {last}");

        let range = pivot_range(parts.iter().map(|part| part.pivot_y));
        assert_eq!(range, (first, last));
        assert_eq!(pivot_range(std::iter::empty()), (0.0, 0.0));
    }
}
