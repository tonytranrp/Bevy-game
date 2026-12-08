//! Player spawning: the body (a placeholder capsule until the rigged Sentinel walks in game). Its
//! third-person camera is spawned by `scene/camera/spawn.rs` when the player appears.

mod spawn;

pub use spawn::plugin;
