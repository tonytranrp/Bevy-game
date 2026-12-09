//! Tests of the state machine types: the computed `FrontEnd`, the sub-states that only exist
//! under their parent state, and the set order.

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;

use super::{AppState, FrontEnd, GameState, HubIntro, SchedulePlugin};

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((StatesPlugin, SchedulePlugin));
    app.update();
    app
}

fn go(app: &mut App, state: AppState) {
    app.world_mut().resource_mut::<NextState<AppState>>().set(state);
    app.update();
}

fn front_end(app: &App) -> bool {
    app.world().contains_resource::<State<FrontEnd>>()
}

fn game(app: &App) -> Option<GameState> {
    app.world().get_resource::<State<GameState>>().map(|state| *state.get())
}

fn intro(app: &App) -> Option<HubIntro> {
    app.world().get_resource::<State<HubIntro>>().map(|state| *state.get())
}

#[test]
fn front_end_is_boot_or_main_menu() {
    for state in [AppState::Boot, AppState::MainMenu, AppState::LoadingGame, AppState::InGame, AppState::LoadingRegion]
    {
        assert_eq!(
            FrontEnd::compute(state).is_some(),
            matches!(state, AppState::Boot | AppState::MainMenu),
            "{state:?}"
        );
    }
    let mut app = app();
    assert!(front_end(&app), "Boot is front end");
    go(&mut app, AppState::MainMenu);
    assert!(front_end(&app));
    go(&mut app, AppState::LoadingGame);
    assert!(!front_end(&app));
}

#[test]
fn boot_to_main_menu_keeps_the_front_end_alive() {
    #[derive(Resource, Default)]
    struct Exits(u32);
    let mut app = app();
    app.init_resource::<Exits>().add_systems(OnExit(FrontEnd), |mut exits: ResMut<Exits>| exits.0 += 1);
    go(&mut app, AppState::MainMenu);
    assert_eq!(app.world().resource::<Exits>().0, 0, "no exit / re-enter between Boot and MainMenu");
    go(&mut app, AppState::LoadingGame);
    assert_eq!(app.world().resource::<Exits>().0, 1);
}

#[test]
fn sub_states_exist_only_under_their_parent() {
    let mut app = app();
    assert_eq!((game(&app), intro(&app)), (None, None), "Boot has neither");

    go(&mut app, AppState::MainMenu);
    assert_eq!(intro(&app), Some(HubIntro::Ready), "the default intro");
    assert_eq!(game(&app), None);

    go(&mut app, AppState::InGame);
    assert_eq!(game(&app), Some(GameState::Playing));
    assert_eq!(intro(&app), None);

    app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::Paused);
    app.update();
    assert_eq!(game(&app), Some(GameState::Paused));

    go(&mut app, AppState::LoadingRegion);
    assert_eq!(game(&app), None, "GameState is removed outside the game");
    go(&mut app, AppState::InGame);
    assert_eq!(game(&app), Some(GameState::Playing), "re-entering starts Playing, not the old Paused");
}

#[test]
fn intro_set_with_the_parent_is_taken_on_entry() {
    let mut app = app();
    app.world_mut().resource_mut::<NextState<HubIntro>>().set(HubIntro::Cinematic);
    go(&mut app, AppState::MainMenu);
    assert_eq!(intro(&app), Some(HubIntro::Cinematic));
}

#[test]
fn game_sets_run_in_order() {
    use super::GameSet;
    #[derive(Resource, Default)]
    struct Order(Vec<&'static str>);
    let mut app = app();
    app.init_resource::<Order>().add_systems(
        Update,
        (
            (|mut order: ResMut<Order>| order.0.push("presentation")).in_set(GameSet::Presentation),
            (|mut order: ResMut<Order>| order.0.push("logic")).in_set(GameSet::Logic),
            (|mut order: ResMut<Order>| order.0.push("input")).in_set(GameSet::Input),
        ),
    );
    app.update();
    assert_eq!(app.world().resource::<Order>().0, ["input", "logic", "presentation"]);
}
