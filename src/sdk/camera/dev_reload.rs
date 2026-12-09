//! `--features dev` only: live reload of `assets/config/camera.ron`.
//!
//! The release game reads the copy embedded at compile time (like every config). In dev builds this
//! polls the file's modification time on disk every `dev.reload_poll_s` real seconds (plain
//! `std::fs::metadata`, not Bevy's asset hot reload: the config is not an asset). A changed, valid file
//! replaces the `CameraTuning` resource (and clears `DataError<CameraTuning>`); an invalid one is logged
//! and ignored, so a half-typed edit never breaks the running game.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use bevy::prelude::*;

use super::config::{CAMERA_RON_PATH, CameraTuning};
#[cfg(feature = "dev")]
use crate::sdk::assets::embedded::DataError;
use crate::sdk::world::validate::DataErrors;

/// What one poll found.
#[derive(Debug)]
pub enum ReloadOutcome {
    /// Same modification time (or the file is missing): nothing to do.
    Unchanged,
    /// Changed and valid.
    Reloaded(Box<CameraTuning>),
    /// Changed but invalid (or unreadable): keep the current tuning.
    Rejected(String),
}

/// The watched file and its last seen modification time.
#[derive(Resource, Debug, Clone)]
pub struct CameraRonWatch {
    pub path: PathBuf,
    pub modified: Option<SystemTime>,
}

impl CameraRonWatch {
    /// Watches `path`, taking its current modification time as already loaded.
    pub fn new(path: PathBuf) -> Self {
        let modified = modified_time(&path);
        Self { path, modified }
    }

    /// Checks the file once: compares the modification time, then parses and validates.
    pub fn poll(&mut self) -> ReloadOutcome {
        let Some(modified) = modified_time(&self.path) else {
            return ReloadOutcome::Unchanged;
        };
        if self.modified == Some(modified) {
            return ReloadOutcome::Unchanged;
        }
        self.modified = Some(modified);
        match std::fs::read_to_string(&self.path) {
            Ok(text) => match CameraTuning::from_ron(&text) {
                Ok(tuning) => ReloadOutcome::Reloaded(Box::new(tuning)),
                Err(errors) => ReloadOutcome::Rejected(errors.to_string()),
            },
            Err(error) => ReloadOutcome::Rejected(error.to_string()),
        }
    }
}

fn modified_time(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

/// Writes `tuning` to `path` atomically (temporary file in the same folder, then rename). Used by the dev
/// panel's "save to RON". Comments of the hand-written file are not kept.
pub fn save_tuning(tuning: &CameraTuning, path: &Path) -> Result<(), String> {
    let text = tuning.to_ron().map_err(|error| error.to_string())?;
    // Refuse to write a file the game itself would reject.
    CameraTuning::from_ron(&text).map_err(|errors: DataErrors| errors.to_string())?;
    let folder = path.parent().ok_or_else(|| format!("{} has no folder", path.display()))?;
    let mut temp = tempfile::NamedTempFile::new_in(folder).map_err(|error| error.to_string())?;
    let file = temp.as_file_mut();
    file.write_all(format!("// Saved by the dev camera panel.\n{text}\n").as_bytes())
        .map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())?;
    temp.persist(path).map_err(|error| error.to_string())?;
    Ok(())
}

/// The file in the source tree.
pub fn source_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(CAMERA_RON_PATH)
}

#[cfg(feature = "dev")]
pub(super) fn plugin(app: &mut App) {
    app.insert_resource(CameraRonWatch::new(source_path())).add_systems(Update, reload_camera_ron);
}

#[cfg(feature = "dev")]
fn reload_camera_ron(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut since_poll_s: Local<f32>,
    mut watch: ResMut<CameraRonWatch>,
    tuning: Res<CameraTuning>,
) {
    *since_poll_s += time.delta_secs();
    if *since_poll_s < tuning.dev.reload_poll_s {
        return;
    }
    *since_poll_s = 0.0;
    match watch.poll() {
        ReloadOutcome::Unchanged => {}
        ReloadOutcome::Reloaded(tuning) => {
            info!("camera.ron reloaded");
            commands.insert_resource(*tuning);
            commands.remove_resource::<DataError<CameraTuning>>();
        }
        ReloadOutcome::Rejected(reason) => {
            warn!("camera.ron changed but is invalid, keeping the current tuning: {reason}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::camera::config::CAMERA_RON;

    #[test]
    fn reloads_valid_changes_and_rejects_invalid_ones() {
        let folder = tempfile::tempdir().expect("temp dir");
        let path = folder.path().join("camera.ron");
        std::fs::write(&path, CAMERA_RON).expect("write");
        let mut watch = CameraRonWatch::new(path.clone());
        assert!(matches!(watch.poll(), ReloadOutcome::Unchanged), "already loaded");

        let edited = CAMERA_RON.replacen("default: 3.5", "default: 4.0", 1);
        std::fs::write(&path, &edited).expect("write");
        // Force a different modification time even on coarse file systems.
        watch.modified = None;
        match watch.poll() {
            ReloadOutcome::Reloaded(tuning) => assert!((tuning.orbit.distance_m.default - 4.0).abs() < 1e-6),
            other => panic!("expected a reload, got {other:?}"),
        }
        assert!(matches!(watch.poll(), ReloadOutcome::Unchanged));

        std::fs::write(&path, "(version: 1, broken").expect("write");
        watch.modified = None;
        match watch.poll() {
            ReloadOutcome::Rejected(reason) => assert!(reason.contains("parse"), "{reason}"),
            other => panic!("expected a rejection, got {other:?}"),
        }

        let mut missing = CameraRonWatch::new(folder.path().join("nope.ron"));
        assert!(matches!(missing.poll(), ReloadOutcome::Unchanged));
    }

    #[test]
    fn save_writes_a_file_that_loads_back() {
        let folder = tempfile::tempdir().expect("temp dir");
        let path = folder.path().join("camera.ron");
        let mut tuning = CameraTuning::from_ron(CAMERA_RON).expect("valid");
        tuning.orbit.zoom_step_m = 0.55;
        save_tuning(&tuning, &path).expect("saved");
        let text = std::fs::read_to_string(&path).expect("read");
        assert_eq!(CameraTuning::from_ron(&text).expect("valid"), tuning);
        // An invalid tuning is refused and nothing is written.
        let mut bad = tuning.clone();
        bad.lens.near_m = -1.0;
        let other = folder.path().join("other.ron");
        assert!(save_tuning(&bad, &other).is_err());
        assert!(!other.exists());
        assert!(source_path().ends_with(CAMERA_RON_PATH));
    }
}
