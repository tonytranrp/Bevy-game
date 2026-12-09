//! App-wide system ordering and the app/game state machine types.
//!
//! The state *types* live here so every layer (including `sdk/input`) can
//! refer to them; the *rules* that change state live in `logic/state`.

pub mod sets;
pub mod states;
pub mod task_pools;
#[cfg(test)]
mod tests;

use bevy::prelude::*;

pub use sets::{GameSet, WorldSet};
pub use states::{AppState, FrontEnd, GameState, HubIntro};

pub struct SchedulePlugin;

impl Plugin for SchedulePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .add_sub_state::<GameState>()
            .add_sub_state::<HubIntro>()
            .add_computed_state::<FrontEnd>()
            .configure_sets(
                Update,
                (GameSet::Input, GameSet::Logic, GameSet::Presentation).chain(),
            )
            .configure_sets(
                Update,
                (WorldSet::Clock, WorldSet::Weather, WorldSet::Energy, WorldSet::Chemistry, WorldSet::Travel)
                    .chain()
                    .in_set(GameSet::Logic),
            );
    }
}
