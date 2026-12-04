//! Pure helpers with no game rules. Bottom layer: depends only on Bevy.

pub mod debug;
pub mod diagnostics;
pub mod ecs;
pub mod math;
#[cfg(test)]
pub mod testing;

use bevy::prelude::*;

pub struct UtilsPlugin;

impl Plugin for UtilsPlugin {
    fn build(&self, _app: &mut App) {
        // Nothing to register yet: helpers here are plain functions and types.
    }
}
