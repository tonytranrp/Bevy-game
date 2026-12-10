//! Region presentation: what the player sees and touches of the region `logic::world` entered. Everything
//! spawned here carries `RegionScoped` (or is a child of something that does), so leaving the region removes it.
//!
//! - `ground.rs`: on `RegionEntered`, the terrain root from the manifest (or the placeholder ground when the
//!   heightmap is not baked) and the sky.
//! - `placeholder.rs`: the placeholder ground (a surface through the manifest's content heights).
//! - `visuals.rs`: PLACEHOLDER visuals of the data entities (`TeleportPad`, `EnergySite`, `ResourceNode`,
//!   `RefineStation`), state-driven.
//! - `pads.rs`: the pad sensor that triggers `TeleportPadEntered`.
//! - tuning: `assets/config/region_visuals.ron` (`sdk::world::config::RegionVisuals`).
//!
//! The player is placed by `logic/world/placement.rs` (`PlacePlayerRequested`, contract C1), refusals become
//! toasts in `scene/world/feedback.rs`. Per-region folders (`verdant_valley/`: zone scenes, water, ambience)
//! come with the region art. Design: `Design/Environment Design/03` and `06`.

pub mod ground;
pub mod pads;
pub mod placeholder;
pub mod visuals;

#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod tests;

use bevy::prelude::*;

use crate::sdk::assets::embedded;
use crate::sdk::schedule::{AppState, GameSet, GameState};

pub use crate::sdk::world::config::RegionVisuals;

/// Region ground, sky, placeholder visuals and the pad sensor.
pub fn plugin(app: &mut App) {
    embedded::install::<RegionVisuals>(app);
    app.add_systems(Startup, visuals::prepare_visual_assets)
        // A ground prebuilt for a loading screen that was left for the menu is never entered: drop it.
        .add_systems(OnEnter(AppState::MainMenu), ground::drop_prebuilt_ground)
        .add_observer(visuals::add_pad_visual)
        .add_observer(visuals::add_site_visual)
        .add_observer(visuals::add_node_visual)
        .add_observer(visuals::add_station_visual)
        .add_observer(pads::add_pad_sensor)
        // Loading screens (and anywhere else): answer a ground prebuild request as soon as the manifest is in.
        .add_systems(
            Update,
            ground::prebuild_ground.run_if(resource_exists::<crate::sdk::terrain::prebuild::GroundPrebuildRequested>),
        )
        .add_systems(
            Update,
            (
                ground::present_region,
                ground::replace_failed_ground,
                ground::toast_texture_fallback,
                (visuals::update_site_visuals, visuals::update_node_visuals, visuals::update_pad_visuals),
                // Gameplay, not presentation: a pad unlocks its point; paused, nothing is stepped on.
                pads::sense_pads.run_if(in_state(GameState::Playing)),
            )
                .chain()
                .in_set(GameSet::Presentation)
                .run_if(in_state(AppState::InGame)),
        );
}
