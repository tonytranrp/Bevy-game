//! Headless tests of the front-end presentation: shared elements exist exactly once per
//! front-end visit (and survive Boot -> `MainMenu`), and the real animation graph plays the clips
//! from `frontend.ron` end to end (drivers reach the lobby values, keyframes become messages,
//! elements dock into their lobby spots, the boot layout is retired).

use std::time::Duration;

use bevy::animation::AnimationPlugin;
use bevy::asset::AssetPlugin;
use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};

use crate::events::EventsPlugin;
use crate::events::messages::frontend::{
    GlowPulse, HandoffFinished, HandoffStarted, HeroDocked, HeroId, TitleMomentStarted, VisorPowerUp,
};
use crate::scene::ui::widgets::fade;
use crate::sdk::assets::frontend::{FrontEndTuning, Group, UiHero, embedded_text};
use crate::sdk::assets::plan::LoadingScreenId;
use crate::sdk::schedule::{AppState, HubIntro, SchedulePlugin};
use crate::sdk::settings::AccessibilitySettings;
use crate::utils::testing::assert_exact_eq;

use super::director::FrontEndDirector;
use super::drivers::{CameraDriver, GlowDriver, GroupDriver, HeroDriver};
use super::heroes::{HeroSlot, RetireAfterHandoff, SharedHero, Spot, hero_slot};

/// Virtual and real time per `app.update()`.
const FRAME: Duration = Duration::from_millis(50);

fn test_app(reduced_motion: bool) -> App {
    let mut app = App::new();
    app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default(), StatesPlugin, TimePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
        .add_plugins((SchedulePlugin, EventsPlugin, AnimationPlugin))
        .insert_resource(AccessibilitySettings { reduced_motion, ..Default::default() })
        .insert_resource(FrontEndTuning::parse(embedded_text()).expect("valid tuning"))
        .add_plugins((super::plugin, fade::plugin));
    app
}

fn go_to(app: &mut App, state: AppState, intro: Option<HubIntro>) {
    app.world_mut().resource_mut::<NextState<AppState>>().set(state);
    if let Some(intro) = intro {
        app.world_mut().resource_mut::<NextState<HubIntro>>().set(intro);
    }
    app.update();
}

fn count_with<C: Component>(app: &mut App) -> usize {
    app.world_mut().query_filtered::<(), With<C>>().iter(app.world()).count()
}

fn heroes(app: &mut App) -> Vec<SharedHero> {
    app.world_mut().query::<&SharedHero>().iter(app.world()).copied().collect()
}

fn drivers<D: Component + Copy>(app: &mut App) -> Vec<D> {
    app.world_mut().query::<&D>().iter(app.world()).copied().collect()
}

fn hero_driver(app: &mut App, hero: UiHero) -> HeroDriver {
    drivers::<HeroDriver>(app).into_iter().find(|driver| driver.hero == hero).expect("hero driver")
}

fn group_driver(app: &mut App, group: Group) -> GroupDriver {
    drivers::<GroupDriver>(app).into_iter().find(|driver| driver.group == group).expect("group driver")
}

fn send<M: Message>(app: &mut App, message: M) {
    app.world_mut().resource_mut::<Messages<M>>().write(message);
}

fn drain<M: Message + Clone>(app: &App, cursor: &mut MessageCursor<M>) -> Vec<M> {
    cursor.read(app.world().resource::<Messages<M>>()).cloned().collect()
}

/// Boot and lobby spots for every UI hero, the boot ones under a retiring root.
fn spawn_spots(app: &mut App) -> Entity {
    let boot_root = app.world_mut().spawn((RetireAfterHandoff, Node::default())).id();
    for hero in UiHero::ALL {
        app.world_mut().spawn((hero_slot(hero, Spot::Boot, 10.0, Node::default()), ChildOf(boot_root)));
        app.world_mut().spawn(hero_slot(hero, Spot::Lobby, 20.0, Node::default()));
    }
    boot_root
}

fn slot_of(app: &mut App, hero: &SharedHero) -> Option<HeroSlot> {
    let docked = hero.docked?;
    app.world().get::<HeroSlot>(docked.slot).copied()
}

#[test]
fn shared_elements_exist_once_per_front_end_visit() {
    let mut app = test_app(false);
    app.update();
    assert_eq!(heroes(&mut app).len(), UiHero::ALL.len(), "boot: one element per UI hero");
    assert_eq!(count_with::<FrontEndDirector>(&mut app), 1);
    assert_eq!(drivers::<HeroDriver>(&mut app).iter().filter(|driver| driver.flight == 0.0).count(), 3);

    // Boot -> MainMenu does not exit FrontEnd: the same elements, not new ones.
    let before: Vec<Entity> = app.world_mut().query_filtered::<Entity, With<SharedHero>>().iter(app.world()).collect();
    go_to(&mut app, AppState::MainMenu, Some(HubIntro::Cinematic));
    let after: Vec<Entity> = app.world_mut().query_filtered::<Entity, With<SharedHero>>().iter(app.world()).collect();
    assert_eq!(before, after, "the shared elements are carried, not rebuilt");
    assert_eq!(count_with::<FrontEndDirector>(&mut app), 1);

    // Leaving the front end removes them; the return trip spawns exactly one set, at the lobby look.
    go_to(&mut app, AppState::LoadingGame, None);
    assert_eq!(heroes(&mut app).len(), 0);
    assert_eq!(count_with::<FrontEndDirector>(&mut app), 0);
    assert_eq!(count_with::<HeroDriver>(&mut app), 0);
    go_to(&mut app, AppState::InGame, None);
    go_to(&mut app, AppState::MainMenu, Some(HubIntro::Ready));
    app.update();
    assert_eq!(heroes(&mut app).len(), UiHero::ALL.len(), "return trip: exactly one set");
    assert_eq!(count_with::<FrontEndDirector>(&mut app), 1);
    for driver in drivers::<HeroDriver>(&mut app) {
        assert_exact_eq!((driver.flight, driver.alpha), (1.0, 1.0), "heroes docked and visible");
    }
    assert_exact_eq!(group_driver(&mut app, Group::LobbyOnly).opacity(), 1.0);
    assert_exact_eq!(drivers::<CameraDriver>(&mut app)[0].settle, 1.0);
}

#[test]
fn title_moment_and_handoff_clips_play_to_the_lobby() {
    let mut app = test_app(false);
    app.update();
    let boot_root = spawn_spots(&mut app);
    app.update();
    for hero in heroes(&mut app) {
        assert_eq!(slot_of(&mut app, &hero).map(|slot| slot.spot), Some(Spot::Boot), "{:?} docks at boot", hero.hero);
    }

    // Title moment: loading-only UI out, prompt in, visor on, keyframes forwarded.
    let mut glow = MessageCursor::<GlowPulse>::default();
    let mut visor = MessageCursor::<VisorPowerUp>::default();
    let (mut glows, mut visors) = (0, 0);
    send(&mut app, TitleMomentStarted { screen: LoadingScreenId::Boot });
    for _ in 0..40 {
        app.update();
        glows += drain(&app, &mut glow).len();
        visors += drain(&app, &mut visor).len();
    }
    assert_exact_eq!(group_driver(&mut app, Group::LoadingOnly).alpha, 0.0);
    assert_exact_eq!(group_driver(&mut app, Group::Prompt).alpha, 1.0);
    assert_exact_eq!(drivers::<GlowDriver>(&mut app)[0].visor, 1.0);
    assert_eq!((glows, visors), (1, 1), "keyframes forwarded once each");

    // Hand-off: the real clip, 3 s.
    go_to(&mut app, AppState::MainMenu, Some(HubIntro::Cinematic));
    let mut finished = MessageCursor::<HandoffFinished>::default();
    let mut docked = MessageCursor::<HeroDocked>::default();
    send(&mut app, HandoffStarted);
    let mut max_push: f32 = 0.0;
    let mut finished_count = 0;
    let mut docked_heroes = Vec::new();
    for _ in 0..80 {
        app.update();
        max_push = max_push.max(drivers::<CameraDriver>(&mut app)[0].push);
        finished_count += drain(&app, &mut finished).len();
        docked_heroes.extend(drain(&app, &mut docked).into_iter().map(|docked| docked.hero));
    }
    assert!(max_push > 0.99, "the camera pushed in (max {max_push})");
    assert_eq!(finished_count, 1, "HandoffFinished exactly once");
    for hero in [HeroId::Title, HeroId::Subtitle, HeroId::Version, HeroId::Character] {
        assert!(docked_heroes.contains(&hero), "{hero:?} docked");
    }
    let camera = drivers::<CameraDriver>(&mut app)[0];
    assert_eq!((camera.push, camera.settle, camera.focus), (0.0, 1.0, 0.0));
    for hero in UiHero::ALL {
        let driver = hero_driver(&mut app, hero);
        assert_eq!((driver.flight, driver.alpha, driver.drift, driver.zoom), (1.0, 1.0, 0.0, 0.0), "{hero:?}");
    }
    assert_exact_eq!(group_driver(&mut app, Group::LobbyOnly).opacity(), 1.0);
    assert_exact_eq!(group_driver(&mut app, Group::Prompt).alpha, 0.0);
    for hero in heroes(&mut app) {
        assert_eq!(
            slot_of(&mut app, &hero).map(|slot| slot.spot),
            Some(Spot::Lobby),
            "{:?} docks in the lobby",
            hero.hero
        );
    }
    assert!(app.world().get_entity(boot_root).is_err(), "the boot layout is retired");
    assert_eq!(heroes(&mut app).len(), UiHero::ALL.len(), "retiring the boot layout kept the elements");
}

#[test]
fn reduced_motion_handoff_is_short_and_never_pushes_in() {
    let mut app = test_app(true);
    app.update();
    spawn_spots(&mut app);
    send(&mut app, TitleMomentStarted { screen: LoadingScreenId::Boot });
    for _ in 0..20 {
        app.update();
    }
    assert_exact_eq!(group_driver(&mut app, Group::Prompt).opacity(), 1.0, "prompt shown, no pulsing");
    go_to(&mut app, AppState::MainMenu, Some(HubIntro::Cinematic));
    let mut finished = MessageCursor::<HandoffFinished>::default();
    send(&mut app, HandoffStarted);
    let mut finished_after = None;
    for frame in 1..=40u8 {
        app.update();
        assert_exact_eq!(drivers::<CameraDriver>(&mut app)[0].push, 0.0, "no push-in with reduced motion");
        if finished_after.is_none() && !drain(&app, &mut finished).is_empty() {
            finished_after = Some(f32::from(frame) * FRAME.as_secs_f32());
        }
    }
    let secs = finished_after.expect("the reduced hand-off finished");
    assert!(secs <= 1.0, "reduced hand-off took {secs} s");
    for driver in drivers::<HeroDriver>(&mut app) {
        assert_exact_eq!(driver.flight, 1.0, "heroes docked");
    }
}
