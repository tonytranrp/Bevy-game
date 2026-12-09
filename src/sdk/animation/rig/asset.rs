//! Asset loader for the leg JSONs: parses and validates into a [`LegRig`] while loading, so an invalid file
//! fails its loading stage (with the rule violations in the error) instead of failing later in game.
//!
//! The files end in `.json`, which other loaders also claim (`sdk/assets/loaders`). Typed loads
//! (`Handle<LegRig>`) pick this loader by type, and reloads go through the existing typed handle, so the
//! shared extension is safe for every load the game makes.

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext};
use bevy::prelude::*;

use super::data::{LegRig, LegRigParseError, parse_leg_rig};

/// Loads `assets/Rig/leg_*_joints.json` as a validated [`LegRig`].
#[derive(Debug, Default, TypePath)]
pub struct LegRigLoader;

/// Why a leg JSON did not load.
#[derive(Debug, thiserror::Error)]
pub enum LegRigLoadError {
    #[error("cannot read the leg rig file: {0}")]
    Io(#[from] std::io::Error),
    #[error("the leg rig file is not UTF-8: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),
    #[error("invalid leg rig: {0}")]
    Parse(#[from] LegRigParseError),
}

impl AssetLoader for LegRigLoader {
    type Asset = LegRig;
    type Settings = ();
    type Error = LegRigLoadError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _context: &mut LoadContext<'_>,
    ) -> Result<LegRig, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let text = String::from_utf8(bytes)?;
        Ok(parse_leg_rig(&text)?)
    }

    fn extensions(&self) -> &[&str] {
        &["json"]
    }
}

/// Registers [`LegRig`] and its loader (once).
pub fn plugin(app: &mut App) {
    if app.world().get_resource::<Assets<LegRig>>().is_none() {
        app.init_asset::<LegRig>().register_asset_loader(LegRigLoader);
    }
}

#[cfg(test)]
mod tests {
    use bevy::asset::LoadState;
    use bevy::time::TimePlugin;

    use super::*;

    #[test]
    fn real_leg_files_load_through_the_asset_server() {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin { file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")), ..default() },
            TimePlugin,
        ))
        .add_plugins(plugin);
        let server = app.world().resource::<AssetServer>().clone();
        let left: Handle<LegRig> = server.load("Rig/leg_left_joints.json");
        let right: Handle<LegRig> = server.load("Rig/leg_right_joints.json");
        for _ in 0..100_000 {
            app.update();
            let states = [server.load_state(&left), server.load_state(&right)];
            assert!(!states.iter().any(LoadState::is_failed), "{states:?}");
            if states.iter().all(LoadState::is_loaded) {
                break;
            }
            std::thread::yield_now();
        }
        let rigs = app.world().resource::<Assets<LegRig>>();
        assert_eq!(rigs.get(&left).map(|rig| rig.joints.len()), Some(12));
        assert_eq!(rigs.get(&right).map(|rig| rig.link.bone.as_str()), Some("Knee_Link_Upper.R"));
    }

    #[test]
    fn an_invalid_file_fails_to_load() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join("bad.json"), r#"{"schema": "nope", "side": "L", "bones": [], "helpers_v6": {}, "followers": {"link": {"bones": [], "evaluated_swing_deg_per_knee_deg": {}}}}"#)
            .expect("write");
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin { file_path: dir.path().to_string_lossy().into_owned(), ..default() },
            TimePlugin,
        ))
        .add_plugins(plugin);
        let server = app.world().resource::<AssetServer>().clone();
        let bad: Handle<LegRig> = server.load("bad.json");
        for _ in 0..100_000 {
            app.update();
            if server.load_state(&bad).is_failed() {
                return;
            }
            assert!(!server.load_state(&bad).is_loaded(), "an invalid rig must not load");
            std::thread::yield_now();
        }
        panic!("the invalid rig never failed");
    }
}
