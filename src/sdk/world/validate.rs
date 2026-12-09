//! Pure validation of the world data, returning every problem as a typed [`WorldDataError`] list
//! (empty = valid). Nothing here panics or touches the ECS.
//!
//! - [`validate_catalog`]: region ids unique, display names printable ASCII, manifest paths sane, every
//!   `RegionUnlocked` reference exists, the region unlock graph is acyclic, the start region exists and is
//!   unlocked from the start (`Always`).
//! - [`validate_manifest`]: one manifest on its own: ids unique (zones, points, sites, nodes, stations),
//!   positions inside the region bounds, numbers finite and in range, terrain section consistent with the
//!   region, zone references exist, weather odds usable, at least one teleport point.
//! - [`validate_world`]: catalog + every manifest together: each region has its manifest (same id), the entry
//!   point exists and is unlocked by default, site ids are unique in the whole world, every `SitePowered`
//!   site exists, and the full unlock graph (including "site in region B unlocks region A") is acyclic.
//! - [`validate_content_refs`]: manifest node and station kinds exist in the chemistry config.
//! - [`check_catalog_files`] / [`check_manifest_files`]: file existence under an assets root. Separate on
//!   purpose: the shipped-data tests never require a heightmap that is still being made.
//!
//! Id format is enforced by the id types themselves (`ids.rs`): a malformed id is a parse error.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::Path;

use super::catalog::{RegionCatalog, UnlockRequirement};
use super::config::ChemistryConfig;
use super::manifest::RegionManifest;

/// One problem in the world data.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[cfg_attr(
    not(any(test, feature = "dev")),
    expect(dead_code, reason = "the whole-world variants come from the dev data check and the tests")
)]
pub enum WorldDataError {
    /// The RON text does not match the schema (also: a malformed id).
    #[error("cannot parse: {0}")]
    Parse(String),
    /// The file's `version` is not the one this build reads.
    #[error("{file}: version {found}, expected {expected}")]
    Version { file: &'static str, found: u32, expected: u32 },
    /// Two entries share an id.
    #[error("duplicate {what} id {id:?}")]
    DuplicateId { what: &'static str, id: String },
    /// A reference names something that does not exist.
    #[error("{from}: unknown {what} {id:?}")]
    UnknownRef { what: &'static str, id: String, from: String },
    /// A required entry is missing.
    #[error("missing {what}")]
    Missing { what: String },
    /// A list that must not be empty is empty.
    #[error("{what} must not be empty")]
    Empty { what: &'static str },
    /// Region unlock requirements form a cycle (those regions could never unlock).
    #[error("unlock requirements form a cycle through region {region:?}")]
    UnlockCycle { region: String },
    /// The start region is not listed.
    #[error("start region {0:?} is not in the catalog")]
    StartRegionUnknown(String),
    /// The start region is not unlocked from the start.
    #[error("start region {0:?} must use `unlock: Always`")]
    StartRegionLocked(String),
    /// The catalog's entry point is not a teleport point of the region's manifest.
    #[error("region {region:?}: entry point {point:?} is not in its manifest")]
    EntryPointMissing { region: String, point: String },
    /// The entry point is not unlocked by default (travel could never arrive).
    #[error("region {region:?}: entry point {point:?} must be unlocked_by_default")]
    EntryPointLocked { region: String, point: String },
    /// A position is outside the region bounds.
    #[error("{what} {id:?} is outside the region bounds")]
    OutOfBounds { what: &'static str, id: String },
    /// A number is NaN, infinite or out of range.
    #[error("invalid number: {what}")]
    BadNumber { what: String },
    /// A text is empty or holds characters the default UI font cannot draw.
    #[error("text must be non-empty printable ASCII: {text:?}")]
    BadText { text: String },
    /// An asset path is absolute, climbs out of `assets/` or has the wrong extension.
    #[error("bad asset path {path:?}")]
    BadPath { path: String },
    /// A manifest's id differs from the catalog entry that points at it.
    #[error("manifest for {expected:?} has id {found:?}")]
    ManifestMismatch { expected: String, found: String },
    /// A catalog region has no manifest in the checked set.
    #[error("no manifest for region {0:?}")]
    ManifestMissing(String),
    /// A referenced file does not exist under the assets root.
    #[error("missing file {path:?}")]
    MissingFile { path: String },
}

/// A list of errors, displayed one per line.
#[derive(Debug, Clone, PartialEq)]
pub struct DataErrors(pub Vec<WorldDataError>);

impl fmt::Display for DataErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, error) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str("; ")?;
            }
            write!(f, "{error}")?;
        }
        Ok(())
    }
}

/// Pushes `BadNumber` unless `value` is finite and > 0.
pub fn check_positive(errors: &mut Vec<WorldDataError>, what: &str, value: f32) {
    if !(value.is_finite() && value > 0.0) {
        errors.push(WorldDataError::BadNumber { what: what.to_owned() });
    }
}

/// Pushes `BadNumber` unless `value` is finite and >= 0.
pub fn check_non_negative(errors: &mut Vec<WorldDataError>, what: &str, value: f32) {
    if !(value.is_finite() && value >= 0.0) {
        errors.push(WorldDataError::BadNumber { what: what.to_owned() });
    }
}

/// Pushes `BadNumber` unless `value` is in `[0, 1]`.
pub fn check_unit(errors: &mut Vec<WorldDataError>, what: &str, value: f32) {
    if !(0.0..=1.0).contains(&value) {
        errors.push(WorldDataError::BadNumber { what: what.to_owned() });
    }
}

/// Pushes `BadText` unless `text` is printable ASCII (and non-empty unless `allow_empty`).
pub fn check_ascii(errors: &mut Vec<WorldDataError>, text: &str, allow_empty: bool) {
    let printable = text.chars().all(|c| c.is_ascii_graphic() || c == ' ');
    if !printable || (!allow_empty && text.trim().is_empty()) {
        errors.push(WorldDataError::BadText { text: text.to_owned() });
    }
}

/// Pushes one `DuplicateId` per repeated id.
pub fn check_unique<'a>(errors: &mut Vec<WorldDataError>, what: &'static str, ids: impl Iterator<Item = &'a str>) {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            errors.push(WorldDataError::DuplicateId { what, id: id.to_owned() });
        }
    }
}

/// Pushes `BadPath` unless `path` is relative, stays inside `assets/` and ends with `extension`.
fn check_asset_path(errors: &mut Vec<WorldDataError>, path: &str, extension: &str) {
    let relative = !path.starts_with('/') && !path.contains(':') && !path.contains('\\');
    let inside = path.split('/').all(|part| !part.is_empty() && part != ".." && part != ".");
    if !(relative && inside && path.ends_with(extension)) {
        errors.push(WorldDataError::BadPath { path: path.to_owned() });
    }
}

/// Every rule of the catalog on its own (see the module doc).
pub fn validate_catalog(catalog: &RegionCatalog) -> Vec<WorldDataError> {
    let mut errors = Vec::new();
    if catalog.regions.is_empty() {
        errors.push(WorldDataError::Empty { what: "regions" });
    }
    check_unique(&mut errors, "region", catalog.regions.iter().map(|entry| entry.id.as_str()));
    for entry in &catalog.regions {
        check_ascii(&mut errors, &entry.display_name, false);
        check_asset_path(&mut errors, &entry.manifest, ".ron");
        if let UnlockRequirement::RegionUnlocked(other) = &entry.unlock
            && catalog.region(other).is_none()
        {
            errors.push(WorldDataError::UnknownRef {
                what: "region",
                id: other.to_string(),
                from: format!("unlock of {}", entry.id),
            });
        }
    }
    let arrival = catalog.arrival;
    if !(arrival.ground_clearance_m.is_finite() && (0.0..=5.0).contains(&arrival.ground_clearance_m)) {
        errors.push(WorldDataError::BadNumber { what: "arrival.ground_clearance_m (0..=5)".to_owned() });
    }
    check_positive(&mut errors, "arrival.ground_wait_secs", arrival.ground_wait_secs);
    match catalog.region(&catalog.start_region) {
        None => errors.push(WorldDataError::StartRegionUnknown(catalog.start_region.to_string())),
        Some(start) if start.unlock != UnlockRequirement::Always => {
            errors.push(WorldDataError::StartRegionLocked(start.id.to_string()));
        }
        Some(_) => {}
    }
    // Catalog-only edges: "region B unlocked" unlocks region A.
    let edges: Vec<(String, String)> = catalog
        .regions
        .iter()
        .filter_map(|entry| match &entry.unlock {
            UnlockRequirement::RegionUnlocked(other) => Some((other.to_string(), entry.id.to_string())),
            UnlockRequirement::Always | UnlockRequirement::SitePowered(_) => None,
        })
        .collect();
    errors.extend(find_cycle(catalog.regions.iter().map(|entry| entry.id.to_string()), &edges));
    errors
}

/// Kahn's algorithm: an `UnlockCycle` naming one region on a cycle, if any.
fn find_cycle(nodes: impl Iterator<Item = String>, edges: &[(String, String)]) -> Option<WorldDataError> {
    let mut in_degree: BTreeMap<String, usize> = nodes.map(|node| (node, 0)).collect();
    for (_, to) in edges {
        if let Some(degree) = in_degree.get_mut(to) {
            *degree += 1;
        }
    }
    let mut ready: Vec<String> =
        in_degree.iter().filter(|(_, degree)| **degree == 0).map(|(node, _)| node.clone()).collect();
    while let Some(done) = ready.pop() {
        for (_, to) in edges.iter().filter(|(from, _)| *from == done) {
            if let Some(degree) = in_degree.get_mut(to) {
                *degree = degree.saturating_sub(1);
                if *degree == 0 {
                    ready.push(to.clone());
                }
            }
        }
    }
    in_degree.into_iter().find(|(_, degree)| *degree > 0).map(|(region, _)| WorldDataError::UnlockCycle { region })
}

/// Every rule of one manifest on its own (see the module doc).
pub fn validate_manifest(manifest: &RegionManifest) -> Vec<WorldDataError> {
    let mut errors = Vec::new();
    check_positive(&mut errors, "size_m", manifest.size_m);
    if !(manifest.height_min_m.is_finite()
        && manifest.height_max_m.is_finite()
        && manifest.height_min_m < manifest.height_max_m)
    {
        errors.push(WorldDataError::BadNumber { what: "height_min_m < height_max_m".to_owned() });
    }

    let terrain = &manifest.terrain;
    check_asset_path(&mut errors, &terrain.heightmap, ".r16");
    if terrain.samples < 2 {
        errors.push(WorldDataError::BadNumber { what: "terrain.samples".to_owned() });
    }
    let same = |a: f32, b: f32| (a - b).abs() <= 1e-3;
    if !(same(terrain.size_m, manifest.size_m)
        && same(terrain.height_min_m, manifest.height_min_m)
        && same(terrain.height_max_m, manifest.height_max_m))
    {
        errors.push(WorldDataError::BadNumber { what: "terrain size / height range must match the region".to_owned() });
    }
    if let Some(distances) = terrain.lod_distances_m {
        let positive = distances.iter().all(|distance| distance.is_finite() && *distance > 0.0);
        let increasing = distances.array_windows().all(|[near, far]| near < far);
        if !(positive && increasing) {
            errors
                .push(WorldDataError::BadNumber { what: "terrain.lod_distances_m (positive, increasing)".to_owned() });
        }
    }

    check_unique(&mut errors, "zone", manifest.zones.iter().map(|zone| zone.id.as_str()));
    check_unique(&mut errors, "teleport point", manifest.teleport_points.iter().map(|point| point.id.as_str()));
    check_unique(&mut errors, "site", manifest.energy_sites.iter().map(|site| site.id.as_str()));
    check_unique(&mut errors, "node", manifest.resource_nodes.iter().map(|node| node.id.as_str()));
    check_unique(&mut errors, "station", manifest.stations.iter().map(|station| station.id.as_str()));
    if manifest.teleport_points.is_empty() {
        errors.push(WorldDataError::Empty { what: "teleport_points" });
    }

    let half = manifest.half_size();
    for zone in &manifest.zones {
        check_ascii(&mut errors, &zone.display_name, false);
        let [cx, cz] = zone.center;
        let [hx, hz] = zone.half_extents;
        check_positive(&mut errors, &format!("zone {} half_extents", zone.id), hx.min(hz));
        if !(cx.abs() + hx <= half + 1e-3 && cz.abs() + hz <= half + 1e-3) {
            errors.push(WorldDataError::OutOfBounds { what: "zone", id: zone.id.to_string() });
        }
    }
    for point in &manifest.teleport_points {
        check_ascii(&mut errors, &point.display_name, false);
        if !manifest.contains(point.position) {
            errors.push(WorldDataError::OutOfBounds { what: "teleport point", id: point.id.to_string() });
        }
        if !point.yaw_deg.is_finite() {
            errors.push(WorldDataError::BadNumber { what: format!("teleport point {} yaw_deg", point.id) });
        }
        if let Some(zone) = &point.zone
            && !manifest.zones.iter().any(|spec| spec.id == *zone)
        {
            errors.push(WorldDataError::UnknownRef {
                what: "zone",
                id: zone.to_string(),
                from: format!("teleport point {}", point.id),
            });
        }
    }
    for site in &manifest.energy_sites {
        check_ascii(&mut errors, &site.display_name, false);
        if !manifest.contains(site.position) {
            errors.push(WorldDataError::OutOfBounds { what: "site", id: site.id.to_string() });
        }
    }
    for node in &manifest.resource_nodes {
        if !manifest.contains(node.position) {
            errors.push(WorldDataError::OutOfBounds { what: "node", id: node.id.to_string() });
        }
    }
    for station in &manifest.stations {
        if !manifest.contains(station.position) {
            errors.push(WorldDataError::OutOfBounds { what: "station", id: station.id.to_string() });
        }
    }

    check_unique(&mut errors, "weather kind", manifest.weather.odds.iter().map(|(kind, _)| weather_name(*kind)));
    for (kind, weight) in &manifest.weather.odds {
        if !(weight.is_finite() && *weight >= 0.0) {
            errors.push(WorldDataError::BadNumber { what: format!("weather odds {kind:?}") });
        }
    }
    let total: f32 = manifest.weather.odds.iter().map(|(_, weight)| weight.max(0.0)).sum();
    if !(total.is_finite() && total > 0.0) {
        errors.push(WorldDataError::BadNumber { what: "weather odds must sum to more than 0".to_owned() });
    }
    if !manifest.weather.prevailing_wind_from_deg.is_finite() {
        errors.push(WorldDataError::BadNumber { what: "weather.prevailing_wind_from_deg".to_owned() });
    }
    if !(-90.0..=90.0).contains(&manifest.sky.latitude_deg) {
        errors.push(WorldDataError::BadNumber { what: "sky.latitude_deg".to_owned() });
    }
    for path in [&manifest.ambience.day, &manifest.ambience.night, &manifest.ambience.rain].into_iter().flatten() {
        check_asset_path(&mut errors, path, ".ogg");
    }
    errors
}

/// Static names of the weather kinds (for `check_unique`).
fn weather_name(kind: super::kinds::WeatherKind) -> &'static str {
    use super::kinds::WeatherKind;
    match kind {
        WeatherKind::Clear => "Clear",
        WeatherKind::Cloudy => "Cloudy",
        WeatherKind::Overcast => "Overcast",
        WeatherKind::LightRain => "LightRain",
        WeatherKind::Storm => "Storm",
        WeatherKind::Fog => "Fog",
        WeatherKind::Windy => "Windy",
    }
}

/// The catalog against every manifest (see the module doc).
#[cfg_attr(
    not(any(test, feature = "dev")),
    expect(dead_code, reason = "run by the dev data check and the shipped-data tests")
)]
pub fn validate_world(catalog: &RegionCatalog, manifests: &[&RegionManifest]) -> Vec<WorldDataError> {
    let mut errors = Vec::new();
    let by_id: HashMap<&str, &RegionManifest> =
        manifests.iter().map(|manifest| (manifest.id.as_str(), *manifest)).collect();

    let mut site_region: HashMap<&str, &str> = HashMap::new();
    for manifest in manifests {
        for site in &manifest.energy_sites {
            if site_region.insert(site.id.as_str(), manifest.id.as_str()).is_some() {
                errors.push(WorldDataError::DuplicateId { what: "site (world)", id: site.id.to_string() });
            }
        }
    }

    let mut edges = Vec::new();
    for entry in &catalog.regions {
        let Some(manifest) = by_id.get(entry.id.as_str()) else {
            errors.push(WorldDataError::ManifestMissing(entry.id.to_string()));
            continue;
        };
        match manifest.point(&entry.entry_point) {
            None => errors.push(WorldDataError::EntryPointMissing {
                region: entry.id.to_string(),
                point: entry.entry_point.to_string(),
            }),
            Some(point) if !point.unlocked_by_default => errors.push(WorldDataError::EntryPointLocked {
                region: entry.id.to_string(),
                point: entry.entry_point.to_string(),
            }),
            Some(_) => {}
        }
        match &entry.unlock {
            UnlockRequirement::Always => {}
            UnlockRequirement::RegionUnlocked(other) => edges.push((other.to_string(), entry.id.to_string())),
            UnlockRequirement::SitePowered(site) => match site_region.get(site.as_str()) {
                Some(region) => edges.push(((*region).to_owned(), entry.id.to_string())),
                None => errors.push(WorldDataError::UnknownRef {
                    what: "site",
                    id: site.to_string(),
                    from: format!("unlock of {}", entry.id),
                }),
            },
        }
    }
    errors.extend(find_cycle(catalog.regions.iter().map(|entry| entry.id.to_string()), &edges));
    errors
}

/// Manifest node and station kinds against the chemistry config.
pub fn validate_content_refs(manifest: &RegionManifest, chemistry: &ChemistryConfig) -> Vec<WorldDataError> {
    let mut errors = Vec::new();
    for node in &manifest.resource_nodes {
        if chemistry.node_kind(&node.kind).is_none() {
            errors.push(WorldDataError::UnknownRef {
                what: "node kind",
                id: node.kind.to_string(),
                from: format!("node {}", node.id),
            });
        }
    }
    for station in &manifest.stations {
        if chemistry.station_kind(&station.kind).is_none() {
            errors.push(WorldDataError::UnknownRef {
                what: "station kind",
                id: station.kind.to_string(),
                from: format!("station {}", station.id),
            });
        }
    }
    errors
}

/// `MissingFile` for every catalog manifest that does not exist under `assets_root`.
#[cfg_attr(not(any(test, feature = "dev")), expect(dead_code, reason = "run by the dev data check and the tests"))]
pub fn check_catalog_files(catalog: &RegionCatalog, assets_root: &Path) -> Vec<WorldDataError> {
    missing_files(assets_root, catalog.regions.iter().map(|entry| entry.manifest.as_str()))
}

/// `MissingFile` for the manifest's terrain heightmap and ambience files that do not exist under `assets_root`.
#[cfg_attr(not(any(test, feature = "dev")), expect(dead_code, reason = "run by the dev data check and the tests"))]
pub fn check_manifest_files(manifest: &RegionManifest, assets_root: &Path) -> Vec<WorldDataError> {
    let ambience = [&manifest.ambience.day, &manifest.ambience.night, &manifest.ambience.rain];
    missing_files(
        assets_root,
        std::iter::once(manifest.terrain.heightmap.as_str()).chain(ambience.into_iter().flatten().map(String::as_str)),
    )
}

#[cfg_attr(not(any(test, feature = "dev")), expect(dead_code, reason = "run by the dev data check and the tests"))]
fn missing_files<'a>(assets_root: &Path, paths: impl Iterator<Item = &'a str>) -> Vec<WorldDataError> {
    paths
        .filter(|path| !assets_root.join(path).is_file())
        .map(|path| WorldDataError::MissingFile { path: path.to_owned() })
        .collect()
}
