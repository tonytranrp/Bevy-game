//! Math helpers on `bevy::math` (glam): curves.rs, springs.rs, geometry.rs, rng.rs (bevy_rand), noise.rs (fastnoise-lite).
//!
//! Done: `heightfield.rs` (height grids, chunks, LOD strides), `noise.rs` (seeded fBm, ridged,
//! domain warp), `sun.rs` (sun/moon light directions and illuminance curves).

pub mod heightfield;
pub mod noise;
pub mod sun;
pub mod sun_position;
