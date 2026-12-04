//! The simulated cape: cloth mesh and its simulation spec (loaded during Boot by the
//! "cape cloth" stage). Consumers use `Option<Res<ClothAssets>>`: the stage may be
//! skipped, then the static mantle is shown instead.

use bevy::{gltf::Gltf, prelude::*};
use bevy_asset_loader::prelude::*;

use crate::sdk::assets::loaders::cloth_spec::ClothSpec;

#[derive(AssetCollection, Resource)]
pub struct ClothAssets {
    /// Its `COLOR_0` holds pin weights, not a tint: remove it before rendering.
    #[asset(path = "Cape/Cloth/Cape_Mantle_Cloth.gltf")]
    pub mesh: Handle<Gltf>,
    /// Pins, colliders and simulation settings.
    #[asset(path = "Cape/Cloth/cloth_spec.json")]
    pub spec: Handle<ClothSpec>,
}

impl crate::sdk::assets::handles::CollectionHandles for ClothAssets {
    fn handles(&self) -> Vec<UntypedHandle> {
        vec![self.mesh.clone().untyped(), self.spec.clone().untyped()]
    }
}
