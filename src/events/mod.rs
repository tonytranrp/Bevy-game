//! Event TYPES and their registration only. Handlers live in `logic/` or `scene/`.
//!
//! Naming rule:
//! - `...Requested` = an order, handled by exactly one system.
//! - past tense (`GamePaused`, `PlayerSpawned`) = a fact anyone may react to.
//!
//! Values that change every frame (move direction, position) are components,
//! never events.
//!
//! Many events are planned ahead and not sent yet; they are registered now so
//! the catalog is complete and the names are stable.

pub mod messages;
pub mod triggers;

use std::any::TypeId;

use bevy::prelude::*;

/// Every game event with its area, for debug overlays and monitoring.
#[derive(Resource, Debug, Default)]
pub struct EventCatalog {
    pub entries: Vec<EventInfo>,
}

#[derive(Debug, Clone)]
#[cfg_attr(not(test), expect(dead_code, reason = "read by the planned debug overlay and the inspector"))]
pub struct EventInfo {
    pub area: &'static str,
    pub name: &'static str,
    pub kind: EventKind,
    /// `TypeId` of the `Messages<T>` resource (queued messages only): lets a test find which systems
    /// read it in the built app (`scene/order_handlers_tests.rs`).
    pub messages: Option<TypeId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// Queued `Message`: read with `MessageReader`, many readers.
    Message,
    /// Instant `Event` / `EntityEvent`: handled by `On<E>` observers.
    Trigger,
}

impl EventCatalog {
    fn add(&mut self, area: &'static str, full_name: &'static str, kind: EventKind, messages: Option<TypeId>) {
        let name = full_name.rsplit("::").next().unwrap_or(full_name);
        self.entries.push(EventInfo { area, name, kind, messages });
    }
}

/// Registers queued messages: `add_message`, a catalog entry, and (with the
/// `dev` feature) a logger so every sent message shows up in the console.
macro_rules! register_messages {
    ($app:expr, $area:literal, [$($ty:ty),* $(,)?]) => {{
        $(
            $app.add_message::<$ty>();
            $app.world_mut()
                .resource_mut::<EventCatalog>()
                .add($area, ::std::any::type_name::<$ty>(), EventKind::Message, Some(TypeId::of::<Messages<$ty>>()));
            #[cfg(feature = "dev")]
            $app.add_systems(Last, log_messages::<$ty>.in_set(MessageLogSystems));
        )*
    }};
}

/// Lists instant (observer) events in the catalog. Nothing to register in Bevy.
macro_rules! register_triggers {
    ($app:expr, $area:literal, [$($ty:ty),* $(,)?]) => {{
        $(
            $app.world_mut()
                .resource_mut::<EventCatalog>()
                .add($area, ::std::any::type_name::<$ty>(), EventKind::Trigger, None);
        )*
    }};
}

/// The dev message loggers (they read every message; not handlers).
#[cfg(feature = "dev")]
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MessageLogSystems;

#[cfg(feature = "dev")]
fn log_messages<M: Message + std::fmt::Debug>(mut reader: MessageReader<M>) {
    for message in reader.read() {
        info!(target: "events", "{message:?}");
    }
}

pub struct EventsPlugin;

impl Plugin for EventsPlugin {
    // Hand-grouped registration lists (one line per related group) read better than one name per line.
    #[rustfmt::skip]
    fn build(&self, app: &mut App) {
        use messages::{
            app as a, audio as au, camera as cam, chemistry as ch, combat as c, energy as e, frontend as f, input as i, loading as ld, lobby as l,
            player as p, save as sv, settings as s, traversal as tr, ui as u, world as w,
        };
        use triggers::{animation as anim, damage as dmg, frontend as ft, world as tw};

        app.init_resource::<EventCatalog>();

        register_messages!(app, "app", [
            a::PauseRequested, a::ResumeRequested, a::QuitRequested,
            a::AppStateChanged, a::GamePaused, a::GameResumed,
            a::PlayRequested, a::ReturnToMenuRequested,
        ]);
        register_messages!(app, "loading", [
            ld::LoadingStarted, ld::LoadingStageStarted, ld::LoadingAssetFailed, ld::LoadingStageRetrying,
            ld::LoadingStageFailed, ld::LoadingStageSkipped, ld::LoadingStageCompleted, ld::LoadingFinished,
            ld::LoadingRetryRequested, ld::LoadingSkipRequested, ld::LeaveLoadingRequested,
        ]);
        register_messages!(app, "lobby", [
            l::ReadyToggleRequested, l::CancelReadyRequested, l::ReadyChanged, l::AllPlayersReady,
            l::CountdownStarted, l::CountdownTick, l::CountdownCancelled, l::MatchStarting,
        ]);
        register_messages!(app, "audio", [au::MusicCueRequested]);
        register_messages!(app, "frontend", [
            f::ContinueRequested, f::TitleMomentStarted, f::HandoffStarted, f::GlowPulse, f::VisorPowerUp,
            f::ParticleBurstRequested, f::SoundCueRequested, f::HeroDocked, f::HandoffFinished,
        ]);
        register_messages!(app, "input", [
            i::RebindRequested, i::CursorLockChanged, i::InputDeviceChanged, i::BindingsChanged, i::RebindRefused,
        ]);
        register_messages!(app, "player", [
            p::PlacePlayerRequested, p::PlayerPlaced,
            p::PlayerSpawned, p::PlayerDespawned, p::MovementModeChanged,
            p::PlayerJumped, p::PlayerLanded,
        ]);
        register_messages!(app, "traversal", [
            tr::MantleStarted, tr::MantleFinished, tr::ClimbStarted, tr::ClimbFinished,
            tr::StaminaDepleted, tr::StaminaRecovered, tr::SlideStarted, tr::SlideFinished,
        ]);
        register_messages!(app, "camera", [
            cam::CameraModeRequested, cam::CameraCutRequested, cam::CameraShakeRequested, cam::CameraImpulseRequested,
            cam::CameraInteractionRequested, cam::CinematicRequested, cam::CameraPresetRequested,
            cam::CameraProfileRequested, cam::PhotoModeRequested,
            cam::CameraModeChanged, cam::CameraCutHappened, cam::CameraBlendFinished, cam::CameraInteractionFinished,
            cam::CinematicFinished, cam::CameraObstructed, cam::CameraRequestRefused,
        ]);
        register_messages!(app, "combat", [c::DealDamageRequested, c::HealthChanged, c::EntityDied]);
        register_messages!(app, "world", [
            w::RegionTravelRequested, w::RegionTravelRefused, w::RegionLoadStarted, w::RegionEntered, w::RegionLeft,
            w::RegionUnlocked, w::RegionUnlockRequested, w::TeleportPointUnlocked,
            w::LocalTeleportRequested, w::LocalTeleportRefused, w::LocalTeleportCompleted,
            w::DayPhaseChanged, w::NewDayStarted, w::WeatherChanged, w::WindChanged,
        ]);
        register_messages!(app, "energy", [
            e::SiteRepairRequested, e::SitePowerOnRequested, e::SiteRefuelRequested, e::SiteRequestRefused,
            e::SiteRepairProgressed, e::EnergySiteStateChanged, e::SitePoweredOn, e::SiteOutputChanged,
        ]);
        register_messages!(app, "chemistry", [
            ch::GatherRequested, ch::GatherRefused, ch::ResourceGathered,
            ch::RefineRequested, ch::RefineRefused, ch::RefineStarted, ch::RefineCompleted, ch::InventoryChanged,
        ]);
        register_messages!(app, "ui", [
            u::ShowNotification,
            u::MenuOpened, u::MenuClosed, u::HudVisibilityChanged,
        ]);
        register_messages!(app, "settings", [
            s::ChangeSettingRequested, s::SettingsChanged, s::SettingRefused, s::SettingsFileProblem, s::SettingsSaveFailed,
        ]);
        register_messages!(app, "save", [
            sv::SaveGameRequested, sv::AutosaveRequested, sv::AutosaveRefused, sv::LoadGameRequested, sv::NewGameRequested, sv::NewGameStarted, sv::NewGameRefused, sv::GameSaved, sv::GameLoaded, sv::SaveRefused, sv::LoadRefused,
        ]);

        register_triggers!(app, "combat", [dmg::Damage]);
        register_triggers!(app, "animation", [anim::Footstep]);
        register_triggers!(app, "frontend", [ft::FrontEndKeyframe]);
        register_triggers!(app, "world", [tw::TeleportPadEntered, tw::ResourceNodeDepleted, tw::ResourceNodeRespawned]);

        let count = app.world().resource::<EventCatalog>().entries.len();
        debug!("event catalog: {count} events registered");
    }
}
