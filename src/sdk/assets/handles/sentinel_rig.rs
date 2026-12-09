//! The rigged Sentinel for the game (loaded by the "Entering the world" stage `sentinel_rig`, contract C6):
//! the whole-character glb (meshes, one skin of 100 bones, 100 named clips; Git LFS, ~155 MB) and the two
//! leg rule files (validated while loading, `sdk::animation::rig`).
//!
//! The stage tracks the root `Gltf` (not `#Scene0`), so a failed texture counts as a failure of the model.
//! The stage is skippable: without the resource the player keeps its capsule body. Consumers use
//! `Option<Res<SentinelRigAssets>>`.

use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy_asset_loader::asset_collection::AssetCollection;

use crate::sdk::animation::rig::LegRig;

/// The character glb, relative to `assets/`.
pub const SENTINEL_GLB: &str = "Rig/export/Sentinel_Rig.glb";
/// The left leg's rules.
pub const LEFT_LEG_JSON: &str = "Rig/leg_left_joints.json";
/// The right leg's rules.
pub const RIGHT_LEG_JSON: &str = "Rig/leg_right_joints.json";

/// The loaded rig assets (inserted when the stage completes).
#[derive(Resource, Debug, Clone)]
pub struct SentinelRigAssets {
    /// The whole glb: `scenes[0]` is the character, `named_animations` its clips.
    pub gltf: Handle<Gltf>,
    pub left: Handle<LegRig>,
    pub right: Handle<LegRig>,
}

/// Written by hand (like `VisorMask`): typed loads, and no panic when the rig asset type is not registered
/// (the scene's player plugin registers it; without it the handles never load and the stage times out).
impl AssetCollection for SentinelRigAssets {
    fn create(world: &mut World) -> Self {
        let registered = world.contains_resource::<Assets<LegRig>>() && world.contains_resource::<Assets<Gltf>>();
        match world.get_resource::<AssetServer>() {
            Some(server) if registered => Self {
                gltf: server.load(SENTINEL_GLB),
                left: server.load(LEFT_LEG_JSON),
                right: server.load(RIGHT_LEG_JSON),
            },
            _ => {
                error!("sentinel rig: the glTF or leg rig asset type is not registered; the player keeps its capsule");
                Self { gltf: Handle::default(), left: Handle::default(), right: Handle::default() }
            }
        }
    }

    fn load(world: &mut World) -> Vec<UntypedHandle> {
        use crate::sdk::assets::handles::CollectionHandles;
        Self::create(world).handles()
    }
}

/// Only handles of started loads: without the registered types the stage has nothing to wait for and completes
/// at once (the player keeps its capsule), instead of stalling a loading screen (e.g. a headless app).
impl crate::sdk::assets::handles::CollectionHandles for SentinelRigAssets {
    fn handles(&self) -> Vec<UntypedHandle> {
        [self.gltf.clone().untyped(), self.left.clone().untyped(), self.right.clone().untyped()]
            .into_iter()
            .filter(|handle| handle.path().is_some())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::assets::handles::CollectionHandles;

    #[test]
    fn without_registered_types_the_collection_is_inert() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()));
        let assets = SentinelRigAssets::create(app.world_mut());
        assert!(assets.handles().is_empty(), "no load started: nothing for the stage to wait for");
    }

    #[test]
    fn collection_starts_typed_loads_of_the_three_files() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<Gltf>()
            .add_plugins(crate::sdk::animation::rig::asset::plugin);
        let assets = SentinelRigAssets::create(app.world_mut());
        let paths: Vec<String> =
            assets.handles().iter().filter_map(|handle| handle.path().map(ToString::to_string)).collect();
        assert_eq!(paths, [SENTINEL_GLB, LEFT_LEG_JSON, RIGHT_LEG_JSON]);
    }
}
