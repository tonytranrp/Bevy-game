//! Small enums shared by the world data files, the event types, the save DTO and the rules.
//! Their variant names appear in RON files and saves: never rename one that shipped.

use serde::{Deserialize, Serialize};

/// The four parts of a day (thresholds in `assets/config/world_clock.ron`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DayPhase {
    Dawn,
    Day,
    Dusk,
    Night,
}

/// Weather states (`assets/config/weather.ron`, odds per region in each region manifest).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WeatherKind {
    Clear,
    Cloudy,
    Overcast,
    LightRain,
    Storm,
    Fog,
    Windy,
}

impl WeatherKind {
    /// Every weather state.
    pub const ALL: [Self; 7] = [
        Self::Clear,
        Self::Cloudy,
        Self::Overcast,
        Self::LightRain,
        Self::Storm,
        Self::Fog,
        Self::Windy,
    ];
}

/// The kind of an energy site: picks its output model (`assets/config/energy_sites.ron`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EnergySiteKind {
    /// Output follows the reservoir level, which rain refills.
    Hydro,
    /// Output follows wind speed (cut-in, rated, cut-out).
    Wind,
    /// Output follows sun elevation and cloud cover (zero at night).
    Solar,
    /// Steady base load.
    Geothermal,
    /// Output follows the tide cycle (from the world clock).
    Tidal,
    /// Output while the fuel stock lasts.
    Biomass,
}

impl EnergySiteKind {
    /// Every site kind.
    pub const ALL: [Self; 6] = [Self::Hydro, Self::Wind, Self::Solar, Self::Geothermal, Self::Tidal, Self::Biomass];
}

/// Life cycle of an energy site: `Broken -> Repairing -> Repaired -> Powered`.
///
/// There is no `Faulted` state: the design names no fault cause yet (storms cut wind turbines out, which is
/// output, not damage). Add it with its cause when one is designed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SiteState {
    /// Not working; repair has not started.
    Broken,
    /// At least one repair step was delivered.
    Repairing,
    /// Every repair step delivered; waits for a power-on order.
    Repaired,
    /// Producing power (output follows the site's model).
    Powered,
}

impl std::fmt::Display for SiteState {
    /// Lower-case words for player-facing text ("the site is broken").
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Broken => "broken",
            Self::Repairing => "being repaired",
            Self::Repaired => "repaired",
            Self::Powered => "powered",
        })
    }
}
