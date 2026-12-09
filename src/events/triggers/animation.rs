//! Events fired from animation clip timelines (planned).

use bevy::animation::AnimationEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foot {
    Left,
    Right,
}

/// Added to walk/run clips with `clip.add_event(time, Footstep { .. })`.
#[derive(AnimationEvent, Debug, Clone, Copy)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
    )
)]
pub struct Footstep {
    pub foot: Foot,
}
