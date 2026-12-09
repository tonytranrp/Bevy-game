//! Rendering extras: warmup/ (pipeline warm-up probe for loading screens), vfx.rs (particle facade,
//! log-only STUB, planned on `bevy_hanabi`), `character_lod.rs` (character LOD tuning + visibility ranges),
//! materials/ (dither fade), later post/ (outline).

pub mod character_lod;
pub mod materials;
pub mod post;
pub mod vfx;
pub mod warmup;

use bevy::prelude::*;

/// Adds the rendering extras (the pipeline warm-up probe, the character LOD tuning, the dither fade material).
pub struct RenderExtrasPlugin;

impl Plugin for RenderExtrasPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((warmup::plugin, character_lod::plugin, materials::dither_fade::plugin));
    }
}
