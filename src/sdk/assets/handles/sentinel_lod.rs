//! The Sentinel's LOD file (loading stage `sentinel_lod`, owner: agent P): every level (`LOD0`..`LOD3`) and the
//! shadow proxy (`Shadow`) as named meshes of one glb, generated from `Rig/export/Sentinel_Rig.glb` by
//! `cargo run -p mesh_lod --release -- sentinel` (`tools/mesh_lod`). The player binds them to the base
//! instance's skeleton (`scene/characters/player/lod.rs`).
//!
//! The stage is skippable: without the resource the base model's own meshes show. Consumers use
//! `Option<Res<SentinelLodAssets>>`.

use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy_asset_loader::asset_collection::AssetCollection;

/// The LOD glb, relative to `assets/`.
pub const SENTINEL_LOD_GLB: &str = "Rig/export/lod/Sentinel_Lod.glb";

/// The loaded LOD file (inserted when the stage completes).
#[derive(Resource, Debug, Clone)]
pub struct SentinelLodAssets {
    /// `named_meshes` holds the levels and the shadow proxy; `skins[0]` names the joints.
    pub gltf: Handle<Gltf>,
}

/// Written by hand (like `SentinelRigAssets`): a typed load, and no panic when glTF is not registered.
impl AssetCollection for SentinelLodAssets {
    fn create(world: &mut World) -> Self {
        let registered = world.contains_resource::<Assets<Gltf>>();
        match world.get_resource::<AssetServer>() {
            Some(server) if registered => Self { gltf: server.load(SENTINEL_LOD_GLB) },
            _ => {
                warn!("sentinel LOD: glTF is not registered; the base model's meshes will show");
                Self { gltf: Handle::default() }
            }
        }
    }

    fn load(world: &mut World) -> Vec<UntypedHandle> {
        use crate::sdk::assets::handles::CollectionHandles;
        Self::create(world).handles()
    }
}

impl crate::sdk::assets::handles::CollectionHandles for SentinelLodAssets {
    fn handles(&self) -> Vec<UntypedHandle> {
        std::iter::once(self.gltf.clone().untyped()).filter(|handle| handle.path().is_some()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::assets::handles::CollectionHandles;

    #[test]
    fn without_gltf_the_collection_is_inert() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()));
        assert!(SentinelLodAssets::create(app.world_mut()).handles().is_empty());
    }

    #[test]
    fn collection_starts_a_typed_load_of_the_lod_file() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default())).init_asset::<Gltf>();
        let paths: Vec<String> = SentinelLodAssets::create(app.world_mut())
            .handles()
            .iter()
            .filter_map(|handle| handle.path().map(ToString::to_string))
            .collect();
        assert_eq!(paths, [SENTINEL_LOD_GLB]);
    }
}
