//! The open world: region travel, local teleports, unlocks, the world clock, weather and wind.
//!
//! Orders (one handler each):
//! - `RegionTravelRequested` -> `logic::world::travel::handle_travel_requests`;
//! - `LocalTeleportRequested` -> `logic::world::travel::handle_local_teleports`;
//! - `RegionUnlockRequested` (debug/cheat) -> `logic::world::unlocks::handle_unlock_requests`
//!   (`dev` feature only; ignored in other builds).
//!
//! Facts: everything else. Per-frame values (time of day, sun, weather blend, wind vector) are resources
//! in `logic::time_weather`, never messages; `WindChanged` is only sent when a speed threshold is crossed.
//!
//! The old planned `LoadLevelRequested` / `LevelLoaded` / `CheckpointReached` were removed: regions and
//! teleport pads replace levels and checkpoints (no message was ever sent).

use bevy::prelude::*;

pub use crate::sdk::world::{DayPhase, RegionId, TeleportPointId, WeatherKind};

/// Order: travel to another region's teleport point (the teleport device). Loads the region behind the
/// "Entering <region>" screen.
#[derive(Message, Debug, Clone)]
pub struct RegionTravelRequested {
    pub region: RegionId,
    pub point: TeleportPointId,
}

/// Why a travel order was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TravelRefusal {
    /// The region catalog is invalid (see `DataError<RegionCatalog>`).
    CatalogUnavailable,
    /// Not in a region right now (menu, loading, travel already under way).
    NotInRegion,
    /// The target is the current region: use a local teleport.
    SameRegion,
    /// No such region in the catalog.
    UnknownRegion,
    /// The region exists but is not unlocked.
    RegionLocked,
    /// The region has no such teleport point.
    UnknownPoint,
    /// The point exists (or may exist) but is not unlocked.
    PointLocked,
}

impl std::fmt::Display for TravelRefusal {
    /// Short player-facing text (sentence case, no trailing period).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::CatalogUnavailable => "the region list could not be read",
            Self::NotInRegion => "travel is not possible right now",
            Self::SameRegion => "you are already in this region",
            Self::UnknownRegion => "there is no such region",
            Self::RegionLocked => "this region is still locked",
            Self::UnknownPoint => "there is no such teleport point",
            Self::PointLocked => "this teleport point is still locked",
        })
    }
}

/// Fact: a travel order was refused; nothing changed.
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct RegionTravelRefused {
    pub region: RegionId,
    pub point: TeleportPointId,
    pub reason: TravelRefusal,
}

/// Fact: a region started loading (first entry from the menu, or travel).
#[derive(Message, Debug, Clone)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
    )
)]
pub struct RegionLoadStarted {
    pub region: RegionId,
    pub point: TeleportPointId,
}

/// Fact: the player arrived in a region at `point`. `at` is the arrival transform; the scene places the
/// player there (logic does not move the player).
#[derive(Message, Debug, Clone)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
    )
)]
pub struct RegionEntered {
    pub region: RegionId,
    pub point: TeleportPointId,
    pub at: Transform,
}

/// Fact: the player left a region (travel or return to the menu); its scoped entities are gone.
#[derive(Message, Debug, Clone)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
    )
)]
pub struct RegionLeft {
    pub region: RegionId,
}

/// Fact: a region became available in the teleport device. Sent once per region.
#[derive(Message, Debug, Clone)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
    )
)]
pub struct RegionUnlocked {
    pub region: RegionId,
}

/// Order (debug/cheat): unlock a region now, ignoring its requirement. Handled only with `--features dev`.
#[derive(Message, Debug, Clone)]
#[cfg_attr(not(feature = "dev"), expect(dead_code, reason = "dev cheat: its only handler exists with --features dev"))]
pub struct RegionUnlockRequested {
    pub region: RegionId,
}

/// Fact: a teleport point became available. Sent once per point.
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct TeleportPointUnlocked {
    pub region: RegionId,
    pub point: TeleportPointId,
}

/// Order: teleport to an unlocked point of the current region (no loading).
#[derive(Message, Debug, Clone)]
pub struct LocalTeleportRequested {
    pub point: TeleportPointId,
}

/// Why a local teleport was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalTeleportRefusal {
    /// Not in a region right now.
    NotInRegion,
    /// The current region has no such point.
    UnknownPoint,
    /// The point is not unlocked yet.
    PointLocked,
}

impl std::fmt::Display for LocalTeleportRefusal {
    /// Short player-facing text (sentence case, no trailing period).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotInRegion => "you are not in a region",
            Self::UnknownPoint => "there is no such teleport point here",
            Self::PointLocked => "this teleport point is still locked",
        })
    }
}

/// Fact: a local teleport order was refused.
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct LocalTeleportRefused {
    pub point: TeleportPointId,
    pub reason: LocalTeleportRefusal,
}

/// Fact: a local teleport was accepted; the scene moves the player to `at` (logic does not move it).
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct LocalTeleportCompleted {
    pub point: TeleportPointId,
    pub at: Transform,
}

/// Fact: the world clock entered another part of the day. Sent once per crossing, in order, even when one
/// frame spans several crossings.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayPhaseChanged {
    pub phase: DayPhase,
    /// The day the crossing happened on.
    pub day: u64,
}

/// Fact: midnight passed; `day` is the new day number (day 0 is the first day of a new game).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewDayStarted {
    pub day: u64,
}

/// Fact: the weather changed kind (the blend towards `to` starts now).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeatherChanged {
    pub from: WeatherKind,
    pub to: WeatherKind,
}

/// Fact: the wind speed crossed a configured threshold. `band` 0 = below the first threshold, 1 = between
/// the first and the second, ...
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct WindChanged {
    pub band: u32,
    pub speed_mps: f32,
}
