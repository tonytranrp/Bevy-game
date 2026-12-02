//! Levels and checkpoints (planned).

use bevy::prelude::*;

/// Order: load a level by id.
#[derive(Message, Debug, Clone)]
pub struct LoadLevelRequested {
    pub level: String,
}

/// Fact: a level finished loading.
#[derive(Message, Debug, Clone)]
pub struct LevelLoaded {
    pub level: String,
}

/// Fact: the player reached a checkpoint.
#[derive(Message, Debug, Clone)]
pub struct CheckpointReached {
    pub checkpoint: String,
}
