//! The game camera's presentation: spawning the real camera and the player's virtual cameras
//! ([`spawn`]), the aim crosshair ([`crosshair`]), fades ([`fade`], STUB until the dithered material),
//! and the dev tools ([`dev`]: egui panel, gizmos, screenshot spots).

pub mod crosshair;
#[cfg(feature = "dev")]
pub mod dev;
pub mod fade;
pub mod spawn;

use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_plugins((spawn::plugin, crosshair::plugin, fade::plugin));
    #[cfg(feature = "dev")]
    app.add_plugins(dev::plugin);
}
