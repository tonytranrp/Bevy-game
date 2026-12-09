//! `.r16` heightmap loader.
//!
//! A `.r16` file is raw little-endian `u16` heights (row-major, row = +Z). Its shape and
//! height range come from the loader settings ([`HeightmapLoaderSettings::layout`]) or, when
//! those are absent, from the sidecar `<file>.r16.ron` next to it (a [`HeightmapLayout`],
//! written by `tools/terrain_bake`). Errors are typed ([`HeightmapLoadError`]); nothing panics.

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext, ReadAssetBytesError};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::heightmap::{Heightmap, HeightmapError, HeightmapLayout};

/// Per-load settings. `layout: None` (the default) reads the sidecar.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HeightmapLoaderSettings {
    /// Shape and height range; `None` = read `<file>.ron`.
    pub layout: Option<HeightmapLayout>,
}

/// Why a `.r16` load failed.
#[derive(Debug, thiserror::Error)]
pub enum HeightmapLoadError {
    /// Reading the `.r16` bytes failed.
    #[error("cannot read heightmap: {0}")]
    Io(#[from] std::io::Error),
    /// No layout in the settings and the sidecar could not be read.
    #[error("cannot read the heightmap sidecar {path}: {source}")]
    Sidecar {
        path: String,
        #[source]
        source: ReadAssetBytesError,
    },
    /// The sidecar is not a valid `HeightmapLayout` RON.
    #[error("cannot parse the heightmap sidecar {path}: {message}")]
    SidecarParse { path: String, message: String },
    /// The sidecar path could not be built from the asset path.
    #[error("cannot build the sidecar path for {0}")]
    SidecarPath(String),
    /// Size, layout or value errors.
    #[error(transparent)]
    Heightmap(#[from] HeightmapError),
}

/// Loads [`Heightmap`]s from `.r16` files.
#[derive(Debug, Default, TypePath)]
pub struct R16Loader;

/// Name of the sidecar of `file_name` (`heightmap.r16` -> `heightmap.r16.ron`).
pub fn sidecar_name(file_name: &str) -> String {
    format!("{file_name}.ron")
}

impl AssetLoader for R16Loader {
    type Asset = Heightmap;
    type Settings = HeightmapLoaderSettings;
    type Error = HeightmapLoadError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        settings: &Self::Settings,
        load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let layout = if let Some(layout) = settings.layout {
            layout
        } else {
            let asset_path = load_context.path().clone();
            let file_name = asset_path
                .path()
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| HeightmapLoadError::SidecarPath(asset_path.to_string()))?;
            let sidecar = asset_path
                .resolve_embed_str(&sidecar_name(file_name))
                .map_err(|_| HeightmapLoadError::SidecarPath(asset_path.to_string()))?;
            let text = load_context
                .read_asset_bytes(sidecar.clone())
                .await
                .map_err(|source| HeightmapLoadError::Sidecar { path: sidecar.to_string(), source })?;
            let text = String::from_utf8_lossy(&text);
            ron::from_str::<HeightmapLayout>(&text).map_err(|error| HeightmapLoadError::SidecarParse {
                path: sidecar.to_string(),
                message: error.to_string(),
            })?
        };
        Ok(Heightmap::from_r16(layout, &bytes)?)
    }

    fn extensions(&self) -> &[&str] {
        &["r16"]
    }
}

#[cfg(test)]
mod tests {
    use bevy::time::TimePlugin;

    use super::*;
    use crate::utils::testing::assert_exact_eq;

    const TEST_DIR: &str = "target/terrain_loader_test_assets";

    /// Writes a 3x3 `.r16` (and optionally its sidecar) under `target/` and loads it through
    /// a real `AssetServer`.
    fn load(name: &str, sidecar: Option<&str>, settings: Option<HeightmapLayout>) -> (App, Handle<Heightmap>) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(TEST_DIR);
        std::fs::create_dir_all(&root).expect("test dir");
        let mut bytes = Vec::new();
        for value in [0u16, 1000, 2000, 3000, 4000, 5000, 6000, 7000, 65535] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        std::fs::write(root.join(name), bytes).expect("r16");
        let sidecar_path = root.join(sidecar_name(name));
        match sidecar {
            Some(text) => std::fs::write(&sidecar_path, text).expect("sidecar"),
            None => {
                let _ = std::fs::remove_file(&sidecar_path);
            }
        }

        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            TimePlugin,
            AssetPlugin { file_path: root.to_string_lossy().into_owned(), ..default() },
        ))
        .init_asset::<Heightmap>()
        .register_asset_loader(R16Loader);
        let server = app.world().resource::<AssetServer>().clone();
        let handle = match settings {
            Some(layout) => server
                .load_builder()
                .with_settings(move |s: &mut HeightmapLoaderSettings| s.layout = Some(layout))
                .load(name.to_owned()),
            None => server.load(name.to_owned()),
        };
        for _ in 0..100_000 {
            app.update();
            let state = server.load_state(&handle);
            if state.is_loaded() || state.is_failed() {
                break;
            }
            std::thread::yield_now();
        }
        (app, handle)
    }

    #[test]
    fn loads_with_a_sidecar() {
        let (app, handle) =
            load("sidecar.r16", Some("(samples: 3, size_m: 4.0, height_min_m: 10.0, height_max_m: 20.0)"), None);
        let maps = app.world().resource::<Assets<Heightmap>>();
        let map = maps.get(&handle).expect("loaded");
        assert_eq!(map.samples(), 3);
        assert_exact_eq!(map.size_m(), 4.0);
        assert_exact_eq!(map.sample(0, 0), 10.0);
        assert_exact_eq!(map.sample(2, 2), 20.0);
        assert!((map.sample(1, 0) - (10.0 + 10.0 * 1000.0 / 65535.0)).abs() < 1e-5);
    }

    #[test]
    fn settings_override_the_sidecar() {
        let layout = HeightmapLayout { samples: 3, size_m: 8.0, height_min_m: 0.0, height_max_m: 65535.0 };
        let (app, handle) = load("settings.r16", None, Some(layout));
        let maps = app.world().resource::<Assets<Heightmap>>();
        let map = maps.get(&handle).expect("loaded");
        assert_exact_eq!(map.size_m(), 8.0);
        assert_exact_eq!(map.sample(1, 1), 4000.0);
    }

    #[test]
    fn bad_inputs_fail_without_panicking() {
        let (app, handle) = load("nosidecar.r16", None, None);
        assert!(app.world().resource::<AssetServer>().load_state(&handle).is_failed());
        let (app, handle) = load("badsidecar.r16", Some("(samples: 3)"), None);
        assert!(app.world().resource::<AssetServer>().load_state(&handle).is_failed());
        let (app, handle) =
            load("wrongsize.r16", Some("(samples: 4, size_m: 4.0, height_min_m: 0.0, height_max_m: 1.0)"), None);
        assert!(app.world().resource::<AssetServer>().load_state(&handle).is_failed());
    }
}
