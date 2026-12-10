//! The front-end hand-off: boot title moment -> any key -> cinematic -> lobby.
//!
//! Orders (`...Requested`, one handler each): `ContinueRequested` (logic/loading),
//! `ParticleBurstRequested` (scene/vfx), `SoundCueRequested` (scene/audio).
//! Facts: everything else. The keyframe facts are sent by the scene when the cinematic's
//! `FrontEndKeyframe` animation events fire (see `events/triggers/frontend.rs`).

use bevy::prelude::*;

pub use crate::sdk::assets::frontend::{HeroId, SoundCue};
use crate::sdk::assets::plan::LoadingScreenId;

/// Order: leave the title moment (any key, click or gamepad button on "PRESS ANY KEY").
/// Handled by `logic::loading` (only while it awaits a continue order).
#[derive(Message, Debug, Clone, Copy)]
pub struct ContinueRequested;

/// Fact: the loading screen reached 100 % and shows its title moment ("PRESS ANY KEY").
#[derive(Message, Debug, Clone, Copy)]
pub struct TitleMomentStarted {
    pub screen: LoadingScreenId,
}

/// Fact: the boot -> lobby cinematic starts (`HubIntro::Cinematic` entered).
#[derive(Message, Debug, Clone, Copy)]
pub struct HandoffStarted;

/// Fact (keyframe): the completion glow pulse flashes.
#[derive(Message, Debug, Clone, Copy)]
pub struct GlowPulse;

/// Fact (keyframe): the character's visor powers up.
#[derive(Message, Debug, Clone, Copy)]
pub struct VisorPowerUp;

/// Order (keyframe): a particle burst at `at` (world space). Handled by `scene::vfx` (STUB).
#[derive(Message, Debug, Clone, Copy)]
pub struct ParticleBurstRequested {
    pub at: Vec3,
}

/// Order (keyframe): play a sound cue. Handled by `scene::audio` (silent until `audio.ron` lists a file for it).
#[derive(Message, Debug, Clone, Copy)]
pub struct SoundCueRequested {
    pub cue: SoundCue,
}

/// Fact (keyframe): a shared element reached its lobby place.
#[derive(Message, Debug, Clone, Copy)]
pub struct HeroDocked {
    pub hero: HeroId,
}

/// Fact (keyframe at the end of the cinematic): the hand-off is over. `logic::frontend`
/// then makes the lobby interactive (`HubIntro::Ready`).
#[derive(Message, Debug, Clone, Copy)]
pub struct HandoffFinished;
