//! Rendering extras: warmup/ (pipeline warm-up probe for loading screens), vfx.rs (`bevy_hanabi`
//! facade, STUB), later materials/ and post/ (outline).

pub mod materials;
pub mod post;
pub mod vfx;
pub mod warmup;

use bevy::prelude::*;

/// Adds the rendering extras (today: the pipeline warm-up probe).
pub struct RenderExtrasPlugin;

impl Plugin for RenderExtrasPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(warmup::plugin);
    }
}
