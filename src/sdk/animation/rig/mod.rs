//! The Sentinel leg rig at runtime: the rules of `assets/Rig/leg_{left,right}_joints.json` (main joints,
//! helper bones, knee link follower) as typed data and pure maths, ported from the verified reference
//! `tools/part-viewer/leg_rig.html`, bound to a spawned character and applied live after the clips.
//!
//! - [`maths`]: local axes, single-axis joint rotation and read-back (with the `q` / `-q` sign fix), helper
//!   rule, knee link table. Pure, unit- and property-tested.
//! - [`data`]: [`LegRig`] (validated JSON) and its typed errors.
//! - [`asset`]: the [`LegRig`] asset loader (validation happens while loading).
//! - [`binding`]: finds the rig's bones in a spawned character ([`RigBinding`]; missing bones are an error).
//! - [`follow`]: the live followers (knee link, helpers, root height), after the animation systems.
//! - `golden` (tests): the maths against samples of the baked clips (`tests/rig_golden/leg_cycles.ron`).
//!
//! [`RigPlugin`] needs `AssetPlugin` (the loader) and Bevy's animation plugin (ordering).

pub mod asset;
pub mod binding;
pub mod data;
pub mod follow;
#[cfg(test)]
mod golden;
pub mod maths;

use bevy::prelude::*;

pub use binding::RigBinding;
pub use data::LegRig;

/// Registers the leg rig asset and schedules the followers.
pub struct RigPlugin;

impl Plugin for RigPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((asset::plugin, follow::plugin));
    }
}
