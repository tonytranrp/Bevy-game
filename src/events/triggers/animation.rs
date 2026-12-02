//! Events fired from animation clip timelines (planned).

use bevy::animation::AnimationEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foot {
    Left,
    Right,
}

/// Added to walk/run clips with `clip.add_event(time, Footstep { .. })`.
#[derive(AnimationEvent, Debug, Clone, Copy)]
pub struct Footstep {
    pub foot: Foot,
}
