//! Heightmap terrain: chunks with 4 LODs (`VisibilityRange` crossfades, skirts), a splat
//! material (WESL), a Rapier heightfield collider and height queries.
//!
//! Spawn: insert a [`TerrainDesc`] (heightmap handle + options) on a new entity; the build
//! runs on the async compute pool and ends with [`TerrainReady`] on the root (progress in
//! [`TerrainBuildProgress`], errors in [`TerrainFailed`]). Query: [`TerrainQuery`].
//! Tuning: `assets/config/terrain.ron` ([`TerrainTuning`]).
//!
//! - `heightmap.rs` / `loader.rs`: the [`Heightmap`] asset and the `.r16` loader.
//! - `config.rs`: tuning (embedded, validated, fallback).
//! - `desc.rs`: [`TerrainDesc`] and the status components.
//! - `chunk.rs` / `mesh.rs`: chunk hierarchy, LOD ranges, mesh building and scheduling.
//! - `build.rs`: the build systems ([`TerrainSystems`]).
//! - `material.rs`: [`TerrainMaterial`] (`assets/shaders/terrain/terrain_splat.wesl`).
//! - `collider.rs`, `holes.rs`, `query.rs`.

#![allow(
    dead_code,
    unused_imports,
    reason = "toolkit API: the dev test scene uses part of it today; region loading, foliage and gameplay use the rest later"
)]

pub mod build;
pub mod chunk;
pub mod collider;
pub mod config;
pub mod desc;
pub mod heightmap;
pub mod holes;
pub mod loader;
pub mod material;
pub mod mesh;
pub mod query;

#[cfg(test)]
mod tests;

use bevy::prelude::*;
use bevy::render::RenderApp;

pub use build::{TerrainData, TerrainSystems};
pub use config::TerrainTuning;
pub use desc::{TerrainBuildProgress, TerrainDesc, TerrainFailed, TerrainReady, TerrainRoot};
pub use heightmap::{Heightmap, HeightmapLayout};
pub use holes::HoleMask;
pub use material::{TerrainMaterial, TerrainTextures};
pub use query::{TerrainQuery, TerrainSample};

/// Registers the heightmap asset and loader, the tuning, the material and the build systems.
pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<Heightmap>()
            .register_asset_loader(loader::R16Loader)
            .add_plugins((config::plugin, build::plugin));
        // The material needs the renderer; headless apps (tests) build meshes without it.
        if app.get_sub_app(RenderApp).is_some() {
            app.add_plugins(MaterialPlugin::<TerrainMaterial>::default());
        }
    }
}
