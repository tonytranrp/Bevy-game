//! `WorldSaveV1`: the persistent state of the open world, as a versioned DTO with stable ids only (never
//! `Entity`, never enum discriminants: enums serialize by variant name).
//!
//! Stored inside a game save (`game.rs`, the envelope carries the versions). The standalone world file
//! `(version: 1, world: ( ... ))` (`encode` / `decode`, test builds) reads the version first, decodes that
//! version's DTO and validates it ([`validate`]); a future version fails safely. Conversion to and from the live resources is in
//! `logic/world/persist.rs` (the live types belong to `logic`).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::sdk::world::{
    EnergySiteKind, ItemId, NodeId, RecipeId, RegionId, SiteId, SiteState, StationId, TeleportPointId, WeatherKind,
};

/// The newest world save version this build writes.
pub const WORLD_SAVE_VERSION: u32 = 1;

/// Largest saved game time (seconds, about 31 700 years): far beyond any real game, small enough that adding a
/// frame or a weather duration still changes the number (f64 keeps ~0.1 ms there).
pub const MAX_ELAPSED_SECS: f64 = 1e12;
/// Largest saved day count (keeps every day sum far from `u64::MAX`).
pub const MAX_DAY: u64 = 1_000_000_000;
/// Farthest a saved weather end may lie from the saved game time, either way (seconds, about 115 days; every
/// weather lasts much less, and a save is taken after the weather caught up).
pub const MAX_WEATHER_SPAN_SECS: f64 = 1e7;

/// Version 1 of the world save.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldSaveV1 {
    /// Where the player is (`None` = in no region, e.g. saved from the menu).
    pub current: Option<RegionVisitV1>,
    /// Unlocked regions, sorted.
    pub unlocked_regions: Vec<RegionId>,
    /// Unlocked teleport points per region, sorted.
    pub unlocked_points: Vec<RegionPointsV1>,
    /// Sites that were powered on at least once (unlock facts), sorted.
    pub powered_sites: Vec<SiteId>,
    /// Every site whose state differs from a new game, sorted by id.
    pub sites: Vec<SiteV1>,
    pub clock: ClockV1,
    pub weather: WeatherV1,
    /// Items with a non-zero count, sorted by id.
    pub inventory: Vec<ItemStackV1>,
    /// Depleted resource nodes and when they respawn.
    pub depleted_nodes: Vec<DepletedNodeV1>,
    /// Running refining jobs.
    pub refine_jobs: Vec<RefineJobV1>,
}

/// A region and the teleport point the player was at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionVisitV1 {
    pub region: RegionId,
    pub point: TeleportPointId,
}

/// Unlocked teleport points of one region.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionPointsV1 {
    pub region: RegionId,
    pub points: Vec<TeleportPointId>,
}

/// One energy site's progress.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiteV1 {
    pub site: SiteId,
    pub kind: EnergySiteKind,
    pub state: SiteState,
    /// Repair steps delivered.
    pub repair_steps: u32,
    /// Hydro reservoir level (0..=1), if the site has one.
    pub reservoir_level: Option<f32>,
    /// Biomass fuel stock, if the site has one.
    pub fuel: Option<f32>,
}

/// The world clock.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ClockV1 {
    /// Whole days since the new game.
    pub day: u64,
    /// Fraction of the current day (0..1).
    pub fraction: f64,
    /// Game seconds since the new game (respawn and weather times count on it).
    pub elapsed_secs: f64,
}

/// The weather machine (its random draws are counter-based: seed + rolls reproduce the future).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WeatherV1 {
    pub seed: u64,
    pub rolls: u64,
    pub current: WeatherKind,
    /// Clock `elapsed_secs` at which the current weather ends.
    pub ends_at_secs: f64,
    /// Surface wetness 0..=1.
    pub wetness: f32,
}

/// One inventory stack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemStackV1 {
    pub item: ItemId,
    pub count: u32,
}

/// A depleted node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DepletedNodeV1 {
    pub region: RegionId,
    pub node: NodeId,
    /// Clock `elapsed_secs` at which it is full again.
    pub respawn_at_secs: f64,
}

/// A running refining job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefineJobV1 {
    pub region: RegionId,
    pub station: StationId,
    pub recipe: RecipeId,
    /// Game seconds left.
    pub remaining_secs: f32,
}

/// The file: the version first, then that version's payload.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct WorldSaveFileV1 {
    version: u32,
    world: WorldSaveV1,
}

/// Only the version, read before the payload.
#[cfg(test)]
#[derive(Debug, Deserialize)]
struct SaveHeader {
    version: u32,
}

/// Why a world save cannot be used.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SaveError {
    /// The text is not a world save of the declared version.
    #[error("cannot parse world save: {0}")]
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "only the standalone world file (tests) is parsed here; game saves go through sdk/save/dto/game.rs"
        )
    )]
    Parse(String),
    /// Written by a newer build (or garbage): never guessed at.
    #[error("world save version {0} is not supported (newest: {WORLD_SAVE_VERSION})")]
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "only the standalone world file (tests) is versioned here; game saves use the envelope"
        )
    )]
    UnsupportedVersion(u32),
    /// The same id appears twice in a list that must be unique.
    #[error("duplicate {what} {id:?} in world save")]
    Duplicate { what: &'static str, id: String },
    /// A number is NaN, infinite or out of range.
    #[error("invalid number in world save: {0}")]
    BadNumber(String),
}

/// Encodes the current version as RON (the standalone world file: tests and tools; the game writes `GameSaveV1`).
#[cfg(test)]
pub fn encode(save: &WorldSaveV1) -> Result<String, SaveError> {
    let file = WorldSaveFileV1 { version: WORLD_SAVE_VERSION, world: save.clone() };
    ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default())
        .map_err(|error| SaveError::Parse(error.to_string()))
}

/// Decodes any supported version, migrates it to the current one and validates it (standalone world file).
#[cfg(test)]
pub fn decode(text: &str) -> Result<WorldSaveV1, SaveError> {
    let header: SaveHeader = ron::from_str(text).map_err(|error| SaveError::Parse(error.to_string()))?;
    let current = match header.version {
        1 => {
            let file: WorldSaveFileV1 = ron::from_str(text).map_err(|error| SaveError::Parse(error.to_string()))?;
            file.world
        }
        other => return Err(SaveError::UnsupportedVersion(other)),
    };
    let errors = validate(&current);
    match errors.into_iter().next() {
        Some(error) => Err(error),
        None => Ok(current),
    }
}

/// Every rule of a decoded save: unique ids per list, finite numbers in range.
pub fn validate(save: &WorldSaveV1) -> Vec<SaveError> {
    let mut errors = Vec::new();
    let mut unique = |what: &'static str, ids: Vec<String>| {
        let mut seen = HashSet::new();
        for id in ids {
            if !seen.insert(id.clone()) {
                errors.push(SaveError::Duplicate { what, id });
            }
        }
    };
    unique("region", save.unlocked_regions.iter().map(ToString::to_string).collect());
    unique("point region", save.unlocked_points.iter().map(|entry| entry.region.to_string()).collect());
    for entry in &save.unlocked_points {
        unique("point", entry.points.iter().map(|point| format!("{}/{point}", entry.region)).collect());
    }
    unique("powered site", save.powered_sites.iter().map(ToString::to_string).collect());
    unique("site", save.sites.iter().map(|site| site.site.to_string()).collect());
    unique("item", save.inventory.iter().map(|stack| stack.item.to_string()).collect());
    unique("node", save.depleted_nodes.iter().map(|node| format!("{}/{}", node.region, node.node)).collect());
    unique("station", save.refine_jobs.iter().map(|job| format!("{}/{}", job.region, job.station)).collect());

    let clock = &save.clock;
    if !((0.0..1.0).contains(&clock.fraction)
        && (0.0..=MAX_ELAPSED_SECS).contains(&clock.elapsed_secs)
        && clock.day <= MAX_DAY)
    {
        errors.push(SaveError::BadNumber("clock".to_owned()));
    }
    let weather = &save.weather;
    let span = (clock.elapsed_secs - MAX_WEATHER_SPAN_SECS)..=(clock.elapsed_secs + MAX_WEATHER_SPAN_SECS);
    if !(span.contains(&weather.ends_at_secs) && (0.0..=1.0).contains(&weather.wetness)) {
        errors.push(SaveError::BadNumber("weather".to_owned()));
    }
    for site in &save.sites {
        let level_ok = site.reservoir_level.is_none_or(|level| (0.0..=1.0).contains(&level));
        let fuel_ok = site.fuel.is_none_or(|fuel| fuel.is_finite() && fuel >= 0.0);
        if !(level_ok && fuel_ok) {
            errors.push(SaveError::BadNumber(format!("site {}", site.site)));
        }
    }
    for node in &save.depleted_nodes {
        if !node.respawn_at_secs.is_finite() {
            errors.push(SaveError::BadNumber(format!("node {}", node.node)));
        }
    }
    for job in &save.refine_jobs {
        if !(job.remaining_secs.is_finite() && job.remaining_secs >= 0.0) {
            errors.push(SaveError::BadNumber(format!("job at {}", job.station)));
        }
    }
    errors
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn id<T: TryFrom<String>>(text: &str) -> T
    where
        T::Error: std::fmt::Debug,
    {
        T::try_from(text.to_owned()).expect("valid id")
    }

    /// A save touching every field (also used by `logic/world/persist.rs` tests).
    pub(crate) fn sample() -> WorldSaveV1 {
        WorldSaveV1 {
            current: Some(RegionVisitV1 { region: id("verdant_valley"), point: id("home_base") }),
            unlocked_regions: vec![id("test_region"), id("verdant_valley")],
            unlocked_points: vec![RegionPointsV1 {
                region: id("verdant_valley"),
                points: vec![id("home_base"), id("valley_mouth")],
            }],
            powered_sites: vec![id("verdant_dam")],
            sites: vec![SiteV1 {
                site: id("verdant_dam"),
                kind: EnergySiteKind::Hydro,
                state: SiteState::Powered,
                repair_steps: 4,
                reservoir_level: Some(0.4),
                fuel: None,
            }],
            clock: ClockV1 { day: 3, fraction: 0.25, elapsed_secs: 7800.0 },
            weather: WeatherV1 {
                seed: 9,
                rolls: 5,
                current: WeatherKind::LightRain,
                ends_at_secs: 8000.0,
                wetness: 0.3,
            },
            inventory: vec![ItemStackV1 { item: id("quartz"), count: 7 }],
            depleted_nodes: vec![DepletedNodeV1 {
                region: id("verdant_valley"),
                node: id("meadow_quartz_01"),
                respawn_at_secs: 8400.0,
            }],
            refine_jobs: vec![RefineJobV1 {
                region: id("verdant_valley"),
                station: id("base_kiln"),
                recipe: id("calcination"),
                remaining_secs: 12.0,
            }],
        }
    }

    #[test]
    fn encode_decode_round_trip() {
        let save = sample();
        let text = encode(&save).expect("encode");
        assert!(text.contains("version: 1"), "{text}");
        assert!(text.contains("LightRain") && text.contains("\"verdant_dam\""), "variant names and ids, never numbers");
        assert_eq!(decode(&text), Ok(save));
    }

    #[test]
    fn decode_rejects_future_garbage_and_bad_data() {
        let text = encode(&sample()).expect("encode");
        assert_eq!(decode(&text.replacen("version: 1", "version: 2", 1)), Err(SaveError::UnsupportedVersion(2)));
        assert!(matches!(decode("not a save"), Err(SaveError::Parse(_))));
        assert!(
            matches!(decode(&text.replacen("\"quartz\"", "\"Quartz!\"", 1)), Err(SaveError::Parse(_))),
            "malformed id"
        );

        let mut duplicate = sample();
        duplicate.unlocked_regions.push(id("test_region"));
        assert!(matches!(validate(&duplicate)[0], SaveError::Duplicate { what: "region", .. }));
        let mut clock = sample();
        clock.clock.fraction = 1.0;
        assert_eq!(validate(&clock), vec![SaveError::BadNumber("clock".to_owned())]);
        let mut level = sample();
        level.sites[0].reservoir_level = Some(2.0);
        assert!(matches!(validate(&level)[0], SaveError::BadNumber(_)));
        let mut job = sample();
        job.refine_jobs[0].remaining_secs = f32::NAN;
        assert!(matches!(validate(&job)[0], SaveError::BadNumber(_)));
    }

    /// F7: times that would hang the weather loop or overflow the day counters are refused.
    #[test]
    fn absurd_times_are_refused() {
        let clock = |change: fn(&mut WorldSaveV1)| {
            let mut save = sample();
            change(&mut save);
            validate(&save)
        };
        let bad_clock = vec![SaveError::BadNumber("clock".to_owned())];
        let bad_weather = vec![SaveError::BadNumber("weather".to_owned())];
        assert_eq!(clock(|save| save.clock.day = u64::MAX), bad_clock);
        assert_eq!(clock(|save| save.clock.day = MAX_DAY + 1), bad_clock);
        assert_eq!(clock(|save| save.clock.elapsed_secs = 1e300), [bad_clock.clone(), bad_weather.clone()].concat());
        assert_eq!(clock(|save| save.clock.elapsed_secs = f64::INFINITY).first(), bad_clock.first());
        assert_eq!(clock(|save| save.weather.ends_at_secs = -1e300), bad_weather);
        assert_eq!(clock(|save| save.weather.ends_at_secs = 1e300), bad_weather);
        assert_eq!(clock(|save| save.weather.ends_at_secs = f64::NAN), bad_weather);
        assert!(clock(|save| save.clock.day = MAX_DAY).is_empty());
        assert!(clock(|save| save.weather.ends_at_secs = save.clock.elapsed_secs + 3600.0).is_empty());
    }
}
