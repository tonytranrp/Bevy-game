//! Bridge: gameplay action values -> player and camera intents.

use bevy::prelude::*;

use crate::logic::player::components::{
    CameraIntent, CameraPresses, LookIntent, MoveIntent, Player, WantsCrouch, WantsJump, WantsSprint, WantsWalk,
};
#[cfg(feature = "dev")]
use crate::sdk::input::prelude::DevFreeCam;
use crate::sdk::input::prelude::{
    Action, ActionEvents, Actions, Aim, Crouch, GameplayInput, Jump, Look, Move, Recenter, Sprint, SwitchShoulder,
    WalkToggle, Zoom,
};

type IntentQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Actions<GameplayInput>,
        &'static mut MoveIntent,
        &'static mut LookIntent,
        &'static mut WantsSprint,
        &'static mut CameraIntent,
        &'static mut WantsJump,
        &'static mut WantsCrouch,
        &'static mut WantsWalk,
    ),
    With<Player>,
>;

/// The action entities the bridge reads.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct GameplayActions<'w, 's> {
    moves: Query<'w, 's, &'static Action<Move>>,
    looks: Query<'w, 's, &'static Action<Look>>,
    sprints: Query<'w, 's, &'static Action<Sprint>>,
    zooms: Query<'w, 's, &'static Action<Zoom>>,
    // One-press actions: their `Press` condition shapes the trigger state, not the value, so the edge
    // comes from `ActionEvents::START` (once per press, however long the key is held).
    recenters: Query<'w, 's, &'static ActionEvents, With<Action<Recenter>>>,
    shoulders: Query<'w, 's, &'static ActionEvents, With<Action<SwitchShoulder>>>,
    walks: Query<'w, 's, &'static ActionEvents, With<Action<WalkToggle>>>,
    aims: Query<'w, 's, &'static Action<Aim>>,
    // Jump: held value plus the press edge (latched until the movement rule passes it on).
    jumps: Query<'w, 's, (&'static Action<Jump>, &'static ActionEvents)>,
    crouches: Query<'w, 's, &'static Action<Crouch>>,
    #[cfg(feature = "dev")]
    free: Query<'w, 's, &'static ActionEvents, With<Action<DevFreeCam>>>,
}

/// Pure: true on the frame a one-press action started.
pub fn just_started(events: Option<&ActionEvents>) -> bool {
    events.is_some_and(|events| events.contains(ActionEvents::START))
}

pub(super) fn read_gameplay_actions(mut players: IntentQuery, actions_of: GameplayActions) {
    let a = &actions_of;
    for (actions, mut move_intent, mut look_intent, mut sprint, mut camera, mut jump, mut crouch, mut walk) in
        &mut players
    {
        if just_started(a.walks.iter_many(actions).matched().next()) {
            walk.0 = !walk.0;
        }
        move_intent.0 = a.moves.iter_many(actions).matched().next().map_or(Vec2::ZERO, |v| **v);
        look_intent.0 = a.looks.iter_many(actions).matched().next().map_or(Vec2::ZERO, |v| **v);
        sprint.0 = a.sprints.iter_many(actions).matched().next().is_some_and(|v| **v);
        let jump_action = a.jumps.iter_many(actions).matched().next();
        jump.held = jump_action.is_some_and(|(value, _)| **value);
        jump.pressed |= just_started(jump_action.map(|(_, events)| events));
        crouch.0 = a.crouches.iter_many(actions).matched().next().is_some_and(|v| **v);
        #[cfg(feature = "dev")]
        let toggle_free_camera = just_started(a.free.iter_many(actions).matched().next());
        #[cfg(not(feature = "dev"))]
        let toggle_free_camera = false;
        *camera = CameraIntent {
            zoom: a.zooms.iter_many(actions).matched().next().map_or(0.0, |v| **v),
            aim: a.aims.iter_many(actions).matched().next().is_some_and(|v| **v),
            pressed: CameraPresses {
                recenter: just_started(a.recenters.iter_many(actions).matched().next()),
                switch_shoulder: just_started(a.shoulders.iter_many(actions).matched().next()),
                toggle_free_camera,
            },
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_press_actions_use_the_start_edge() {
        assert!(just_started(Some(&ActionEvents::START)));
        assert!(just_started(Some(&(ActionEvents::START | ActionEvents::FIRE))));
        assert!(!just_started(Some(&ActionEvents::FIRE)), "held: fired, not started");
        assert!(!just_started(Some(&ActionEvents::default())));
        assert!(!just_started(None));
    }
}
