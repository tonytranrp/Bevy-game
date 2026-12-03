//! Rendering extras: warmup/ (pipeline warm-up probe for loading screens), later
//! materials/, post/ (outline) and vfx (bevy_hanabi facade).

pub mod materials;
pub mod post;
pub mod warmup;

use bevy::prelude::*;

/// Adds the rendering extras (today: the pipeline warm-up probe).
pub struct RenderExtrasPlugin;

impl Plugin for RenderExtrasPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(warmup::plugin);
    }
}
