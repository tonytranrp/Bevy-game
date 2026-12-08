//! Camera game rules (`Design/GAME-Camera.md` s8): which mode shows ([`mode_rules`]), the mixed facing
//! rule ([`facing`]), travel cuts ([`travel`]), the framing target picker ([`framing`], STUB consumer),
//! zone presets ([`zones`], STUB), the order handlers ([`orders`]) and the facts ([`report`]).
//! The camera toolkit itself is `sdk/camera`; spawning is `scene/camera`.
//!
//! Frame order (`Update`): `GameSet::Logic`: facing, then player movement. `GameSet::Presentation`:
//! `CameraSet::Input` (intents -> `RigInput`, travel cuts), `Targets` (order handlers, mode rules,
//! framing targets), then the `sdk/camera` stages; the facts are written in `Apply`. The order handlers
//! run in every state (orders sent while paused are answered); everything else only while playing.

#[cfg(feature = "dev")]
mod dev;
pub mod facing;
pub mod framing;
pub mod input;
pub mod mode_rules;
pub mod orders;
pub mod report;
pub mod travel;
#[cfg_attr(not(test), expect(dead_code, reason = "Phase 2 stub: zone lookup unit-tested now, used when zone presets land"))]
pub mod zones;

#[cfg(test)]
mod tests;

use bevy::prelude::*;

use crate::logic::player::PlayerMovementSet;
use crate::sdk::camera::CameraSet;
use crate::sdk::schedule::{GameSet, GameState};

#[cfg(feature = "dev")]
pub use framing::CameraFramingTarget;
#[cfg(feature = "dev")]
pub use mode_rules::CameraModeOverride;

/// The camera order handlers (before the mode rules in `CameraSet::Targets`).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CameraOrders;

pub struct CameraRulesPlugin;

impl Plugin for CameraRulesPlugin {
    fn build(&self, app: &mut App) {
        let playing = in_state(GameState::Playing);
        app.init_resource::<mode_rules::CameraModeOverride>()
            .init_resource::<mode_rules::AimHeld>()
            .init_resource::<report::ObstructionReported>()
            .add_systems(OnEnter(crate::sdk::schedule::AppState::InGame), reset_rules)
            .add_systems(Update, facing::apply_facing.in_set(GameSet::Logic).before(PlayerMovementSet).run_if(playing.clone()))
            .add_systems(
                Update,
                (input::collect_rig_input, travel::cut_on_travel).in_set(CameraSet::Input).run_if(playing.clone()),
            )
            // The order handlers also run while paused (a settings screen in the pause menu, a cut sent
            // during a pause): messages only live two updates.
            .add_systems(
                Update,
                (
                    orders::handle_mode_requests,
                    orders::handle_cut_requests,
                    orders::handle_shake_requests,
                    orders::handle_impulse_requests,
                    orders::handle_interaction_requests,
                    orders::handle_cinematic_requests,
                    orders::handle_preset_requests,
                    orders::handle_profile_requests,
                    orders::handle_photo_requests,
                )
                    .in_set(CameraOrders)
                    .in_set(CameraSet::Targets),
            )
            .add_systems(
                Update,
                (mode_rules::apply_mode_rules, framing::pick_framing_targets)
                    .after(CameraOrders)
                    .in_set(CameraSet::Targets)
                    .run_if(playing.clone()),
            )
            .add_systems(Update, report::report_brain_facts.in_set(CameraSet::Apply).run_if(playing));
        #[cfg(feature = "dev")]
        app.add_plugins(dev::plugin);
    }
}

/// A new game starts with the default rules (no leftover dev override).
fn reset_rules(mut rules: ResMut<mode_rules::CameraModeOverride>, mut aim: ResMut<mode_rules::AimHeld>, mut obstruction: ResMut<report::ObstructionReported>) {
    *rules = mode_rules::CameraModeOverride::default();
    aim.0 = false;
    obstruction.0 = false;
}
