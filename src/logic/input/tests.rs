//! Headless tests of the rebind order handler: accepted rebinds change the profile and the live
//! binding entities and report `BindingsChanged`; refused ones change nothing and report
//! `RebindRefused` with the reason.

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;

use super::plugin;
use crate::events::EventsPlugin;
use crate::events::messages::input::{BindingsChanged, RebindRefused, RebindRequested};
use crate::sdk::input::bindings::{spawn_gameplay_actions, spawn_menu_actions};
use crate::sdk::input::prelude::{Binding, BindingOf, GameplayInput, MenuInput};
use crate::sdk::input::rebind::RebindRefusal;
use crate::sdk::input::{BindingProfile, InputActionId};
use crate::sdk::schedule::SchedulePlugin;

/// The handler with live gameplay and menu actions (default bindings).
fn rebind_app() -> App {
    let mut app = App::new();
    app.add_plugins(bevy::state::app::StatesPlugin)
        .add_plugins((SchedulePlugin, EventsPlugin))
        .init_resource::<BindingProfile>()
        .add_plugins(plugin);
    let player = app.world_mut().spawn(GameplayInput).id();
    let menu = app.world_mut().spawn(MenuInput).id();
    let mut commands = app.world_mut().commands();
    spawn_gameplay_actions(&mut commands, player);
    spawn_menu_actions(&mut commands, menu);
    app.world_mut().flush();
    app.update();
    app
}

fn request(app: &mut App, action: &str, binding: &str) {
    app.world_mut().write_message(RebindRequested { action: action.to_owned(), binding: binding.to_owned() });
    app.update();
}

fn drain<M: Message + Clone>(app: &App, cursor: &mut MessageCursor<M>) -> Vec<M> {
    cursor.read(app.world().resource::<Messages<M>>()).cloned().collect()
}

/// The live bindings of the action entity with `id`.
fn live(app: &mut App, id: &str) -> Vec<Binding> {
    let action = app
        .world_mut()
        .query::<(Entity, &InputActionId)>()
        .iter(app.world())
        .find(|(_, action_id)| action_id.0 == id)
        .map(|(entity, _)| entity)
        .expect("action entity");
    let mut bindings = app.world_mut().query::<(&BindingOf, &Binding)>();
    bindings.iter(app.world()).filter(|(of, _)| of.0 == action).map(|(_, binding)| *binding).collect()
}

fn key(key: KeyCode) -> Binding {
    Binding::from(key)
}

#[test]
fn accepted_rebind_updates_profile_entities_and_reports() {
    let mut app = rebind_app();
    let mut changed = MessageCursor::<BindingsChanged>::default();
    let mut refused = MessageCursor::<RebindRefused>::default();
    request(&mut app, "gameplay.jump", "key:KeyF");
    assert_eq!(drain(&app, &mut changed).len(), 1);
    assert!(drain(&app, &mut refused).is_empty());
    let expected = vec![Binding::GamepadButton(GamepadButton::South), key(KeyCode::KeyF)];
    assert_eq!(app.world().resource::<BindingProfile>().bindings("gameplay.jump"), expected);
    let mut live_jump = live(&mut app, "gameplay.jump");
    live_jump.sort_by_key(|binding| format!("{binding:?}"));
    let mut expected_sorted = expected;
    expected_sorted.sort_by_key(|binding| format!("{binding:?}"));
    assert_eq!(live_jump, expected_sorted, "the live binding entities follow the profile");
}

#[test]
fn refused_rebinds_report_the_reason_and_change_nothing() {
    let mut app = rebind_app();
    let mut changed = MessageCursor::<BindingsChanged>::default();
    let mut refused = MessageCursor::<RebindRefused>::default();
    let before = app.world().resource::<BindingProfile>().clone();
    let jump_before = live(&mut app, "gameplay.jump");

    let mut reasons: Vec<RebindRefusal> = Vec::new();
    let mut accepted = 0;
    for (action, binding) in [
        ("gameplay.jump", "key:ShiftLeft"),
        ("gameplay.teleport", "key:KeyT"),
        ("gameplay.look", "key:KeyT"),
        ("gameplay.jump", "key:NotAKey"),
        ("menu.back", "clear:keyboard_mouse"),
        ("menu.back", "clear:gamepad"),
    ] {
        request(&mut app, action, binding);
        reasons.extend(drain(&app, &mut refused).into_iter().map(|refusal| refusal.reason));
        accepted += drain(&app, &mut changed).len();
    }
    assert_eq!(
        reasons,
        [
            RebindRefusal::Conflict { action: "gameplay.jump".into(), other: "gameplay.sprint".into() },
            RebindRefusal::UnknownAction("gameplay.teleport".into()),
            RebindRefusal::NotRebindable("gameplay.look".into()),
            RebindRefusal::BadBinding("key:NotAKey".into()),
            RebindRefusal::LastBinding("menu.back".into()),
        ],
        "the clear of the keyboard key was accepted, the clear of the last gamepad buttons refused"
    );
    assert_eq!(accepted, 1, "only the accepted clear reports a change");
    assert_eq!(live(&mut app, "gameplay.jump"), jump_before);
    let after = app.world().resource::<BindingProfile>();
    assert_eq!(after.bindings("gameplay.jump"), before.bindings("gameplay.jump"));
    assert!(after.bindings("menu.back").iter().all(|binding| matches!(binding, Binding::GamepadButton(_))));
}

#[test]
fn two_rebinds_of_one_action_in_one_frame_apply_in_order() {
    let mut app = rebind_app();
    app.world_mut().write_message(RebindRequested { action: "gameplay.crouch".into(), binding: "key:KeyX".into() });
    app.world_mut().write_message(RebindRequested { action: "gameplay.crouch".into(), binding: "key:KeyZ".into() });
    app.update();
    let crouch = live(&mut app, "gameplay.crouch");
    assert!(crouch.contains(&key(KeyCode::KeyZ)) && !crouch.contains(&key(KeyCode::KeyX)), "{crouch:?}");
    assert_eq!(crouch.len(), 2, "Z and the gamepad button, no duplicates: {crouch:?}");
}

#[test]
fn actions_spawned_later_get_the_active_profile() {
    let mut app = rebind_app();
    request(&mut app, "gameplay.jump", "key:KeyF");
    // A new player (e.g. after a region change) spawns its actions with the defaults.
    app.add_systems(Update, crate::sdk::input::apply::apply_profile_to_new_actions);
    let player = app.world_mut().spawn(GameplayInput).id();
    let mut commands = app.world_mut().commands();
    spawn_gameplay_actions(&mut commands, player);
    app.world_mut().flush();
    app.update();
    app.update();
    let mut jumps = app.world_mut().query::<(Entity, &InputActionId)>();
    let jump_entities: Vec<Entity> =
        jumps.iter(app.world()).filter(|(_, id)| id.0 == "gameplay.jump").map(|(entity, _)| entity).collect();
    assert_eq!(jump_entities.len(), 2);
    let mut bindings = app.world_mut().query::<(&BindingOf, &Binding)>();
    for entity in jump_entities {
        let bound: Vec<Binding> =
            bindings.iter(app.world()).filter(|(of, _)| of.0 == entity).map(|(_, b)| *b).collect();
        assert!(bound.contains(&key(KeyCode::KeyF)) && !bound.contains(&key(KeyCode::Space)), "{bound:?}");
    }
}

#[test]
fn a_device_switch_is_reported_once_and_the_start_value_is_not() {
    use crate::events::messages::input::InputDeviceChanged;
    use crate::sdk::input::devices::{ActiveInputDevice, InputDevice};
    let mut app = rebind_app();
    app.init_resource::<ActiveInputDevice>();
    let mut changes = MessageCursor::<InputDeviceChanged>::default();
    app.update();
    assert!(drain(&app, &mut changes).is_empty(), "the first value is not a change");
    app.world_mut().resource_mut::<ActiveInputDevice>().0 = InputDevice::Gamepad;
    app.update();
    app.update();
    assert_eq!(drain(&app, &mut changes).iter().map(|c| c.device).collect::<Vec<_>>(), [InputDevice::Gamepad]);
    app.world_mut().resource_mut::<ActiveInputDevice>().0 = InputDevice::KeyboardMouse;
    app.update();
    assert_eq!(drain(&app, &mut changes).iter().map(|c| c.device).collect::<Vec<_>>(), [InputDevice::KeyboardMouse]);
}
