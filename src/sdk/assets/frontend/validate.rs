//! Validation of the front-end tuning, and the safe fallback used when the file is invalid.
//!
//! Rules (each is a [`FrontEndError`] variant, each is unit-tested):
//! numbers finite and in range; tracks sorted and unique; event times inside their clip;
//! exactly one `HandoffFinished` in each hand-off clip; continuity (title starts at the boot
//! look, hand-off starts where the title ends and ends at the lobby look); a UI hero only
//! changes spot while invisible; every UI hero listed once; printable ASCII part name.

use crate::sdk::animation::{Ease, TrackKey};

use super::schema::{
    BloomTuning, CameraTuning, Channel, CharacterTuning, DofTuning, FrontEndCue, FrontEndTuning, GlowTuning, HeroTuning,
    Pose, TimedCue, Timeline, Timelines, Track, UiHero,
};

/// Values closer than this count as equal (continuity, "invisible").
const EPSILON: f32 = 1e-3;
/// Closest allowed camera distance to the visor at full push-in (m): keeps the near plane out of the head.
const MIN_CLOSEUP_M: f32 = 0.2;
/// Smallest allowed zoom (a hero may shrink to 10 %, never vanish or flip).
const MIN_ZOOM: f32 = -0.9;
/// Largest absolute yaw of the lobby pose (degrees).
const MAX_YAW_DEGREES: f32 = 180.0;

/// Why the front-end tuning was rejected.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FrontEndError {
    /// The RON text does not match the schema.
    #[error("cannot parse frontend tuning: {0}")]
    Parse(String),
    /// Only version 1 exists.
    #[error("unsupported frontend tuning version {0}")]
    Version(u32),
    /// A number is NaN, infinite or out of its range.
    #[error("invalid number in {0}")]
    BadNumber(String),
    /// A track has no keys or its key times are not strictly increasing.
    #[error("timeline {timeline}: keys of {channel:?} are empty or not strictly increasing")]
    BadKeys { timeline: &'static str, channel: Channel },
    /// Two tracks animate the same channel in one timeline.
    #[error("timeline {timeline}: two tracks for {channel:?}")]
    DuplicateTrack { timeline: &'static str, channel: Channel },
    /// Wrong number of `HandoffFinished` events.
    #[error("timeline {timeline}: {count} HandoffFinished events, expected {expected}")]
    FinishCount { timeline: &'static str, count: usize, expected: usize },
    /// A channel jumps between the boot look, the title moment, the hand-off and the lobby look.
    #[error("timeline {timeline}: {channel:?} should be {expected} but is {found}")]
    Discontinuity { timeline: &'static str, channel: Channel, expected: f32, found: f32 },
    /// A UI hero changes spot (and text size) while visible.
    #[error("timeline {timeline}: {hero:?} changes spot while visible")]
    SwapVisible { timeline: &'static str, hero: UiHero },
    /// The prompt pulse clip writes a channel that does not loop.
    #[error("timeline prompt_pulse may only animate pulse channels, found {0:?}")]
    PulseChannel(Channel),
    /// A UI hero is missing from `heroes` or listed twice.
    #[error("every UI hero must be listed exactly once in heroes")]
    Heroes,
    /// A name is empty or holds characters outside printable ASCII.
    #[error("text must be non-empty printable ASCII: {0:?}")]
    BadText(String),
}

impl FrontEndTuning {
    /// Parses and validates a tuning file.
    pub fn parse(text: &str) -> Result<Self, FrontEndError> {
        let tuning: Self = ron::from_str(text).map_err(|error| FrontEndError::Parse(error.to_string()))?;
        tuning.validate()?;
        Ok(tuning)
    }

    /// Checks every rule (see the module doc). Pure.
    pub fn validate(&self) -> Result<(), FrontEndError> {
        if self.version != 1 {
            return Err(FrontEndError::Version(self.version));
        }
        validate_camera(&self.camera)?;
        validate_character(&self.character)?;
        if !(non_negative(self.glow.extra_blur_px) && non_negative(self.glow.extra_alpha)) {
            return Err(bad("glow"));
        }
        validate_heroes(&self.heroes)?;
        if !(self.handoff_timeout_secs.is_finite() && self.handoff_timeout_secs > 0.0) {
            return Err(bad("handoff_timeout_secs"));
        }

        let timelines = &self.timelines;
        for (name, timeline) in named(timelines) {
            validate_timeline(name, timeline)?;
        }
        if let Some(track) = timelines.prompt_pulse.tracks.iter().find(|track| !track.channel.loops()) {
            return Err(FrontEndError::PulseChannel(track.channel));
        }
        for (name, timeline) in named(timelines) {
            let expected = usize::from(name == "handoff" || name == "reduced_handoff");
            let count = timeline
                .events
                .iter()
                .filter(|event| event.cue == FrontEndCue::HandoffFinished)
                .count();
            if count != expected {
                return Err(FrontEndError::FinishCount { timeline: name, count, expected });
            }
        }
        check_pair(("title_moment", &timelines.title_moment), ("handoff", &timelines.handoff))?;
        check_pair(
            ("reduced_title_moment", &timelines.reduced_title_moment),
            ("reduced_handoff", &timelines.reduced_handoff),
        )
    }

    /// Safe tuning used when the file is invalid: today's camera framing and instant
    /// (0.05 s step) timelines, so the flow still reaches the lobby. Passes [`Self::validate`].
    pub fn fallback() -> Self {
        const STEP_SECS: f32 = 0.05;
        const BOOT_POSE: Pose = Pose { position: [-1.05, 1.35, 3.6], target: [-1.05, 1.05, 0.0] };
        let title = snap_timeline(STEP_SECS, Channel::boot_rest, after_title_fallback, Vec::new());
        let handoff = snap_timeline(
            STEP_SECS,
            after_title_fallback,
            Channel::lobby_rest,
            vec![TimedCue { at: STEP_SECS, cue: FrontEndCue::HandoffFinished }],
        );
        Self {
            version: 1,
            camera: CameraTuning {
                boot: BOOT_POSE,
                lobby: BOOT_POSE,
                visor_point: [0.0, 1.74, 0.12],
                closeup_offset: [0.0, 0.03, 0.62],
                depth_of_field: DofTuning { aperture_f_stops: 1.4, max_blur_px: 0.0, max_depth_m: 20.0 },
                bloom: BloomTuning { rest_intensity: 0.0, pulse_intensity: 0.0, threshold: 1.0, threshold_softness: 0.5 },
            },
            character: CharacterTuning {
                lobby_yaw_degrees: 0.0,
                visor_part: "Body_Head".to_owned(),
                visor_color: [1.0, 0.16, 0.1],
                visor_peak_nits: 0.0,
            },
            glow: GlowTuning { extra_blur_px: 0.0, extra_alpha: 0.0 },
            heroes: UiHero::ALL
                .into_iter()
                .map(|hero| HeroTuning { hero, drift_px: [0.0, 0.0], zoom: 0.0 })
                .collect(),
            handoff_timeout_secs: 1.0,
            timelines: Timelines {
                title_moment: title.clone(),
                prompt_pulse: Timeline { duration: 1.0, tracks: Vec::new(), events: Vec::new() },
                handoff: handoff.clone(),
                reduced_title_moment: title,
                reduced_handoff: handoff,
            },
        }
    }
}

/// The fallback's look after the title moment: loading UI gone, prompt shown, visor on.
fn after_title_fallback(channel: Channel) -> f32 {
    match channel {
        Channel::GroupAlpha(super::schema::Group::LoadingOnly) => 0.0,
        Channel::GroupAlpha(super::schema::Group::Prompt) | Channel::VisorGlow => 1.0,
        other => other.boot_rest(),
    }
}

/// A timeline that steps every channel from `from` to `to` at `secs`; UI heroes blink out
/// for half the step so their spot change is never visible.
fn snap_timeline(secs: f32, from: impl Fn(Channel) -> f32, to: impl Fn(Channel) -> f32, events: Vec<TimedCue>) -> Timeline {
    let half = secs / 2.0;
    let mut tracks = Vec::new();
    for channel in Channel::all() {
        let (start, end) = (from(channel), to(channel));
        if (start - end).abs() <= EPSILON {
            continue;
        }
        let swap_at = if matches!(channel, Channel::HeroFlight(_)) { half } else { secs };
        tracks.push(Track {
            channel,
            keys: vec![TrackKey::new(0.0, start, Ease::Linear), TrackKey::new(swap_at, end, Ease::Step)],
        });
        if let Channel::HeroFlight(hero) = channel {
            tracks.push(Track {
                channel: Channel::HeroAlpha(hero),
                keys: vec![
                    TrackKey::new(0.0, 1.0, Ease::Linear),
                    TrackKey::new(half, 0.0, Ease::Step),
                    TrackKey::new(secs, 1.0, Ease::Step),
                ],
            });
        }
    }
    Timeline { duration: secs, tracks, events }
}

fn named(timelines: &Timelines) -> [(&'static str, &Timeline); 5] {
    [
        ("title_moment", &timelines.title_moment),
        ("prompt_pulse", &timelines.prompt_pulse),
        ("handoff", &timelines.handoff),
        ("reduced_title_moment", &timelines.reduced_title_moment),
        ("reduced_handoff", &timelines.reduced_handoff),
    ]
}

fn bad(context: &str) -> FrontEndError {
    FrontEndError::BadNumber(context.to_owned())
}

fn non_negative(value: f32) -> bool {
    value.is_finite() && value >= 0.0
}

fn unit(value: f32) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}

fn finite3(values: [f32; 3]) -> bool {
    values.iter().all(|value| value.is_finite())
}

fn validate_camera(camera: &CameraTuning) -> Result<(), FrontEndError> {
    for (name, pose) in [("camera.boot", camera.boot), ("camera.lobby", camera.lobby)] {
        let distance = distance(pose.position, pose.target);
        if !(finite3(pose.position) && finite3(pose.target) && distance > EPSILON) {
            return Err(bad(name));
        }
    }
    let offset = camera.closeup_offset;
    if !(finite3(camera.visor_point) && finite3(offset) && distance(offset, [0.0; 3]) >= MIN_CLOSEUP_M) {
        return Err(bad("camera.visor_point / camera.closeup_offset"));
    }
    let dof = camera.depth_of_field;
    if !(dof.aperture_f_stops.is_finite()
        && dof.aperture_f_stops > 0.0
        && non_negative(dof.max_blur_px)
        && dof.max_depth_m.is_finite()
        && dof.max_depth_m > 0.0)
    {
        return Err(bad("camera.depth_of_field"));
    }
    let bloom = camera.bloom;
    if !(unit(bloom.rest_intensity)
        && unit(bloom.pulse_intensity)
        && non_negative(bloom.threshold)
        && unit(bloom.threshold_softness))
    {
        return Err(bad("camera.bloom"));
    }
    Ok(())
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt()
}

fn validate_character(character: &CharacterTuning) -> Result<(), FrontEndError> {
    if !(character.lobby_yaw_degrees.is_finite() && character.lobby_yaw_degrees.abs() <= MAX_YAW_DEGREES) {
        return Err(bad("character.lobby_yaw_degrees"));
    }
    if !(character.visor_color.into_iter().all(unit) && non_negative(character.visor_peak_nits)) {
        return Err(bad("character.visor"));
    }
    let name = &character.visor_part;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
        return Err(FrontEndError::BadText(name.clone()));
    }
    Ok(())
}

fn validate_heroes(heroes: &[HeroTuning]) -> Result<(), FrontEndError> {
    let each_once = UiHero::ALL
        .iter()
        .all(|hero| heroes.iter().filter(|tuning| tuning.hero == *hero).count() == 1);
    if !(each_once && heroes.len() == UiHero::ALL.len()) {
        return Err(FrontEndError::Heroes);
    }
    for tuning in heroes {
        if !(tuning.drift_px.iter().all(|value| value.is_finite()) && tuning.zoom.is_finite() && tuning.zoom >= MIN_ZOOM) {
            return Err(bad(&format!("heroes.{:?}", tuning.hero)));
        }
    }
    Ok(())
}

fn validate_timeline(name: &'static str, timeline: &Timeline) -> Result<(), FrontEndError> {
    let duration = timeline.duration;
    if !(duration.is_finite() && duration > 0.0) {
        return Err(bad(&format!("{name}.duration")));
    }
    let in_clip = |at: f32| at.is_finite() && (0.0..=duration).contains(&at);
    for (index, track) in timeline.tracks.iter().enumerate() {
        let channel = track.channel;
        if timeline.tracks.iter().take(index).any(|earlier| earlier.channel == channel) {
            return Err(FrontEndError::DuplicateTrack { timeline: name, channel });
        }
        let sorted = !track.keys.is_empty() && track.keys.array_windows().all(|[earlier, later]| earlier.at < later.at);
        if !sorted {
            return Err(FrontEndError::BadKeys { timeline: name, channel });
        }
        let values_ok = track.keys.iter().all(|key| {
            in_clip(key.at) && key.value.is_finite() && (!channel.normalised() || unit(key.value))
        });
        if !values_ok {
            return Err(bad(&format!("{name}.{channel:?}")));
        }
    }
    if timeline.events.iter().any(|event| !in_clip(event.at)) {
        return Err(bad(&format!("{name}.events")));
    }
    Ok(())
}

/// Continuity and swap rules for one title moment + hand-off pair.
fn check_pair(title: (&'static str, &Timeline), handoff: (&'static str, &Timeline)) -> Result<(), FrontEndError> {
    let (title_name, title) = title;
    let (handoff_name, handoff) = handoff;
    for channel in Channel::all().into_iter().filter(|channel| !channel.loops()) {
        let boot = channel.boot_rest();
        if let Some(start) = title.start_value(channel) {
            same(title_name, channel, boot, start)?;
        }
        let after_title = title.end_value(channel).unwrap_or(boot);
        if let Some(start) = handoff.start_value(channel) {
            same(handoff_name, channel, after_title, start)?;
        }
        let after_handoff = handoff.end_value(channel).unwrap_or(after_title);
        same(handoff_name, channel, channel.lobby_rest(), after_handoff)?;
    }
    for hero in UiHero::ALL {
        for (name, timeline, carried_alpha) in [
            (title_name, title, Channel::HeroAlpha(hero).boot_rest()),
            (handoff_name, handoff, title.end_value(Channel::HeroAlpha(hero)).unwrap_or(1.0)),
        ] {
            let Some(flight) = timeline.track(Channel::HeroFlight(hero)) else { continue };
            let Some(at) = swap_time(&flight.keys) else { continue };
            let alpha = timeline.value_at(Channel::HeroAlpha(hero), at).unwrap_or(carried_alpha);
            if alpha > EPSILON {
                return Err(FrontEndError::SwapVisible { timeline: name, hero });
            }
        }
    }
    Ok(())
}

fn same(timeline: &'static str, channel: Channel, expected: f32, found: f32) -> Result<(), FrontEndError> {
    if (expected - found).abs() <= EPSILON {
        Ok(())
    } else {
        Err(FrontEndError::Discontinuity { timeline, channel, expected, found })
    }
}

/// When the flight first leaves 0: at the previous key for a continuous ease, at the key for `Step`.
fn swap_time(keys: &[TrackKey]) -> Option<f32> {
    let first = keys.first()?;
    if first.value > EPSILON {
        return Some(first.at);
    }
    keys.windows(2).find_map(|pair| {
        let [from, to] = pair else { return None };
        (from.value <= EPSILON && to.value > EPSILON)
            .then_some(if to.ease == Ease::Step { to.at } else { from.at })
    })
}

#[cfg(test)]
mod tests {
    use super::super::embedded_text;
    use super::super::schema::{Group, HeroId};
    use super::*;

    fn embedded() -> FrontEndTuning {
        FrontEndTuning::parse(embedded_text()).expect("embedded frontend.ron is valid")
    }

    fn track_mut(timeline: &mut Timeline, channel: Channel) -> &mut Track {
        timeline.tracks.iter_mut().find(|track| track.channel == channel).expect("track exists")
    }

    #[test]
    fn embedded_tuning_parses_and_validates() {
        let tuning = embedded();
        assert_eq!(tuning.version, 1);
        assert_eq!(tuning.character.visor_part, "Body_Head");
        for hero in UiHero::ALL {
            assert!(tuning.hero(hero).is_some(), "{hero:?}");
        }
        let handoff = &tuning.timelines.handoff;
        assert!((2.5..=3.5).contains(&handoff.duration), "about 3 s, got {}", handoff.duration);
        assert!(tuning.input_delay_secs(true) < tuning.input_delay_secs(false));
        assert!(handoff.events.iter().any(|event| event.cue == FrontEndCue::HeroDocked(HeroId::Title)));
        // Reduced motion: no push-in, no glow flash.
        assert!(tuning.timelines.reduced_handoff.track(Channel::CameraPush).is_none());
        assert!(tuning.timelines.reduced_title_moment.track(Channel::GlowPulse).is_none());
    }

    #[test]
    fn fallback_is_valid_and_reaches_the_lobby() {
        let fallback = FrontEndTuning::fallback();
        assert_eq!(fallback.validate(), Ok(()));
        let handoff = &fallback.timelines.handoff;
        assert_eq!(handoff.end_value(Channel::HeroFlight(UiHero::Title)), Some(1.0));
        assert_eq!(handoff.events.len(), 1);
    }

    #[test]
    fn parse_and_version_errors() {
        assert!(matches!(FrontEndTuning::parse("(version: 1"), Err(FrontEndError::Parse(_))));
        let mut tuning = embedded();
        tuning.version = 2;
        assert_eq!(tuning.validate(), Err(FrontEndError::Version(2)));
    }

    #[test]
    fn number_errors() {
        let mut nan = embedded();
        nan.camera.visor_point[1] = f32::NAN;
        assert!(matches!(nan.validate(), Err(FrontEndError::BadNumber(_))));

        let mut too_close = embedded();
        too_close.camera.closeup_offset = [0.0, 0.0, 0.05];
        assert!(matches!(too_close.validate(), Err(FrontEndError::BadNumber(_))));

        let mut bloom = embedded();
        bloom.camera.bloom.rest_intensity = 2.0;
        assert!(matches!(bloom.validate(), Err(FrontEndError::BadNumber(_))));

        let mut duration = embedded();
        duration.timelines.handoff.duration = 0.0;
        assert!(matches!(duration.validate(), Err(FrontEndError::BadNumber(_))));

        let mut value = embedded();
        track_mut(&mut value.timelines.handoff, Channel::CameraPush).keys[1].value = 1.5;
        assert!(matches!(value.validate(), Err(FrontEndError::BadNumber(_))));

        let mut event = embedded();
        event.timelines.title_moment.events[0].at = 99.0;
        assert!(matches!(event.validate(), Err(FrontEndError::BadNumber(_))));

        // The visor glow (colour 0..1 each, peak nits finite and >= 0).
        for broken in [f32::NAN, -1.0, f32::INFINITY] {
            let mut nits = embedded();
            nits.character.visor_peak_nits = broken;
            assert_eq!(nits.validate(), Err(FrontEndError::BadNumber("character.visor".to_owned())), "{broken}");
        }
        let mut colour = embedded();
        colour.character.visor_color = [1.5, 0.1, 0.06];
        assert_eq!(colour.validate(), Err(FrontEndError::BadNumber("character.visor".to_owned())));

        let mut timeout = embedded();
        timeout.handoff_timeout_secs = -1.0;
        assert!(matches!(timeout.validate(), Err(FrontEndError::BadNumber(_))));
    }

    #[test]
    fn track_errors() {
        let mut unsorted = embedded();
        let keys = &mut track_mut(&mut unsorted.timelines.handoff, Channel::CameraPush).keys;
        keys.swap(0, 1);
        assert_eq!(
            unsorted.validate(),
            Err(FrontEndError::BadKeys { timeline: "handoff", channel: Channel::CameraPush })
        );

        let mut empty = embedded();
        track_mut(&mut empty.timelines.handoff, Channel::CameraPush).keys.clear();
        assert!(matches!(empty.validate(), Err(FrontEndError::BadKeys { .. })));

        let mut duplicate = embedded();
        let copy = track_mut(&mut duplicate.timelines.handoff, Channel::CameraPush).clone();
        duplicate.timelines.handoff.tracks.push(copy);
        assert_eq!(
            duplicate.validate(),
            Err(FrontEndError::DuplicateTrack { timeline: "handoff", channel: Channel::CameraPush })
        );

        let mut pulse = embedded();
        pulse.timelines.prompt_pulse.tracks.push(Track {
            channel: Channel::CameraPush,
            keys: vec![TrackKey::new(0.0, 0.0, Ease::Linear), TrackKey::new(1.0, 1.0, Ease::Linear)],
        });
        assert_eq!(pulse.validate(), Err(FrontEndError::PulseChannel(Channel::CameraPush)));
    }

    #[test]
    fn finish_count_errors() {
        let mut missing = embedded();
        missing.timelines.handoff.events.retain(|event| event.cue != FrontEndCue::HandoffFinished);
        assert_eq!(
            missing.validate(),
            Err(FrontEndError::FinishCount { timeline: "handoff", count: 0, expected: 1 })
        );

        let mut extra = embedded();
        extra.timelines.title_moment.events.push(TimedCue { at: 0.0, cue: FrontEndCue::HandoffFinished });
        assert_eq!(
            extra.validate(),
            Err(FrontEndError::FinishCount { timeline: "title_moment", count: 1, expected: 0 })
        );
    }

    #[test]
    fn continuity_errors() {
        // The title moment must start at the boot look (the 86 % screen).
        let mut start = embedded();
        track_mut(&mut start.timelines.title_moment, Channel::GroupAlpha(Group::LoadingOnly)).keys[0].value = 0.5;
        assert!(matches!(
            start.validate(),
            Err(FrontEndError::Discontinuity { timeline: "title_moment", .. })
        ));

        // The hand-off must start where the title moment ended.
        let mut seam = embedded();
        track_mut(&mut seam.timelines.handoff, Channel::GroupAlpha(Group::Prompt)).keys[0].value = 0.0;
        assert!(matches!(seam.validate(), Err(FrontEndError::Discontinuity { timeline: "handoff", .. })));

        // The hand-off must end at the lobby look (= the return trip).
        let mut end = embedded();
        let turn = track_mut(&mut end.timelines.handoff, Channel::HeroTurn);
        if let Some(last) = turn.keys.last_mut() {
            last.value = 0.5;
        }
        assert_eq!(
            end.validate(),
            Err(FrontEndError::Discontinuity {
                timeline: "handoff",
                channel: Channel::HeroTurn,
                expected: 1.0,
                found: 0.5
            })
        );
    }

    #[test]
    fn swap_and_text_errors() {
        let mut visible = embedded();
        visible.timelines.handoff.tracks.retain(|track| track.channel != Channel::HeroAlpha(UiHero::Title));
        assert_eq!(
            visible.validate(),
            Err(FrontEndError::SwapVisible { timeline: "handoff", hero: UiHero::Title })
        );

        let mut heroes = embedded();
        heroes.heroes.pop();
        assert_eq!(heroes.validate(), Err(FrontEndError::Heroes));

        let mut text = embedded();
        text.character.visor_part = "Body\u{b7}Head".to_owned();
        assert!(matches!(text.validate(), Err(FrontEndError::BadText(_))));
    }

    #[test]
    fn swap_time_follows_the_ease() {
        let continuous = [TrackKey::new(0.0, 0.0, Ease::Linear), TrackKey::new(1.2, 0.0, Ease::Linear), TrackKey::new(2.4, 1.0, Ease::CubicOut)];
        assert_eq!(swap_time(&continuous), Some(1.2));
        let step = [TrackKey::new(0.0, 0.0, Ease::Linear), TrackKey::new(0.25, 1.0, Ease::Step)];
        assert_eq!(swap_time(&step), Some(0.25));
        assert_eq!(swap_time(&[TrackKey::new(0.0, 0.0, Ease::Linear)]), None);
    }
}
