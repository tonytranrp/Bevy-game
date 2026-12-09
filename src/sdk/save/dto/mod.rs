//! Versioned save data types, one file per area:
//! - `world.rs`: `WorldSaveV1` (regions, unlocks, sites, clock, weather, inventory, nodes, refining jobs).
//! - `game.rs`: `GameSaveV1` (one slot: the world and the player's spot), its file codec and migrations.

pub mod game;
pub mod world;
