//! Forwards the clips' keyframe events (`FrontEndKeyframe`, fired on the director) to the typed
//! messages of `events/messages/frontend.rs`.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::events::messages::frontend::{
    GlowPulse, HandoffFinished, HeroDocked, ParticleBurstRequested, SoundCueRequested, VisorPowerUp,
};
use crate::events::triggers::frontend::{FrontEndCue, FrontEndKeyframe};
use crate::sdk::assets::frontend::FrontEndTuning;

pub(super) fn plugin(app: &mut App) {
    app.add_observer(forward_keyframe);
}

/// One writer per keyframe message.
#[derive(SystemParam)]
struct CueWriters<'w> {
    glow: MessageWriter<'w, GlowPulse>,
    visor: MessageWriter<'w, VisorPowerUp>,
    burst: MessageWriter<'w, ParticleBurstRequested>,
    sound: MessageWriter<'w, SoundCueRequested>,
    docked: MessageWriter<'w, HeroDocked>,
    finished: MessageWriter<'w, HandoffFinished>,
}

fn forward_keyframe(keyframe: On<FrontEndKeyframe>, tuning: Res<FrontEndTuning>, mut out: CueWriters) {
    match keyframe.cue {
        FrontEndCue::GlowPulse => {
            out.glow.write(GlowPulse);
        }
        FrontEndCue::VisorPowerUp => {
            out.visor.write(VisorPowerUp);
        }
        FrontEndCue::ParticleBurst => {
            out.burst.write(ParticleBurstRequested { at: Vec3::from_array(tuning.camera.visor_point) });
        }
        FrontEndCue::Sound(cue) => {
            out.sound.write(SoundCueRequested { cue });
        }
        FrontEndCue::HeroDocked(hero) => {
            out.docked.write(HeroDocked { hero });
        }
        FrontEndCue::HandoffFinished => {
            out.finished.write(HandoffFinished);
        }
    }
}
