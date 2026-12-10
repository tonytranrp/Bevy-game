//! On-screen notifications ("toasts"): the one handler of `ShowNotification` (contract C3).
//!
//! - Where: the top-right corner, newest on top, at most `max_visible` at once; the rest wait in
//!   a queue (`queue_capacity`, overflow policy from `assets/config/ui.ron`).
//! - When: shown while the main menu (`AppState::MainMenu`) or the game (`AppState::InGame`,
//!   playing or paused) is on screen. During loading screens (Boot, entering the world,
//!   entering a region) notifications wait in the queue and appear when the next screen starts.
//! - Time: real time (`Time<Real>`), so a toast keeps counting while the game is paused.
//! - Scope: toast nodes carry `DespawnOnExit` of the state they were shown in; leaving that state
//!   removes them (they are not re-shown), waiting ones stay queued.
//!
//! `UiTuning` is always present: `sdk::assets` installs the file or its fallback.
//!
//! `stack.rs` is the pure model (queue, ages, fades); this file feeds it and mirrors it into UI.

pub mod stack;
#[cfg(test)]
mod tests;

use bevy::prelude::*;

use crate::events::messages::ui::ShowNotification;
use crate::scene::ui::theme::{CREAM, PANEL, PANEL_BORDER};
use crate::sdk::assets::ui_tuning::UiTuning;
use crate::sdk::schedule::{AppState, GameSet};

use stack::{Rejected, ToastStack};

/// Toasts draw above menus and the HUD (layering, not tuning).
const TOAST_Z: i32 = 50;

/// The toasts: waiting and visible. Lives for the whole app.
#[derive(Resource, Debug, Default)]
pub struct Notifications(pub ToastStack);

/// Root node of the toast column (one per showing state).
#[derive(Component, Debug)]
pub struct ToastColumn;

/// A toast's UI node; the id of its [`stack::Toast`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToastNode(pub u64);

/// True in the states where notifications are on screen.
pub fn showing(state: AppState) -> bool {
    matches!(state, AppState::MainMenu | AppState::InGame)
}

/// Adds the notification queue, its handler and the toast column of the showing states.
pub fn plugin(app: &mut App) {
    app.init_resource::<Notifications>()
        .add_systems(OnEnter(AppState::MainMenu), spawn_column(AppState::MainMenu))
        .add_systems(OnEnter(AppState::InGame), spawn_column(AppState::InGame))
        .add_systems(OnExit(AppState::MainMenu), hide_visible)
        .add_systems(OnExit(AppState::InGame), hide_visible)
        .add_systems(
            Update,
            (
                queue_notifications,
                (advance_toasts, sync_toast_nodes).chain().run_if(|state: Res<State<AppState>>| showing(*state.get())),
            )
                .chain()
                .in_set(GameSet::Presentation),
        );
}

/// The single handler of `ShowNotification`: queues every request (in every state).
fn queue_notifications(
    mut requests: MessageReader<ShowNotification>,
    tuning: Res<UiTuning>,
    mut notifications: ResMut<Notifications>,
) {
    for request in requests.read() {
        match notifications.0.push(&request.text, request.seconds, &tuning.notifications) {
            Ok(_) => debug!("notification queued: {:?}", request.text),
            Err(Rejected::EmptyText) => warn!("empty notification ignored"),
            Err(Rejected::QueueFull) => warn!("notification queue full, dropped: {:?}", request.text),
        }
    }
}

/// Ages the visible toasts by real time and lets waiting ones in.
fn advance_toasts(time: Res<Time<Real>>, tuning: Res<UiTuning>, mut notifications: ResMut<Notifications>) {
    notifications.0.advance(time.delta_secs(), &tuning.notifications);
}

/// `OnEnter` of a showing state: the (empty) toast column, scoped to that state.
fn spawn_column(state: AppState) -> impl Fn(Commands, Res<UiTuning>) {
    move |mut commands: Commands, tuning: Res<UiTuning>| {
        let n = &tuning.notifications;
        commands.spawn((
            Name::new("Notifications"),
            ToastColumn,
            crate::scene::ui::scale::UiScaleRoot,
            Node {
                position_type: PositionType::Absolute,
                top: px(n.top_px),
                right: px(n.right_px),
                width: px(n.width_px),
                flex_direction: FlexDirection::Column,
                row_gap: px(n.gap_px),
                ..default()
            },
            // Above menus and the HUD.
            GlobalZIndex(TOAST_Z),
            Pickable::IGNORE,
            DespawnOnExit(state),
        ));
    }
}

/// Leaving a showing state: its toast nodes despawn with the column; forget them in the stack.
fn hide_visible(mut notifications: ResMut<Notifications>) {
    notifications.0.clear_visible();
}

/// Mirrors the stack into UI nodes: spawns new toasts (newest first in the column), despawns
/// expired ones and sets every toast's opacity.
fn sync_toast_nodes(
    mut commands: Commands,
    notifications: Res<Notifications>,
    tuning: Res<UiTuning>,
    columns: Query<Entity, With<ToastColumn>>,
    mut nodes: Query<(Entity, &ToastNode, &mut BackgroundColor, &mut BorderColor, &Children)>,
    mut texts: Query<&mut TextColor>,
) {
    let Ok(column) = columns.single() else { return };
    let n = &tuning.notifications;
    let stack = &notifications.0;

    let mut shown = Vec::new();
    for (entity, node, mut background, mut border, children) in &mut nodes {
        let Some(toast) = stack.visible.iter().find(|toast| toast.id == node.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        shown.push(node.0);
        let alpha = toast.alpha(n.fade_in_secs, n.fade_out_secs);
        background.0 = PANEL.with_alpha(PANEL.alpha() * alpha);
        border.set_all(PANEL_BORDER.with_alpha(PANEL_BORDER.alpha() * alpha));
        for child in children.iter() {
            if let Ok(mut color) = texts.get_mut(child) {
                color.0 = CREAM.with_alpha(alpha);
            }
        }
    }

    for toast in stack.visible.iter().filter(|toast| !shown.contains(&toast.id)) {
        let node = commands
            .spawn((
                Name::new("Notification"),
                ToastNode(toast.id),
                Node {
                    padding: UiRect::axes(px(n.padding_x_px), px(n.padding_y_px)),
                    border: UiRect::all(px(n.border_px)),
                    border_radius: BorderRadius::all(px(n.radius_px)),
                    ..default()
                },
                BackgroundColor(PANEL.with_alpha(0.0)),
                BorderColor::all(PANEL_BORDER.with_alpha(0.0)),
                Pickable::IGNORE,
                children![(
                    Text::new(toast.text.clone()),
                    TextFont { font_size: FontSize::Px(n.font_px), ..default() },
                    TextColor(CREAM.with_alpha(0.0)),
                )],
            ))
            .id();
        // Newest on top: insert at the front of the column.
        commands.entity(column).insert_children(0, &[node]);
    }
}
