//! `--features dev` only: the camera dev tools.
//!
//! - [`panel`]: the egui tuning panel (`sdk/camera/dev_panel.rs`), shown while paused.
//! - [`gizmos`]: `SENTINEL_CAMERA_GIZMOS=1`: pivot, wanted vs actual lens, collision sweep and hit,
//!   framing target box.
//! - [`spots`]: logs the fixed screenshot spot in use (`SENTINEL_CAMERA_SPOT=<n>`, chosen in
//!   `logic/camera/dev.rs`).

pub mod gizmos;
pub mod panel;
pub mod spots;

use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_plugins((panel::plugin, gizmos::plugin, spots::plugin));
}
