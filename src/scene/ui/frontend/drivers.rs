//! Driver components: the small `f32` values the front-end clips animate (through
//! `sdk::animation::FieldChannel`). Presentation systems map them to the camera, depth of field,
//! bloom, the character, materials and UI.
//!
//! Each driver lives on its own entity (FrontEnd-scoped) with an `AnimationTargetId` and
//! `AnimatedBy(director)`, so the clips can target UI that is spawned later (the lobby).

use bevy::animation::{AnimatedBy, AnimationTargetId};
use bevy::prelude::*;

use crate::sdk::animation::{DriverField, EasedTrack, add_driver_track};
use crate::sdk::assets::frontend::{Channel, Group, UiHero};
use crate::sdk::schedule::FrontEnd;

/// Camera rig: 0..1 each (see `Channel`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CameraDriver {
    pub push: f32,
    pub settle: f32,
    pub focus: f32,
}

/// Visor power and the completion glow pulse, 0..1 each.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GlowDriver {
    pub visor: f32,
    pub pulse: f32,
}

/// The character's turn toward the lobby 3/4 pose, 0..1.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct TurnDriver {
    pub turn: f32,
}

/// One UI group: opacity, vertical offset (px) and the looping opacity multiplier.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GroupDriver {
    pub group: Group,
    pub alpha: f32,
    pub offset: f32,
    pub pulse: f32,
}

impl GroupDriver {
    /// Opacity to show (alpha times pulse), 0..1.
    pub fn opacity(&self) -> f32 {
        (self.alpha * self.pulse).clamp(0.0, 1.0)
    }
}

/// One shared UI element: spot flight, opacity, drift and zoom shares, 0..1 each.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct HeroDriver {
    pub hero: UiHero,
    pub flight: f32,
    pub alpha: f32,
    pub drift: f32,
    pub zoom: f32,
}

/// One animatable field per channel kind.
macro_rules! driver_fields {
    ($($name:ident => $driver:ident . $field:ident),* $(,)?) => {
        $(
            #[doc = concat!("`", stringify!($driver), "::", stringify!($field), "` as an animatable field.")]
            pub struct $name;

            impl DriverField for $name {
                type Driver = $driver;

                fn field(driver: &mut $driver) -> &mut f32 {
                    &mut driver.$field
                }
            }
        )*
    };
}

driver_fields!(
    CameraPushField => CameraDriver.push,
    CameraSettleField => CameraDriver.settle,
    CameraFocusField => CameraDriver.focus,
    VisorGlowField => GlowDriver.visor,
    GlowPulseField => GlowDriver.pulse,
    TurnField => TurnDriver.turn,
    GroupAlphaField => GroupDriver.alpha,
    GroupOffsetField => GroupDriver.offset,
    GroupPulseField => GroupDriver.pulse,
    HeroFlightField => HeroDriver.flight,
    HeroAlphaField => HeroDriver.alpha,
    HeroDriftField => HeroDriver.drift,
    HeroZoomField => HeroDriver.zoom,
);

const ROOT: &str = "frontend";

fn group_name(group: Group) -> &'static str {
    match group {
        Group::LoadingOnly => "loading_only",
        Group::Prompt => "prompt",
        Group::LobbyOnly => "lobby_only",
    }
}

fn hero_name(hero: UiHero) -> &'static str {
    match hero {
        UiHero::Title => "title",
        UiHero::Subtitle => "subtitle",
        UiHero::Version => "version",
    }
}

fn camera_target() -> AnimationTargetId {
    AnimationTargetId::from_iter([ROOT, "camera"])
}

fn glow_target() -> AnimationTargetId {
    AnimationTargetId::from_iter([ROOT, "glow"])
}

fn turn_target() -> AnimationTargetId {
    AnimationTargetId::from_iter([ROOT, "turn"])
}

fn group_target(group: Group) -> AnimationTargetId {
    AnimationTargetId::from_iter([ROOT, "group", group_name(group)])
}

fn hero_target(hero: UiHero) -> AnimationTargetId {
    AnimationTargetId::from_iter([ROOT, "hero", hero_name(hero)])
}

/// The driver entity a channel animates.
pub fn target_of(channel: Channel) -> AnimationTargetId {
    match channel {
        Channel::CameraPush | Channel::CameraSettle | Channel::CameraFocus => camera_target(),
        Channel::VisorGlow | Channel::GlowPulse => glow_target(),
        Channel::HeroTurn => turn_target(),
        Channel::GroupAlpha(group) | Channel::GroupOffset(group) | Channel::GroupPulse(group) => group_target(group),
        Channel::HeroFlight(hero) | Channel::HeroAlpha(hero) | Channel::HeroDrift(hero) | Channel::HeroZoom(hero) => {
            hero_target(hero)
        }
    }
}

/// Adds `track` for `channel` to `clip`.
pub fn add_channel_track(clip: &mut AnimationClip, channel: Channel, track: EasedTrack) {
    let target = target_of(channel);
    match channel {
        Channel::CameraPush => add_driver_track::<CameraPushField>(clip, target, track),
        Channel::CameraSettle => add_driver_track::<CameraSettleField>(clip, target, track),
        Channel::CameraFocus => add_driver_track::<CameraFocusField>(clip, target, track),
        Channel::VisorGlow => add_driver_track::<VisorGlowField>(clip, target, track),
        Channel::GlowPulse => add_driver_track::<GlowPulseField>(clip, target, track),
        Channel::HeroTurn => add_driver_track::<TurnField>(clip, target, track),
        Channel::GroupAlpha(_) => add_driver_track::<GroupAlphaField>(clip, target, track),
        Channel::GroupOffset(_) => add_driver_track::<GroupOffsetField>(clip, target, track),
        Channel::GroupPulse(_) => add_driver_track::<GroupPulseField>(clip, target, track),
        Channel::HeroFlight(_) => add_driver_track::<HeroFlightField>(clip, target, track),
        Channel::HeroAlpha(_) => add_driver_track::<HeroAlphaField>(clip, target, track),
        Channel::HeroDrift(_) => add_driver_track::<HeroDriftField>(clip, target, track),
        Channel::HeroZoom(_) => add_driver_track::<HeroZoomField>(clip, target, track),
    }
}

impl CameraDriver {
    fn at_rest(rest: impl Fn(Channel) -> f32) -> Self {
        Self { push: rest(Channel::CameraPush), settle: rest(Channel::CameraSettle), focus: rest(Channel::CameraFocus) }
    }
}

impl GlowDriver {
    fn at_rest(rest: impl Fn(Channel) -> f32) -> Self {
        Self { visor: rest(Channel::VisorGlow), pulse: rest(Channel::GlowPulse) }
    }
}

impl TurnDriver {
    fn at_rest(rest: impl Fn(Channel) -> f32) -> Self {
        Self { turn: rest(Channel::HeroTurn) }
    }
}

impl GroupDriver {
    fn at_rest(group: Group, rest: impl Fn(Channel) -> f32) -> Self {
        Self {
            group,
            alpha: rest(Channel::GroupAlpha(group)),
            offset: rest(Channel::GroupOffset(group)),
            pulse: rest(Channel::GroupPulse(group)),
        }
    }
}

impl HeroDriver {
    fn at_rest(hero: UiHero, rest: impl Fn(Channel) -> f32) -> Self {
        Self {
            hero,
            flight: rest(Channel::HeroFlight(hero)),
            alpha: rest(Channel::HeroAlpha(hero)),
            drift: rest(Channel::HeroDrift(hero)),
            zoom: rest(Channel::HeroZoom(hero)),
        }
    }
}

/// Spawns every driver entity, animated by `director`, at the `rest` values.
pub fn spawn_drivers(commands: &mut Commands, director: Entity, rest: impl Fn(Channel) -> f32 + Copy) {
    let scoped = DespawnOnExit(FrontEnd);
    let animated = AnimatedBy(director);
    commands.spawn((
        Name::new("Driver camera"),
        CameraDriver::at_rest(rest),
        camera_target(),
        animated,
        scoped.clone(),
    ));
    commands.spawn((Name::new("Driver glow"), GlowDriver::at_rest(rest), glow_target(), animated, scoped.clone()));
    commands.spawn((Name::new("Driver turn"), TurnDriver::at_rest(rest), turn_target(), animated, scoped.clone()));
    for group in Group::ALL {
        commands.spawn((
            Name::new(format!("Driver group {}", group_name(group))),
            GroupDriver::at_rest(group, rest),
            group_target(group),
            animated,
            scoped.clone(),
        ));
    }
    for hero in UiHero::ALL {
        commands.spawn((
            Name::new(format!("Driver hero {}", hero_name(hero))),
            HeroDriver::at_rest(hero, rest),
            hero_target(hero),
            animated,
            scoped.clone(),
        ));
    }
}

/// Every driver, for snapping them all to rest values.
#[derive(bevy::ecs::system::SystemParam)]
pub struct AllDrivers<'w, 's> {
    camera: Query<'w, 's, &'static mut CameraDriver>,
    glow: Query<'w, 's, &'static mut GlowDriver>,
    turn: Query<'w, 's, &'static mut TurnDriver>,
    groups: Query<'w, 's, &'static mut GroupDriver>,
    heroes: Query<'w, 's, &'static mut HeroDriver>,
}

impl AllDrivers<'_, '_> {
    /// Sets every driver to the `rest` values (only the ones that differ are marked changed).
    pub fn snap(&mut self, rest: impl Fn(Channel) -> f32 + Copy) {
        for mut driver in &mut self.camera {
            driver.set_if_neq(CameraDriver::at_rest(rest));
        }
        for mut driver in &mut self.glow {
            driver.set_if_neq(GlowDriver::at_rest(rest));
        }
        for mut driver in &mut self.turn {
            driver.set_if_neq(TurnDriver::at_rest(rest));
        }
        for mut driver in &mut self.groups {
            let group = driver.group;
            driver.set_if_neq(GroupDriver::at_rest(group, rest));
        }
        for mut driver in &mut self.heroes {
            let hero = driver.hero;
            driver.set_if_neq(HeroDriver::at_rest(hero, rest));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn every_channel_has_its_own_target_and_field() {
        // Channels of one driver share a target; different drivers never do.
        let targets: HashSet<AnimationTargetId> = Channel::all().into_iter().map(target_of).collect();
        assert_eq!(targets.len(), 3 + Group::ALL.len() + UiHero::ALL.len());
        let mut clip = AnimationClip::default();
        for channel in Channel::all() {
            let track = EasedTrack::new(vec![crate::sdk::animation::TrackKey::new(
                0.0,
                0.5,
                crate::sdk::animation::Ease::default(),
            )])
            .expect("one key");
            add_channel_track(&mut clip, channel, track);
        }
        let curves: usize = clip.curves().values().map(Vec::len).sum();
        assert_eq!(curves, Channel::all().len());
    }

    #[test]
    fn rest_values_build_the_boot_and_lobby_looks() {
        let boot = HeroDriver::at_rest(UiHero::Title, Channel::boot_rest);
        assert_eq!((boot.flight, boot.alpha), (0.0, 1.0));
        let lobby = HeroDriver::at_rest(UiHero::Title, Channel::lobby_rest);
        assert_eq!((lobby.flight, lobby.alpha), (1.0, 1.0));
        assert_exact_eq!(GroupDriver::at_rest(Group::LoadingOnly, Channel::boot_rest).opacity(), 1.0);
        assert_exact_eq!(GroupDriver::at_rest(Group::LobbyOnly, Channel::boot_rest).opacity(), 0.0);
        assert_exact_eq!(GroupDriver::at_rest(Group::LobbyOnly, Channel::lobby_rest).opacity(), 1.0);
        assert_exact_eq!(CameraDriver::at_rest(Channel::lobby_rest).settle, 1.0);
    }
}
