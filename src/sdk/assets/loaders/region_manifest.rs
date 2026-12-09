//! `assets/Regions/<Region>/region.ron`: the region manifest loader. Parses the RON and runs
//! `validate_manifest`; any error fails the load (the region loading stage then retries or blocks and
//! shows the error text). The schema is `sdk/world/manifest.rs`.

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext};
use bevy::prelude::*;

use crate::sdk::world::manifest::RegionManifest;
use crate::sdk::world::validate::{DataErrors, WorldDataError, validate_manifest};

/// Why a manifest failed to load.
#[derive(Debug, thiserror::Error)]
pub enum RegionManifestLoadError {
    /// The file could not be read.
    #[error("cannot read region manifest: {0}")]
    Io(#[from] std::io::Error),
    /// The text is not a valid manifest.
    #[error("invalid region manifest: {0}")]
    Invalid(DataErrors),
}

/// Parses and validates manifest text. Pure (also used by tests on the shipped files).
pub fn parse_manifest(text: &str) -> Result<RegionManifest, DataErrors> {
    let manifest: RegionManifest =
        ron::from_str(text).map_err(|error| DataErrors(vec![WorldDataError::Parse(error.to_string())]))?;
    if manifest.version != RegionManifest::VERSION {
        return Err(DataErrors(vec![WorldDataError::Version {
            file: "region manifest",
            found: manifest.version,
            expected: RegionManifest::VERSION,
        }]));
    }
    let errors = validate_manifest(&manifest);
    if errors.is_empty() { Ok(manifest) } else { Err(DataErrors(errors)) }
}

/// Loads `RegionManifest` assets. Registered for ".ron"; stages always load it typed
/// (`Handle<RegionManifest>`), which picks this loader by type.
#[derive(Debug, Default, TypePath)]
pub struct RegionManifestLoader;

impl AssetLoader for RegionManifestLoader {
    type Asset = RegionManifest;
    type Settings = ();
    type Error = RegionManifestLoadError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &Self::Settings,
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let text = String::from_utf8_lossy(&bytes);
        parse_manifest(&text).map_err(RegionManifestLoadError::Invalid)
    }

    fn extensions(&self) -> &[&str] {
        &["ron"]
    }
}

/// Registers the `RegionManifest` asset and its loader.
pub fn plugin(app: &mut App) {
    app.init_asset::<RegionManifest>().register_asset_loader(RegionManifestLoader);
}
