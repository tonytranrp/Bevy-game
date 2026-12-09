//! Schema of `assets/config/frontend.ron`: the front-end hand-off tuning (camera poses, depth of
//! field, bloom, visor glow, shared UI motion and the clip timelines), plus the ids shared with
//! the event types (`HeroId`, `SoundCue`, `FrontEndCue`).
//!
//! Channels are normalised 0..1 except `GroupOffset` (logical px). The rest values *define* what
//! 0 and 1 mean (boot look / lobby look); they are not tuning.

use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::animation::{TrackKey, sample_keys};

/// A shared front-end element: carried from the boot screen into the lobby.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum HeroId {
    /// "SENTINEL".
    Title,
    /// "C R I M S O N   S H A D O W" with its leaf dot.
    Subtitle,
    /// The version text.
    Version,
    /// The 3D character.
    Character,
    /// The background layer (STUB: forest-green clear colour + left shade).
    Background,
}

/// The shared elements that live in UI spots (subset of [`HeroId`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum UiHero {
    Title,
    Subtitle,
    Version,
}

impl UiHero {
    /// Every UI hero.
    pub const ALL: [Self; 3] = [Self::Title, Self::Subtitle, Self::Version];
}

/// UI that fades as a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum Group {
    /// Boot screen only: progress block, checklist, growth line, moss ring.
    LoadingOnly,
    /// "PRESS ANY KEY".
    Prompt,
    /// Lobby only: buttons, status line, key hints, pedestal.
    LobbyOnly,
}

impl Group {
    /// Every group.
    pub const ALL: [Self; 3] = [Self::LoadingOnly, Self::Prompt, Self::LobbyOnly];
}

/// Placeholder sound cues (STUB: no sounds yet).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum SoundCue {
    /// The title moment begins.
    TitleSting,
    /// The camera push-in.
    Whoosh,
    /// The shared UI lands in the lobby.
    Landing,
}

/// What a keyframe event announces (forwarded to a typed message).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum FrontEndCue {
    GlowPulse,
    VisorPowerUp,
    ParticleBurst,
    Sound(SoundCue),
    HeroDocked(HeroId),
    HandoffFinished,
}

/// One animatable value of the front end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum Channel {
    /// 0 = wide framing, 1 = close-up on the visor.
    CameraPush,
    /// 0 = boot framing, 1 = lobby framing.
    CameraSettle,
    /// 0 = sharp, 1 = full depth of field.
    CameraFocus,
    /// 0 = visor off, 1 = full emissive (and rest bloom).
    VisorGlow,
    /// 0 = no flash, 1 = full glow pulse (UI glow + bloom).
    GlowPulse,
    /// 0 = facing the camera, 1 = the lobby 3/4 yaw.
    HeroTurn,
    /// Opacity of a group.
    GroupAlpha(Group),
    /// Vertical offset of a group (logical px, + = down).
    GroupOffset(Group),
    /// Looping multiplier of a group's opacity.
    GroupPulse(Group),
    /// 0 = boot spot, 1 = lobby spot (above 0 the element sits in its lobby spot).
    HeroFlight(UiHero),
    /// Opacity of a UI hero.
    HeroAlpha(UiHero),
    /// Share of the hero's drift (`drift_px`).
    HeroDrift(UiHero),
    /// Share of the hero's zoom (`zoom`).
    HeroZoom(UiHero),
}

impl Channel {
    /// Every channel.
    pub fn all() -> Vec<Self> {
        let mut channels = vec![
            Self::CameraPush,
            Self::CameraSettle,
            Self::CameraFocus,
            Self::VisorGlow,
            Self::GlowPulse,
            Self::HeroTurn,
        ];
        for group in Group::ALL {
            channels.extend([Self::GroupAlpha(group), Self::GroupOffset(group), Self::GroupPulse(group)]);
        }
        for hero in UiHero::ALL {
            channels.extend([
                Self::HeroFlight(hero),
                Self::HeroAlpha(hero),
                Self::HeroDrift(hero),
                Self::HeroZoom(hero),
            ]);
        }
        channels
    }

    /// Value while loading (the boot look).
    pub fn boot_rest(self) -> f32 {
        match self {
            Self::GroupAlpha(Group::LoadingOnly) | Self::GroupPulse(_) | Self::HeroAlpha(_) => 1.0,
            _ => 0.0,
        }
    }

    /// Value in the lobby (end of the hand-off, and the return trip).
    pub fn lobby_rest(self) -> f32 {
        match self {
            Self::CameraSettle
            | Self::VisorGlow
            | Self::HeroTurn
            | Self::GroupAlpha(Group::LobbyOnly)
            | Self::GroupPulse(_)
            | Self::HeroFlight(_)
            | Self::HeroAlpha(_) => 1.0,
            _ => 0.0,
        }
    }

    /// True for channels limited to 0..=1.
    pub fn normalised(self) -> bool {
        !matches!(self, Self::GroupOffset(_))
    }

    /// Looping channels (written by the pulse clip) are exempt from continuity checks.
    pub fn loops(self) -> bool {
        matches!(self, Self::GroupPulse(_))
    }
}

/// A camera position and the point it looks at (world, metres).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Pose {
    pub position: [f32; 3],
    pub target: [f32; 3],
}

/// Depth of field during the push-in.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct DofTuning {
    /// Lens aperture (smaller = more blur).
    pub aperture_f_stops: f32,
    /// Largest blur diameter at full focus channel (px).
    pub max_blur_px: f32,
    /// Depth beyond which everything counts as this far (m).
    pub max_depth_m: f32,
}

/// Bloom of the front-end camera.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct BloomTuning {
    /// Intensity with the visor fully powered.
    pub rest_intensity: f32,
    /// Extra intensity at the top of the glow pulse.
    pub pulse_intensity: f32,
    /// Prefilter threshold (HDR luminance) below which nothing blooms.
    pub threshold: f32,
    /// Softness of the threshold knee, 0..1.
    pub threshold_softness: f32,
}

/// The one front-end camera.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct CameraTuning {
    /// Boot framing (the loading screen look).
    pub boot: Pose,
    /// Lobby framing.
    pub lobby: Pose,
    /// World point of the glowing visor (push-in target, focus, particle burst).
    pub visor_point: [f32; 3],
    /// Camera position relative to the visor at full push-in (m).
    pub closeup_offset: [f32; 3],
    pub depth_of_field: DofTuning,
    pub bloom: BloomTuning,
}

/// The 3D character in the front end.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CharacterTuning {
    /// Yaw of the lobby 3/4 pose (degrees, + = counter-clockwise seen from above).
    pub lobby_yaw_degrees: f32,
    /// Object name of the part whose materials glow (from the part manifest).
    pub visor_part: String,
    /// Emissive colour at full power (linear RGB, 0..1 each).
    pub visor_color: [f32; 3],
    /// Emissive strength at full power (nits), times the head's glow mask (1 on the eye slits and
    /// stripes, 0 elsewhere). Not scaled by the camera exposure (`emissive_exposure_weight` 0).
    pub visor_peak_nits: f32,
}

/// The UI glow pulse on the progress fill and the growth line.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct GlowTuning {
    /// Extra shadow blur at the top of the pulse (px).
    pub extra_blur_px: f32,
    /// Extra shadow opacity at the top of the pulse (added to the base alpha).
    pub extra_alpha: f32,
}

/// Motion of one UI hero during the push-in.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct HeroTuning {
    pub hero: UiHero,
    /// Offset at full drift (logical px).
    pub drift_px: [f32; 2],
    /// Extra scale at full zoom (0.1 = 10 % bigger).
    pub zoom: f32,
}

/// One animated channel of a timeline.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Track {
    pub channel: Channel,
    pub keys: Vec<TrackKey>,
}

/// A keyframe event.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct TimedCue {
    /// Seconds from the start of the timeline.
    pub at: f32,
    pub cue: FrontEndCue,
}

/// One clip: tracks and keyframe events over `duration` seconds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Timeline {
    pub duration: f32,
    #[serde(default)]
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub events: Vec<TimedCue>,
}

impl Timeline {
    /// The track of `channel`, if this timeline animates it.
    pub fn track(&self, channel: Channel) -> Option<&Track> {
        self.tracks.iter().find(|track| track.channel == channel)
    }

    /// Value of `channel` at `t`, if animated.
    pub fn value_at(&self, channel: Channel, t: f32) -> Option<f32> {
        self.track(channel).map(|track| sample_keys(&track.keys, t))
    }

    /// First value of `channel`, if animated.
    pub fn start_value(&self, channel: Channel) -> Option<f32> {
        self.track(channel).and_then(|track| track.keys.first()).map(|key| key.value)
    }

    /// Last value of `channel`, if animated.
    pub fn end_value(&self, channel: Channel) -> Option<f32> {
        self.track(channel).and_then(|track| track.keys.last()).map(|key| key.value)
    }
}

/// The five clips.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Timelines {
    /// At 100 %: loading UI fades, glow pulse, visor power-up, prompt appears.
    pub title_moment: Timeline,
    /// Loops while the prompt waits (writes `GroupPulse` only).
    pub prompt_pulse: Timeline,
    /// The cinematic after the key press.
    pub handoff: Timeline,
    /// `title_moment` with reduced motion.
    pub reduced_title_moment: Timeline,
    /// `handoff` with reduced motion.
    pub reduced_handoff: Timeline,
}

/// The whole front-end tuning (one file, embedded at compile time).
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct FrontEndTuning {
    /// Schema version (1).
    pub version: u32,
    pub camera: CameraTuning,
    pub character: CharacterTuning,
    pub glow: GlowTuning,
    /// Push-in motion per UI hero; each UI hero exactly once.
    pub heroes: Vec<HeroTuning>,
    /// Logic forces the lobby to `Ready` if the hand-off has not finished after this long (s).
    pub handoff_timeout_secs: f32,
    pub timelines: Timelines,
}

impl FrontEndTuning {
    /// The title moment timeline for the current motion setting.
    pub fn title_timeline(&self, reduced_motion: bool) -> &Timeline {
        if reduced_motion { &self.timelines.reduced_title_moment } else { &self.timelines.title_moment }
    }

    /// Seconds after the title moment starts before a key press is acted on (the title clip length).
    pub fn input_delay_secs(&self, reduced_motion: bool) -> f32 {
        self.title_timeline(reduced_motion).duration
    }

    /// Push-in motion of `hero` (none if missing, which validation rejects).
    pub fn hero(&self, hero: UiHero) -> Option<&HeroTuning> {
        self.heroes.iter().find(|tuning| tuning.hero == hero)
    }
}
