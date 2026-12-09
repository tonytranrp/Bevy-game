//! Headless tests of the toast handler and its UI mirror: a notification shows, expires on time,
//! the visible count is capped, loading screens queue, and leaving a state clears its toasts.

use std::time::Duration;

use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};

use super::*;
use crate::events::EventsPlugin;
use crate::sdk::assets::ui_tuning::UiTuning;
use crate::sdk::schedule::SchedulePlugin;

const FRAME: Duration = Duration::from_millis(250);

/// The notification plugin in `state`, real time stepping 0.25 s per update.
fn toast_app(state: AppState) -> App {
    let mut app = App::new();
    app.add_plugins((StatesPlugin, TimePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
        .add_plugins((SchedulePlugin, EventsPlugin))
        .insert_resource(UiTuning::fallback())
        .add_plugins(plugin);
    app.world_mut().resource_mut::<NextState<AppState>>().set(state);
    app.update();
    app
}

fn notify(app: &mut App, text: &str, seconds: f32) {
    app.world_mut().write_message(ShowNotification { text: text.to_owned(), seconds });
}

/// Texts of the toast nodes, top (newest) first.
fn shown(app: &mut App) -> Vec<String> {
    let mut columns = app.world_mut().query_filtered::<&Children, With<ToastColumn>>();
    let Ok(children) = columns.single(app.world()) else { return Vec::new() };
    let order: Vec<Entity> = children.iter().collect();
    let mut texts = Vec::new();
    for node in order {
        let Some(node_children) = app.world().get::<Children>(node) else { continue };
        for child in node_children.iter() {
            if let Some(text) = app.world().get::<Text>(child) {
                texts.push(text.0.clone());
            }
        }
    }
    texts
}

#[test]
fn a_notification_shows_and_expires_on_time() {
    let mut app = toast_app(AppState::InGame);
    notify(&mut app, "Saved", 2.0);
    app.update();
    assert_eq!(shown(&mut app), ["Saved"]);
    // 2 s at 0.25 s per frame: still there after 7 more frames, gone after the 8th.
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(shown(&mut app), ["Saved"]);
    app.update();
    app.update();
    assert!(shown(&mut app).is_empty(), "expired after its 2 s");
}

#[test]
fn at_most_max_visible_newest_on_top_and_the_rest_wait() {
    let mut app = toast_app(AppState::MainMenu);
    let max = UiTuning::fallback().notifications.max_visible;
    for index in 0..max + 2 {
        notify(&mut app, &format!("Note {index}"), 3.0);
    }
    app.update();
    app.update();
    let texts = shown(&mut app);
    assert_eq!(texts.len(), max);
    assert_eq!(texts.first().map(String::as_str), Some(format!("Note {}", max - 1).as_str()), "newest on top");
    assert_eq!(app.world().resource::<Notifications>().0.waiting.len(), 2);
}

#[test]
fn loading_screens_queue_until_the_next_screen() {
    let mut app = toast_app(AppState::LoadingRegion);
    notify(&mut app, "Region locked", 2.0);
    for _ in 0..20 {
        app.update();
    }
    assert!(shown(&mut app).is_empty(), "nothing over a loading screen");
    assert_eq!(app.world().resource::<Notifications>().0.waiting.len(), 1, "still queued, time not counted");
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::InGame);
    app.update();
    app.update();
    assert_eq!(shown(&mut app), ["Region locked"]);
}

#[test]
fn leaving_the_state_removes_its_toasts() {
    let mut app = toast_app(AppState::InGame);
    notify(&mut app, "Power on", 5.0);
    app.update();
    assert_eq!(shown(&mut app), ["Power on"]);
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::LoadingRegion);
    app.update();
    let mut nodes = app.world_mut().query::<&ToastNode>();
    assert_eq!(nodes.iter(app.world()).count(), 0, "nodes despawn with their state");
    assert!(app.world().resource::<Notifications>().0.visible.is_empty());
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::InGame);
    app.update();
    app.update();
    assert!(shown(&mut app).is_empty(), "a hidden toast is not shown again");
}

#[test]
fn toasts_fade_in() {
    let mut app = toast_app(AppState::InGame);
    notify(&mut app, "Hello", 4.0);
    app.update();
    app.update();
    let mut colors = app.world_mut().query_filtered::<&BackgroundColor, With<ToastNode>>();
    let alpha = colors.single(app.world()).map(|color| color.0.alpha()).expect("one toast");
    assert!(alpha > 0.0 && alpha <= PANEL.alpha() + 1e-6, "{alpha}");
}
