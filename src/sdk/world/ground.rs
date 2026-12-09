//! The walkable ground of a loaded region.
//!
//! The region presentation (`scene/world/regions`) puts [`RegionGround`] on the root of the region's terrain: the
//! baked heightmap, or a generated placeholder when the heightmap is not baked yet. World rules that need solid
//! ground (placing the player on arrival, `logic/world/placement.rs`) wait for a `RegionGround` whose terrain
//! collider is in place, so the player never lands before the ground exists.

use bevy::prelude::*;

/// Marks a region's ground root (an entity with a `TerrainDesc`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionGround {
    /// `true` for the generated placeholder (heightmap not baked yet, or unusable).
    pub placeholder: bool,
}
