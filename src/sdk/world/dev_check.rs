//! Dev-only (`--features dev`) world data check at startup: reads every catalog manifest from `assets/`,
//! validates them together with the catalog and the chemistry config, and checks the files they name.
//! Problems are logged (missing terrain files as warnings: they are made separately); nothing stops.

use std::path::PathBuf;

use bevy::prelude::*;

use crate::sdk::assets::loaders::region_manifest::parse_manifest;

use super::catalog::RegionCatalog;
use super::config::ChemistryConfig;
use super::validate::{
    WorldDataError, check_catalog_files, check_manifest_files, validate_content_refs, validate_world,
};

/// `Startup`: logs every problem of the world data on disk.
pub fn check_world_data(catalog: Option<Res<RegionCatalog>>, chemistry: Option<Res<ChemistryConfig>>) {
    let Some(catalog) = catalog else {
        return;
    };
    let root = PathBuf::from("assets");
    for error in check_catalog_files(&catalog, &root) {
        error!("world data: {error}");
    }
    let mut manifests = Vec::new();
    for entry in &catalog.regions {
        let Ok(text) = std::fs::read_to_string(root.join(&entry.manifest)) else {
            continue;
        };
        match parse_manifest(&text) {
            Ok(manifest) if manifest.id != entry.id => {
                let mismatch =
                    WorldDataError::ManifestMismatch { expected: entry.id.to_string(), found: manifest.id.to_string() };
                error!("world data: {mismatch}");
            }
            Ok(manifest) => manifests.push(manifest),
            Err(errors) => error!("world data: {}: {errors}", entry.manifest),
        }
    }
    let all: Vec<_> = manifests.iter().collect();
    for error in validate_world(&catalog, &all) {
        error!("world data: {error}");
    }
    for manifest in &manifests {
        if let Some(chemistry) = chemistry.as_deref() {
            for error in validate_content_refs(manifest, chemistry) {
                error!("world data: region {}: {error}", manifest.id);
            }
        }
        for missing in check_manifest_files(manifest, &root) {
            warn!("world data: region {}: {missing} (not made yet?)", manifest.id);
        }
    }
    info!("world data checked: {} regions", manifests.len());
}
