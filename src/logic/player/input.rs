//! Bridge: gameplay action values -> player intents and requests.

use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

use crate::events::messages::player::FovStepRequested;
use crate::logic::player::components::{LookIntent, MoveIntent, Player, WantsSprint};
use crate::sdk::input::{GameplayInput, Look, Move, Sprint, Zoom};

type IntentQuery<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Actions<GameplayInput>, &'static mut MoveIntent, &'static mut LookIntent, &'static mut WantsSprint),
    With<Player>,
>;

pub(super) fn read_gameplay_actions(
    mut players: IntentQuery,
    moves: Query<&Action<Move>>,
    looks: Query<&Action<Look>>,
    sprints: Query<&Action<Sprint>>,
    zooms: Query<&Action<Zoom>>,
    mut fov_steps: MessageWriter<FovStepRequested>,
) {
    for (player, actions, mut move_intent, mut look_intent, mut sprint) in &mut players {
        move_intent.0 = moves.iter_many(actions).matched().next().map_or(Vec2::ZERO, |a| **a);
        look_intent.0 = looks.iter_many(actions).matched().next().map_or(Vec2::ZERO, |a| **a);
        sprint.0 = sprints.iter_many(actions).matched().next().is_some_and(|a| **a);

        let zoom = zooms.iter_many(actions).matched().next().map_or(0.0, |a| **a);
        if zoom != 0.0 {
            fov_steps.write(FovStepRequested { player, steps: zoom });
        }
    }
}
