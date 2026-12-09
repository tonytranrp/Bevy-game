//! World data tests: every shipped file parses and validates (file existence excepted for terrain), and
//! every validator rule fails on bad data.

use std::path::PathBuf;

use super::catalog::{RegionCatalog, UnlockRequirement};
use super::config::{ChemistryConfig, EnergyConfig};
use super::ids::{NodeKindId, RegionId, SiteId, StationKindId, TeleportPointId, ZoneId};
use super::kinds::WeatherKind;
use super::manifest::RegionManifest;
use super::validate::{
    WorldDataError, check_catalog_files, check_manifest_files, validate_catalog, validate_content_refs,
    validate_manifest, validate_world,
};
use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::assets::loaders::region_manifest::parse_manifest;
use crate::utils::testing::assert_exact_eq;

fn assets_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets")
}

fn catalog() -> RegionCatalog {
    RegionCatalog::embedded().expect("shipped regions.ron is valid")
}

/// A shipped manifest, read from disk and validated like the loader does.
fn manifest(path: &str) -> RegionManifest {
    let text = std::fs::read_to_string(assets_root().join(path)).expect("manifest file");
    parse_manifest(&text).unwrap_or_else(|errors| panic!("{path}: {errors}"))
}

fn test_region() -> RegionManifest {
    manifest("Regions/TestRegion/region.ron")
}

fn has(errors: &[WorldDataError], wanted: impl Fn(&WorldDataError) -> bool) -> bool {
    errors.iter().any(wanted)
}

fn id<T: TryFrom<String>>(text: &str) -> T
where
    T::Error: std::fmt::Debug,
{
    T::try_from(text.to_owned()).expect("valid id")
}

#[test]
fn shipped_world_data_is_valid_together() {
    let catalog = catalog();
    let chemistry = ChemistryConfig::embedded().expect("recipes.ron");
    let manifests: Vec<RegionManifest> = catalog.regions.iter().map(|entry| manifest(&entry.manifest)).collect();
    for (entry, manifest) in catalog.regions.iter().zip(&manifests) {
        assert_eq!(entry.id, manifest.id, "{} points at the wrong manifest", entry.manifest);
        let refs = validate_content_refs(manifest, &chemistry);
        assert!(refs.is_empty(), "{}: {refs:?}", manifest.id);
    }
    let all: Vec<&RegionManifest> = manifests.iter().collect();
    let world = validate_world(&catalog, &all);
    assert!(world.is_empty(), "{world:?}");
    assert!(check_catalog_files(&catalog, &assets_root()).is_empty(), "every catalog manifest exists");
    assert!(EnergyConfig::embedded().expect("energy").check_items(&chemistry).is_empty());

    let valley = manifests.iter().find(|manifest| manifest.id.as_str() == "verdant_valley").expect("valley");
    assert_exact_eq!(valley.size_m, 1536.0);
    assert_eq!(valley.energy_sites.len(), 1);
    assert_eq!(valley.teleport_points.len(), 4);
    assert_eq!(catalog.start_region.as_str(), "verdant_valley");

    let test = test_region();
    assert_eq!(test.terrain.heightmap, "Regions/TestRegion/terrain/heightmap.r16");
    assert_eq!((test.terrain.samples, test.terrain.size_m, test.terrain.height_max_m), (1537, 1536.0, 450.0));
    assert!(test.energy_sites.iter().any(|site| site.kind == super::kinds::EnergySiteKind::Hydro));
    assert!(test.teleport_points.len() >= 3 && !test.resource_nodes.is_empty());
}

#[test]
fn catalog_rules() {
    let good = catalog();
    assert!(validate_catalog(&good).is_empty());

    let mut empty = good.clone();
    empty.regions.clear();
    assert!(has(&validate_catalog(&empty), |e| matches!(e, WorldDataError::Empty { .. })));

    for (clearance, wait) in [(-0.1, 20.0), (5.5, 20.0), (f32::NAN, 20.0), (0.05, 0.0), (0.05, f32::INFINITY)] {
        let mut arrival = good.clone();
        arrival.arrival.ground_clearance_m = clearance;
        arrival.arrival.ground_wait_secs = wait;
        assert!(
            has(&validate_catalog(&arrival), |e| matches!(e, WorldDataError::BadNumber { .. })),
            "{clearance} {wait}"
        );
    }

    let mut duplicate = good.clone();
    duplicate.regions.push(duplicate.regions[0].clone());
    assert!(has(&validate_catalog(&duplicate), |e| matches!(e, WorldDataError::DuplicateId { what: "region", .. })));

    let mut unknown_start = good.clone();
    unknown_start.start_region = id("atlantis");
    assert!(has(&validate_catalog(&unknown_start), |e| matches!(e, WorldDataError::StartRegionUnknown(_))));

    let mut locked_start = good.clone();
    locked_start.regions[0].unlock = UnlockRequirement::SitePowered(id("verdant_dam"));
    assert!(has(&validate_catalog(&locked_start), |e| matches!(e, WorldDataError::StartRegionLocked(_))));

    let mut unknown_ref = good.clone();
    unknown_ref.regions[1].unlock = UnlockRequirement::RegionUnlocked(id("atlantis"));
    assert!(has(&validate_catalog(&unknown_ref), |e| matches!(e, WorldDataError::UnknownRef { what: "region", .. })));

    let mut cycle = good.clone();
    let mut third = cycle.regions[1].clone();
    third.id = id("third_region");
    third.unlock = UnlockRequirement::RegionUnlocked(id("test_region"));
    cycle.regions[1].unlock = UnlockRequirement::RegionUnlocked(id("third_region"));
    cycle.regions.push(third);
    assert!(has(&validate_catalog(&cycle), |e| matches!(e, WorldDataError::UnlockCycle { .. })));

    let mut text = good.clone();
    text.regions[0].display_name = "Vallée".to_owned();
    assert!(has(&validate_catalog(&text), |e| matches!(e, WorldDataError::BadText { .. })));

    let mut path = good;
    path.regions[0].manifest = "../outside/region.ron".to_owned();
    assert!(has(&validate_catalog(&path), |e| matches!(e, WorldDataError::BadPath { .. })));

    assert!(
        matches!(RegionCatalog::parse("(version: 1, start_region: \"Bad Id\", regions: [])"), Err(errors) if matches!(errors.0[0], WorldDataError::Parse(_)))
    );
}

#[test]
fn manifest_rules() {
    let good = test_region();
    assert!(validate_manifest(&good).is_empty());

    let mut duplicates = good.clone();
    duplicates.teleport_points.push(duplicates.teleport_points[0].clone());
    duplicates.resource_nodes.push(duplicates.resource_nodes[0].clone());
    let errors = validate_manifest(&duplicates);
    assert!(has(&errors, |e| matches!(e, WorldDataError::DuplicateId { what: "teleport point", .. })));
    assert!(has(&errors, |e| matches!(e, WorldDataError::DuplicateId { what: "node", .. })));

    let mut outside = good.clone();
    outside.teleport_points[1].position = [good.size_m, 10.0, 0.0];
    outside.energy_sites[0].position[1] = good.height_max_m + 1.0;
    let errors = validate_manifest(&outside);
    assert!(has(&errors, |e| matches!(e, WorldDataError::OutOfBounds { what: "teleport point", .. })));
    assert!(has(&errors, |e| matches!(e, WorldDataError::OutOfBounds { what: "site", .. })));

    let mut zone_out = good.clone();
    zone_out.zones[0].center = [700.0, 0.0];
    assert!(has(&validate_manifest(&zone_out), |e| matches!(e, WorldDataError::OutOfBounds { what: "zone", .. })));

    let mut unknown_zone = good.clone();
    unknown_zone.teleport_points[0].zone = Some(id::<ZoneId>("nowhere"));
    assert!(has(&validate_manifest(&unknown_zone), |e| matches!(e, WorldDataError::UnknownRef { what: "zone", .. })));

    let mut terrain = good.clone();
    terrain.terrain.size_m = 1024.0;
    assert!(has(&validate_manifest(&terrain), |e| matches!(e, WorldDataError::BadNumber { .. })));

    assert!(good.terrain.collider && good.terrain.lod_distances_m.is_none(), "terrain option defaults");
    let mut lods = good.clone();
    lods.terrain.lod_distances_m = Some([200.0, 400.0, 800.0]);
    assert!(validate_manifest(&lods).is_empty());
    for bad in [[400.0, 200.0, 800.0], [0.0, 400.0, 800.0], [200.0, 400.0, f32::NAN], [200.0, 200.0, 800.0]] {
        lods.terrain.lod_distances_m = Some(bad);
        assert!(has(&validate_manifest(&lods), |e| matches!(e, WorldDataError::BadNumber { .. })), "{bad:?}");
    }

    let mut heights = good.clone();
    heights.height_min_m = heights.height_max_m;
    assert!(has(&validate_manifest(&heights), |e| matches!(e, WorldDataError::BadNumber { .. })));

    let mut odds = good.clone();
    odds.weather.odds = vec![(WeatherKind::Clear, 0.0)];
    assert!(has(&validate_manifest(&odds), |e| matches!(e, WorldDataError::BadNumber { .. })));
    odds.weather.odds = vec![(WeatherKind::Clear, 1.0), (WeatherKind::Clear, 1.0)];
    assert!(has(&validate_manifest(&odds), |e| matches!(e, WorldDataError::DuplicateId { what: "weather kind", .. })));

    let mut latitude = good.clone();
    latitude.sky.latitude_deg = 91.0;
    assert!(has(&validate_manifest(&latitude), |e| matches!(e, WorldDataError::BadNumber { .. })));

    let mut no_points = good.clone();
    no_points.teleport_points.clear();
    assert!(has(&validate_manifest(&no_points), |e| matches!(e, WorldDataError::Empty { .. })));

    let mut heightmap = good;
    heightmap.terrain.heightmap = "C:/terrain.r16".to_owned();
    assert!(has(&validate_manifest(&heightmap), |e| matches!(e, WorldDataError::BadPath { .. })));

    let text = std::fs::read_to_string(assets_root().join("Regions/TestRegion/region.ron")).expect("file");
    let wrong_version = text.replacen("version: 1", "version: 9", 1);
    assert!(
        parse_manifest(&wrong_version)
            .is_err_and(|errors| matches!(errors.0[0], WorldDataError::Version { found: 9, .. }))
    );
}

#[test]
fn world_rules() {
    let catalog = catalog();
    let valley = manifest("Regions/VerdantValley/region.ron");
    let test = test_region();
    assert!(validate_world(&catalog, &[&valley, &test]).is_empty());

    assert!(has(&validate_world(&catalog, &[&valley]), |e| matches!(e, WorldDataError::ManifestMissing(_))));

    let mut missing_entry = catalog.clone();
    missing_entry.regions[1].entry_point = id::<TeleportPointId>("nowhere");
    assert!(has(&validate_world(&missing_entry, &[&valley, &test]), |e| matches!(
        e,
        WorldDataError::EntryPointMissing { .. }
    )));

    let mut locked_entry = catalog.clone();
    locked_entry.regions[1].entry_point = id::<TeleportPointId>("test_dam");
    assert!(has(&validate_world(&locked_entry, &[&valley, &test]), |e| matches!(
        e,
        WorldDataError::EntryPointLocked { .. }
    )));

    let mut unknown_site = catalog.clone();
    unknown_site.regions[1].unlock = UnlockRequirement::SitePowered(id::<SiteId>("no_such_site"));
    assert!(has(&validate_world(&unknown_site, &[&valley, &test]), |e| matches!(
        e,
        WorldDataError::UnknownRef { what: "site", .. }
    )));

    // The test region unlocks from the valley's dam and the valley from the test region's dam: a deadlock.
    let mut deadlock = catalog.clone();
    deadlock.regions[1].unlock = UnlockRequirement::SitePowered(id::<SiteId>("verdant_dam"));
    assert!(validate_world(&deadlock, &[&valley, &test]).is_empty(), "a chain is fine");
    let mut start = deadlock.clone();
    start.start_region = id::<RegionId>("test_region");
    start.regions[1].unlock = UnlockRequirement::Always;
    start.regions[0].unlock = UnlockRequirement::SitePowered(id::<SiteId>("test_dam"));
    deadlock.regions[0].unlock = UnlockRequirement::SitePowered(id::<SiteId>("test_dam"));
    assert!(has(&validate_world(&deadlock, &[&valley, &test]), |e| matches!(e, WorldDataError::UnlockCycle { .. })));
    assert!(validate_world(&start, &[&valley, &test]).is_empty());

    let mut same_site = test.clone();
    same_site.energy_sites[0].id = id::<SiteId>("verdant_dam");
    assert!(has(&validate_world(&catalog, &[&valley, &same_site]), |e| matches!(
        e,
        WorldDataError::DuplicateId { what: "site (world)", .. }
    )));

    let mut renamed = test;
    renamed.id = id::<RegionId>("other_region");
    assert!(has(&validate_world(&catalog, &[&valley, &renamed]), |e| matches!(e, WorldDataError::ManifestMissing(_))));
}

#[test]
fn content_refs_and_files() {
    let chemistry = ChemistryConfig::embedded().expect("recipes");
    let mut manifest = test_region();
    manifest.resource_nodes[0].kind = id::<NodeKindId>("gold_vein");
    manifest.stations[0].kind = id::<StationKindId>("replicator");
    let errors = validate_content_refs(&manifest, &chemistry);
    assert!(has(&errors, |e| matches!(e, WorldDataError::UnknownRef { what: "node kind", .. })));
    assert!(has(&errors, |e| matches!(e, WorldDataError::UnknownRef { what: "station kind", .. })));

    // File existence on a temp fixture (never on the shipped heightmap, which is still being made).
    let dir = tempfile::tempdir().expect("temp dir");
    let mut fixture = test_region();
    fixture.terrain.heightmap = "Regions/Fixture/terrain/heightmap.r16".to_owned();
    fixture.ambience.day = Some("Regions/Fixture/audio/day.ogg".to_owned());
    let missing = check_manifest_files(&fixture, dir.path());
    assert_eq!(missing.len(), 2);
    std::fs::create_dir_all(dir.path().join("Regions/Fixture/terrain")).expect("dirs");
    std::fs::write(dir.path().join("Regions/Fixture/terrain/heightmap.r16"), [0u8; 4]).expect("write");
    assert_eq!(
        check_manifest_files(&fixture, dir.path()),
        vec![WorldDataError::MissingFile { path: "Regions/Fixture/audio/day.ogg".to_owned() }]
    );

    let catalog = catalog();
    assert_eq!(check_catalog_files(&catalog, dir.path()).len(), catalog.regions.len());
}
