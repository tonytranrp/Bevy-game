//! App flow: hub -> loading -> game -> hub, plus state notifications.
//! (Boot and `LoadingGame` are run by logic/loading, which asks to leave with `LeaveLoadingRequested`.)
//!
//! Entering the hub also picks its intro in the same frame: `HubIntro::Cinematic` after a
//! hand-off screen (Boot, `exit: AwaitContinue`), `HubIntro::Ready` otherwise (return trip).
//!
//! Play waits while a save is being loaded or the "continue the newest save" decision is still pending (`logic/save`
//! loads it in the menu once the slot scan is done), so the world is entered where the save was, never as a new
//! game racing the scan or the load. Ordered after `SaveSystems`.

use bevy::{prelude::*, state::state::StateTransitionEvent};

use crate::events::messages::{
    app::{AppStateChanged, PlayRequested, ReturnToMenuRequested},
    loading::LeaveLoadingRequested,
};
use crate::logic::loading::LoadingSystems;
use crate::logic::save::slots::SaveSession;
use crate::logic::save::{SaveJobs, SaveSystems};
use crate::sdk::assets::plan::{LoadingPlan, LoadingScreenId, ScreenExit};
use crate::sdk::input::CursorLock;
use crate::sdk::schedule::{AppState, GameSet, HubIntro};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (handle_flow_requests.after(LoadingSystems).after(SaveSystems), report_app_state_changes)
            .in_set(GameSet::Logic),
    )
    .add_systems(OnEnter(AppState::MainMenu), free_cursor);
}

/// The single handler for Play / Return-to-menu / Leave-loading requests.
fn handle_flow_requests(
    mut play: MessageReader<PlayRequested>,
    mut to_menu: MessageReader<ReturnToMenuRequested>,
    mut leave: MessageReader<LeaveLoadingRequested>,
    loading_plan: Option<Res<LoadingPlan>>,
    save_jobs: Option<Res<SaveJobs>>,
    save_session: Option<Res<SaveSession>>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
    mut intro: ResMut<NextState<HubIntro>>,
    mut play_waiting: Local<bool>,
) {
    // A Play that arrives while a save loads is kept until the load ends (only in the menu).
    let asked = play.read().count() > 0 || *play_waiting;
    // A continue still to be decided (the slot scan runs) counts as loading: Play must not start a new game.
    let deciding = save_session.is_some_and(|session| session.continue_pending);
    let loading_save = save_jobs.is_some_and(|jobs| jobs.is_loading()) || deciding;
    *play_waiting = asked && loading_save && *state.get() == AppState::MainMenu;
    let wants_play = asked && !loading_save;
    let wants_menu = to_menu.read().count() > 0;
    // A request from another screen (stale, e.g. sent just before a state change) is ignored.
    let leave_from = leave
        .read()
        .filter(|request| request.screen.loading_state() == *state.get())
        .map(|request| request.screen)
        .last();
    match (state.get(), leave_from) {
        (_, Some(screen)) => {
            let next_state = screen.next_state();
            if next_state == AppState::MainMenu {
                intro.set_if_different(hub_intro_after(loading_plan.as_deref(), screen));
            }
            next.set_if_different(next_state);
        }
        (AppState::MainMenu, None) if wants_play => next.set_if_different(AppState::LoadingGame),
        (AppState::InGame, None) if wants_menu => {
            // Return trip: the shared elements appear in place, no cinematic.
            intro.set_if_different(HubIntro::Ready);
            next.set_if_different(AppState::MainMenu);
        }
        _ => {}
    }
}

/// The hub intro after leaving `screen`: the cinematic after a hand-off screen, else none.
fn hub_intro_after(plan: Option<&LoadingPlan>, screen: LoadingScreenId) -> HubIntro {
    let hands_off =
        plan.and_then(|plan| plan.screen(screen)).is_some_and(|screen| screen.exit == ScreenExit::AwaitContinue);
    if hands_off { HubIntro::Cinematic } else { HubIntro::Ready }
}

/// Menus use a visible, free mouse.
fn free_cursor(mut cursor: ResMut<CursorLock>) {
    cursor.wanted = false;
}

fn report_app_state_changes(
    mut transitions: MessageReader<StateTransitionEvent<AppState>>,
    mut changed: MessageWriter<AppStateChanged>,
) {
    for transition in transitions.read() {
        changed.write(AppStateChanged { from: transition.exited, to: transition.entered });
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::message::MessageCursor;
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::events::EventsPlugin;
    use crate::sdk::assets::plan::LoadingScreenId;
    use crate::sdk::schedule::SchedulePlugin;

    /// Sends a leave request, runs two frames (handle, then transition) and returns
    /// how many times `MainMenu` was entered meanwhile.
    fn leave_and_settle(
        app: &mut App,
        screen: LoadingScreenId,
        cursor: &mut MessageCursor<StateTransitionEvent<AppState>>,
    ) -> usize {
        app.world_mut().resource_mut::<Messages<LeaveLoadingRequested>>().write(LeaveLoadingRequested { screen });
        let mut entered_menu = 0;
        for _ in 0..2 {
            app.update();
            let transitions = app.world().resource::<Messages<StateTransitionEvent<AppState>>>();
            entered_menu +=
                cursor.read(transitions).filter(|transition| transition.entered == Some(AppState::MainMenu)).count();
        }
        entered_menu
    }

    fn state(app: &App) -> AppState {
        *app.world().resource::<State<AppState>>().get()
    }

    #[test]
    fn leave_request_changes_state_once() {
        let mut app = App::new();
        app.add_plugins((StatesPlugin, SchedulePlugin, EventsPlugin))
            .insert_resource(LoadingPlan::embedded().expect("embedded plan"))
            .add_systems(Update, handle_flow_requests);
        let mut cursor = MessageCursor::<StateTransitionEvent<AppState>>::default();
        app.update();
        assert_eq!(state(&app), AppState::Boot);

        // A stale request for the other screen is ignored.
        assert_eq!(leave_and_settle(&mut app, LoadingScreenId::EnteringWorld, &mut cursor), 0);
        assert_eq!(state(&app), AppState::Boot);

        // The boot screen's request moves to the main menu, once, straight into the cinematic.
        assert_eq!(leave_and_settle(&mut app, LoadingScreenId::Boot, &mut cursor), 1);
        assert_eq!(state(&app), AppState::MainMenu);
        assert_eq!(app.world().get_resource::<State<HubIntro>>().map(|intro| *intro.get()), Some(HubIntro::Cinematic));

        // A repeated boot request in the main menu does nothing.
        assert_eq!(leave_and_settle(&mut app, LoadingScreenId::Boot, &mut cursor), 0);
        assert_eq!(state(&app), AppState::MainMenu);
    }
}
