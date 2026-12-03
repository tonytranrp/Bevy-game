//! Keyframe events of the front-end clips (`assets/config/frontend.ron` timelines).
//! Fired on the director entity by `AnimationClip::add_event`; the scene forwards each one to
//! a typed message in `events/messages/frontend.rs`.

use bevy::animation::AnimationEvent;

pub use crate::sdk::assets::frontend::FrontEndCue;

/// One keyframe event of a front-end clip.
#[derive(AnimationEvent, Debug, Clone, Copy)]
pub struct FrontEndKeyframe {
    pub cue: FrontEndCue,
}
