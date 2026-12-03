//! Energy sites: repair, power on, refuel, output.
//!
//! Orders (one handler each, all `logic::energy::sites::handle_site_requests`):
//! `SiteRepairRequested`, `SitePowerOnRequested`, `SiteRefuelRequested`.
//! Facts: everything else. The live output is the `SiteOutput` component (per frame); `SiteOutputChanged`
//! is only sent when the output moves to another reporting band.

use bevy::prelude::*;

pub use crate::sdk::world::{SiteId, SiteState};

/// Order: deliver one repair step to a site of the loaded region (consumes the step's items).
#[derive(Message, Debug, Clone)]
pub struct SiteRepairRequested {
    pub site: SiteId,
}

/// Order: switch a repaired site on.
#[derive(Message, Debug, Clone)]
pub struct SitePowerOnRequested {
    pub site: SiteId,
}

/// Order: move every accepted fuel item from the inventory into a biomass site (up to its capacity).
#[derive(Message, Debug, Clone)]
pub struct SiteRefuelRequested {
    pub site: SiteId,
}

/// Why a site order was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteRefusal {
    /// No such site in the loaded region.
    UnknownSite,
    /// The site kind has no tuning (invalid `energy_sites.ron`).
    NoTuning,
    /// The order does not fit the site's state (e.g. power on while broken).
    WrongState(SiteState),
    /// The inventory lacks this step's repair items (nothing was consumed).
    MissingItems,
    /// Refuel on a site that burns no fuel.
    NoFuel,
    /// Refuel with a full stock, or without any accepted item in the inventory.
    NothingToRefuel,
}

/// Fact: a site order was refused; nothing changed.
#[derive(Message, Debug, Clone)]
pub struct SiteRequestRefused {
    pub site: SiteId,
    pub reason: SiteRefusal,
}

/// Fact: a repair step was delivered.
#[derive(Message, Debug, Clone)]
pub struct SiteRepairProgressed {
    pub site: SiteId,
    /// 0..=1.
    pub progress: f32,
    pub steps_done: u32,
    pub steps_total: u32,
}

/// Fact: a site's state changed.
#[derive(Message, Debug, Clone)]
pub struct EnergySiteStateChanged {
    pub site: SiteId,
    pub from: SiteState,
    pub to: SiteState,
}

/// Fact: a site was powered on. Drives region unlocks.
#[derive(Message, Debug, Clone)]
pub struct SitePoweredOn {
    pub site: SiteId,
}

/// Fact: a site's output moved to another reporting band (`energy_sites.ron`, `report`).
#[derive(Message, Debug, Clone)]
pub struct SiteOutputChanged {
    pub site: SiteId,
    pub output_kw: f32,
    /// 0 = no output, 1..=bands = the slice of rated output it is in.
    pub band: u32,
}
