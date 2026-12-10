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
//! - [`ik`]: the leg IK solver (knee in closed form, hip and ankle by CCD, joint limits). Pure, property-tested.
//! - [`foot_ik`]: foot IK and pelvis height on uneven ground (ground rays, springs), between the root height
//!   cancel and the followers.
//! - `golden` (tests): the maths against samples of the baked clips (`tests/rig_golden/leg_cycles.ron`).
//!
//! [`RigPlugin`] needs `AssetPlugin` (the loader) and Bevy's animation plugin (ordering); the foot IK reads
//! the Rapier world when there is one (no physics: flat ground).

pub mod asset;
pub mod binding;
pub mod data;
pub mod follow;
pub mod foot_ik;
#[cfg(test)]
mod foot_ik_tests;
#[cfg(test)]
mod golden;
pub mod ik;
pub mod maths;

use bevy::prelude::*;

pub use binding::RigBinding;
pub use data::LegRig;
pub use foot_ik::FootIk;

/// Registers the leg rig asset and schedules the followers, the foot IK and the head look-at.
pub struct RigPlugin;

impl Plugin for RigPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            asset::plugin,
            follow::plugin,
            foot_ik::plugin,
            crate::sdk::animation::gaze::plugin,
            crate::sdk::animation::secondary::plugin,
        ));
    }
}
