//! Character rules: which animation the Sentinel shows ([`animation`]) and what it looks at ([`gaze`]). The rig itself (bone rules, live
//! followers) is `sdk::animation::rig`; the model and its animation player are `scene/characters/player`.
//! Planned: `cape.rs` (cloth pins follow the torso, hood follows the head), `rig/` (two-bone foot IK).

pub mod animation;
pub mod gaze;
pub mod rig;

use bevy::prelude::*;

/// Character rules.
pub struct CharacterPlugin;

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((animation::plugin, gaze::plugin));
    }
}
