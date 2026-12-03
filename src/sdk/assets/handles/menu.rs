//! Assets of the main-menu scene (the green valley). Empty until the valley is built;
//! the "Valley scene" boot stage completes instantly until then.

use bevy::prelude::*;
use bevy_asset_loader::prelude::*;

#[derive(AssetCollection, Resource)]
pub struct MenuSceneAssets {}

impl crate::sdk::assets::handles::CollectionHandles for MenuSceneAssets {
    fn handles(&self) -> Vec<UntypedHandle> {
        Vec::new()
    }
}
