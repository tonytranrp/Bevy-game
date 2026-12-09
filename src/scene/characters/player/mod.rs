//! The player's body in the scene: spawning (player entity, physics body, capsule fallback, the rigged
//! Sentinel) and binding the Sentinel (rig followers, animation graph, per-frame animation).
//! Its third-person camera is spawned by `scene/camera/spawn.rs` when the player appears.

#[cfg(feature = "dev")]
mod dev;
mod fade;
mod footsteps;
pub mod lod;
mod sentinel;
mod spawn;

use bevy::prelude::*;

use crate::sdk::animation::rig::RigPlugin;

/// Spawning, the Sentinel binding and the rig followers.
pub fn plugin(app: &mut App) {
    if !app.is_plugin_added::<RigPlugin>() {
        app.add_plugins(RigPlugin);
    }
    app.add_plugins((spawn::plugin, sentinel::plugin, fade::plugin, footsteps::plugin, lod::plugin));
    #[cfg(feature = "dev")]
    app.add_plugins(dev::plugin);
}
