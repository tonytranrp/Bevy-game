//! Versioned save data types, one file per area:
//! - `world.rs`: `WorldSaveV1` (regions, unlocks, sites, clock, weather, inventory, nodes, refining jobs).

#[expect(dead_code, reason = "used by the planned save system and logic/world/persist.rs; round-trip tested")]
pub mod world;
