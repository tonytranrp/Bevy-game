//! Events fired from animation clip timelines.

use bevy::animation::AnimationEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foot {
    Left,
    Right,
}

/// Added to the locomotion cycles' event clips (one per contact); read by the footstep presentation
/// (`scene/characters/player/footsteps.rs`).
#[derive(AnimationEvent, Debug, Clone, Copy)]
pub struct Footstep {
    pub foot: Foot,
}
