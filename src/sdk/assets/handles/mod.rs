//! Asset collections and resources that loading stages fill
//! (see `assets/config/loading_plan.ron` and `sdk::assets::stages`).

pub mod character;
pub mod cloth;
pub mod game;
pub mod menu;
pub mod region;
pub mod sentinel_lod;
pub mod sentinel_rig;
pub mod ui;
pub mod visor;

use bevy::prelude::*;

/// The handles of an asset collection, so a loading stage can track them.
///
/// `bevy_asset_loader`'s derived `AssetCollection::load` starts *untyped* loads, which
/// pick the loader by extension; two JSON asset types share ".json", so that could
/// load a manifest with the wrong loader. Stages therefore create the collection
/// (typed loads) and track these handles. Keep the list in sync with the fields.
pub trait CollectionHandles {
    /// Every asset handle of the collection.
    fn handles(&self) -> Vec<UntypedHandle>;
}
