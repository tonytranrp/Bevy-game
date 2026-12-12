//! `--features dev` only: `SENTINEL_PAUSE_SCREENSHOT=<file.png>` pauses the game `SENTINEL_PAUSE_SCREENSHOT_SECS`
//! (default 3) real seconds after play starts, then captures the pause screen's panels next to `<file>`:
//! `<stem>_main.png`, `<stem>_settings.png` (first tab), `<stem>_settings_p2.png` (its second page, if any), `<stem>_settings_last.png`
//! (the last tab) and `<stem>_saves.png`. With `SENTINEL_PAUSE_SCREENSHOT_EXIT=1` the app quits after the last one.
//! Combine with `SENTINEL_CHANGE_SETTING=accessibility.ui_scale=2.0` to check the largest text scale. E.g.
//! `SENTINEL_AUTO_CONTINUE_SECS=1 SENTINEL_AUTO_READY_SECS=1 SENTINEL_PAUSE_SCREENSHOT=target/pause.png
//! SENTINEL_PAUSE_SCREENSHOT_EXIT=1 cargo run --features dev`.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::render::view::window::screenshot::{Screenshot, save_to_disk};

use super::pause::PausePanel;
use super::pause_settings::SettingsView;
use crate::events::messages::app::PauseRequested;
use crate::sdk::schedule::{AppState, GameState};

const SCREENSHOT: &str = "SENTINEL_PAUSE_SCREENSHOT";
const SCREENSHOT_SECS: &str = "SENTINEL_PAUSE_SCREENSHOT_SECS";
const EXIT: &str = "SENTINEL_PAUSE_SCREENSHOT_EXIT";
/// Default real seconds of play before pausing.
const DEFAULT_SECS: f32 = 3.0;
/// Real seconds a panel is shown before its capture (the grid is built a frame later, text lays out after).
const SETTLE_SECS: f32 = 1.0;

/// One capture: the panel, the settings view (for the settings panel) and the file suffix.
const SHOTS: [(PausePanel, SettingsView, &str); 5] = [
    (PausePanel::Main, SettingsView { section: 0, page: 0 }, "main"),
    (PausePanel::Settings, SettingsView { section: 0, page: 0 }, "settings"),
    (PausePanel::Settings, SettingsView { section: 0, page: 1 }, "settings_p2"),
    // Clamped to the last tab by the panel.
    (PausePanel::Settings, SettingsView { section: usize::MAX, page: 0 }, "settings_last"),
    (PausePanel::Saves, SettingsView { section: 0, page: 0 }, "saves"),
];

#[derive(Resource, Debug)]
struct PauseCapture {
    path: PathBuf,
    after: f32,
    exit: bool,
    since: f32,
    paused: bool,
    /// The next shot of [`SHOTS`] (`SHOTS.len()` = done).
    next: usize,
    /// The current shot's panel is on screen.
    shown: bool,
}

pub(super) fn plugin(app: &mut App) {
    let Some(path) = std::env::var_os(SCREENSHOT).filter(|path| !path.is_empty()) else { return };
    let after = std::env::var(SCREENSHOT_SECS)
        .ok()
        .and_then(|value| value.trim().parse::<f32>().ok())
        .filter(|secs| secs.is_finite() && *secs >= 0.0)
        .unwrap_or(DEFAULT_SECS);
    let exit = std::env::var(EXIT).is_ok_and(|value| value.trim() == "1");
    info!("dev pause capture: {} after {after} s (exit: {exit})", Path::new(&path).display());
    app.insert_resource(PauseCapture {
        path: path.into(),
        after,
        exit,
        since: 0.0,
        paused: false,
        next: 0,
        shown: false,
    })
    .add_systems(Update, capture_pause.run_if(in_state(AppState::InGame)));
}

/// `<dir>/<stem>_<suffix>.png`.
fn shot_path(path: &Path, suffix: &str) -> PathBuf {
    let stem = path.file_stem().map_or_else(|| "pause".into(), |stem| stem.to_string_lossy().into_owned());
    path.with_file_name(format!("{stem}_{suffix}.png"))
}

fn capture_pause(
    mut commands: Commands,
    time: Res<Time<Real>>,
    state: Option<Res<State<GameState>>>,
    mut capture: ResMut<PauseCapture>,
    mut panel: ResMut<PausePanel>,
    mut view: ResMut<SettingsView>,
    mut pause: MessageWriter<PauseRequested>,
    mut exit: MessageWriter<AppExit>,
) {
    capture.since += time.delta_secs();
    let Some(state) = state else { return };
    if !capture.paused {
        if *state.get() == GameState::Playing && capture.since >= capture.after {
            capture.paused = true;
            capture.since = 0.0;
            pause.write(PauseRequested);
        }
        return;
    }
    if *state.get() != GameState::Paused {
        return;
    }
    let Some(&(wanted_panel, wanted_view, suffix)) = SHOTS.get(capture.next) else {
        if capture.exit && capture.since >= SETTLE_SECS * 2.0 {
            info!("dev pause capture: exiting");
            exit.write(AppExit::Success);
        }
        return;
    };
    if !capture.shown {
        panel.set_if_neq(wanted_panel);
        view.set_if_neq(wanted_view);
        capture.shown = true;
        capture.since = 0.0;
    } else if capture.since >= SETTLE_SECS {
        let file = shot_path(&capture.path, suffix);
        info!("dev pause capture: taking {} ({view:?})", file.display());
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
        capture.next += 1;
        capture.shown = false;
        capture.since = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shots_go_next_to_the_given_file() {
        assert_eq!(shot_path(Path::new("target/pause.png"), "saves"), PathBuf::from("target/pause_saves.png"));
        assert_eq!(shot_path(Path::new("p"), "settings"), PathBuf::from("p_settings.png"));
    }
}
