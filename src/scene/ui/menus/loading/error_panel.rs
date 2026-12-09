//! The loading error panel: shown when a stage is blocked, with Retry / Skip (only
//! when the stage may be skipped) / Quit. Buttons only send orders; `logic/loading`
//! (retry, skip) and `logic/state` (quit) decide. Keyboard and gamepad go through
//! the `LoadingInput` context in `logic/loading`, so the panel needs no pointer.

use bevy::{
    prelude::*,
    ui_widgets::{Activate, observe},
};

use crate::events::messages::{
    app::QuitRequested,
    loading::{
        LoadingRetryRequested, LoadingSkipRequested, LoadingStageFailed, LoadingStageRetrying,
        LoadingStageSkipped, LoadingStageStarted, StageFailure,
    },
    ui::{MenuClosed, MenuId, MenuOpened},
};
use crate::logic::loading::{LoadingProgress, LoadingStageState, ascii_only};
use crate::scene::ui::theme::{CREAM, CREAM_BRIGHT, ERROR_ACCENT, ERROR_PANEL, MUTED};
use crate::scene::ui::widgets::{
    button::button_sized,
    display_text::{default_font, display_text},
};
use crate::sdk::assets::handles::ui::UiFonts;
use crate::sdk::assets::plan::LoadingScreenId;
use crate::sdk::input::{BindingProfile, loading_prompts_for};
use crate::sdk::schedule::{AppState, GameSet};

use super::in_loading_screen;

/// Display-font title (letters and spaces only).
const TITLE: &str = "LOADING PROBLEM";
const RETRY: &str = "RETRY";
const SKIP: &str = "SKIP";
const QUIT: &str = "QUIT";
/// Panel width (px).
const PANEL_WIDTH: f32 = 440.0;
/// Boot screen: distance from the right and top edge (px). The left column (title,
/// bar, checklist) stays readable; the panel covers the character, which cannot
/// finish while a stage is blocked anyway.
const BOOT_RIGHT: f32 = 96.0;
const BOOT_TOP: f32 = 190.0;
/// "Entering the world": distance from the top edge (px), centred, above the card.
const ENTERING_TOP: f32 = 80.0;
const PANEL_GAP: f32 = 12.0;
const PANEL_PADDING: f32 = 18.0;
const PANEL_RADIUS: f32 = 12.0;
const TITLE_PX: f32 = 18.0;
const BODY_PX: f32 = 14.0;
const HINT_PX: f32 = 12.0;
const BUTTON_PX: f32 = 18.0;
const BUTTON_WIDTH: f32 = 130.0;
/// Above the loading screen, below the veil.
const PANEL_Z: i32 = 20;

/// The open error panel, for the blocked stage entity `stage`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ErrorPanel {
    pub stage: Entity,
    /// The loading plan is invalid: only Quit, and the panel never closes.
    pub fatal: bool,
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(report_panel_closed).add_systems(
        Update,
        (close_error_panel, open_error_panel)
            .chain()
            .in_set(GameSet::Presentation)
            .run_if(in_loading_screen),
    );
}

/// Pure: the panel's body text, printable ASCII.
pub(super) fn error_body(label: &str, failure: StageFailure, first_error: Option<&str>) -> String {
    let text = match failure {
        StageFailure::AssetsFailed { failed } => {
            let files = if failed == 1 { "file" } else { "files" };
            match first_error {
                Some(error) if !error.is_empty() => format!("{label}: {failed} {files} failed. {error}"),
                _ => format!("{label}: {failed} {files} failed."),
            }
        }
        StageFailure::Stalled { secs } => format!("{label}: no progress for {secs:.0} s."),
        StageFailure::MissingInput => format!("{label}: something it needs did not load."),
        StageFailure::InvalidPlan => "The loading plan is invalid.".to_owned(),
    };
    ascii_only(&text)
}

/// Pure: "Enter retry   S skip   Esc quit" from `(action, keys)` prompts, keeping only
/// the actions the panel offers.
pub(super) fn key_hint(prompts: &[(&'static str, String)], can_retry: bool, can_skip: bool) -> String {
    prompts
        .iter()
        .filter(|(action, keys)| {
            !keys.is_empty()
                && match *action {
                    "Retry" => can_retry,
                    "Skip" => can_skip,
                    _ => true,
                }
        })
        .map(|(action, keys)| format!("{} {}", ascii_only(keys), action.to_lowercase()))
        .collect::<Vec<_>>()
        .join("   ")
}

fn panel_node(screen: Option<LoadingScreenId>) -> Node {
    let base = Node {
        position_type: PositionType::Absolute,
        width: px(PANEL_WIDTH),
        flex_direction: FlexDirection::Column,
        row_gap: px(PANEL_GAP),
        padding: UiRect::all(px(PANEL_PADDING)),
        border: UiRect::all(px(1)),
        border_radius: BorderRadius::all(px(PANEL_RADIUS)),
        ..default()
    };
    match screen {
        Some(LoadingScreenId::EnteringWorld | LoadingScreenId::EnteringRegion) => Node {
            left: percent(50),
            margin: UiRect::left(px(-PANEL_WIDTH / 2.0)),
            top: px(ENTERING_TOP),
            ..base
        },
        _ => Node {
            right: px(BOOT_RIGHT),
            top: px(BOOT_TOP),
            ..base
        },
    }
}

fn open_error_panel(
    mut commands: Commands,
    mut failed: MessageReader<LoadingStageFailed>,
    progress: Option<Res<LoadingProgress>>,
    stages: Query<&LoadingStageState>,
    fonts: Option<Res<UiFonts>>,
    app_state: Res<State<AppState>>,
    panels: Query<(Entity, &ErrorPanel)>,
    profile: Res<BindingProfile>,
    mut opened: MessageWriter<MenuOpened>,
) {
    let Some(failure) = failed.read().last() else { return };
    if panels.iter().any(|(_, panel)| panel.stage == failure.stage) {
        return;
    }
    for (entity, _) in &panels {
        commands.entity(entity).despawn();
    }

    let blocked = progress
        .as_ref()
        .and_then(|progress| progress.blocked.as_ref())
        .filter(|blocked| blocked.stage == failure.stage);
    let label = blocked.map(|blocked| blocked.label.clone()).or_else(|| {
        stages.get(failure.stage).ok().map(|stage| stage.label.clone())
    });
    let body = error_body(
        label.as_deref().unwrap_or(&failure.id),
        failure.failure,
        blocked.and_then(|blocked| blocked.first_error.as_deref()),
    );
    let fatal = failure.failure == StageFailure::InvalidPlan;
    let can_retry = !fatal;
    let can_skip = failure.can_skip && !fatal;
    let stage = failure.stage;
    let hint = key_hint(&loading_prompts_for(&profile), can_retry, can_skip);
    let button_font = || fonts.as_ref().map_or_else(|| default_font(BUTTON_PX), |f| f.display(BUTTON_PX));

    let panel = commands
        .spawn((
            Name::new("Loading error"),
            ErrorPanel { stage, fatal },
            panel_node(progress.as_ref().map(|progress| progress.screen)),
            BackgroundColor(ERROR_PANEL),
            BorderColor::all(ERROR_ACCENT),
            GlobalZIndex(PANEL_Z),
            DespawnOnExit(*app_state.get()),
        ))
        .id();
    commands.entity(panel).with_children(|parent| {
        // The display font may be the very thing that failed: then use the default font.
        if fonts.is_some() {
            parent.spawn(display_text(TITLE, TITLE_PX, CREAM_BRIGHT));
        } else {
            parent.spawn((Text::new(TITLE), default_font(TITLE_PX), TextColor(CREAM_BRIGHT)));
        }
        parent.spawn((Text::new(body), default_font(BODY_PX), TextColor(CREAM)));
        parent
            .spawn((
                Name::new("Error buttons"),
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(PANEL_GAP),
                    ..default()
                },
            ))
            .with_children(|buttons| {
                if can_retry {
                    buttons.spawn((
                        button_sized(RETRY, button_font(), BUTTON_WIDTH),
                        observe(move |_: On<Activate>, mut retry: MessageWriter<LoadingRetryRequested>| {
                            retry.write(LoadingRetryRequested { stage });
                        }),
                    ));
                }
                if can_skip {
                    buttons.spawn((
                        button_sized(SKIP, button_font(), BUTTON_WIDTH),
                        observe(move |_: On<Activate>, mut skip: MessageWriter<LoadingSkipRequested>| {
                            skip.write(LoadingSkipRequested { stage });
                        }),
                    ));
                }
                buttons.spawn((
                    button_sized(QUIT, button_font(), BUTTON_WIDTH),
                    observe(|_: On<Activate>, mut quit: MessageWriter<QuitRequested>| {
                        quit.write(QuitRequested);
                    }),
                ));
            });
        if !hint.is_empty() {
            parent.spawn((Text::new(hint), default_font(HINT_PX), TextColor(MUTED)));
        }
    });
    opened.write(MenuOpened { menu: MenuId::LoadingError });
}

/// Every way a panel goes away (resolved, replaced by another stage's panel, its loading state
/// ends) reports `MenuClosed`, so `MenuOpened` / `MenuClosed` always pair up.
fn report_panel_closed(_despawned: On<Despawn<ErrorPanel>>, mut closed: MessageWriter<MenuClosed>) {
    closed.write(MenuClosed { menu: MenuId::LoadingError });
}

/// Closes the panel when its stage retries, is skipped or starts again, or when
/// nothing is blocked any more.
fn close_error_panel(
    mut commands: Commands,
    mut retrying: MessageReader<LoadingStageRetrying>,
    mut skipped: MessageReader<LoadingStageSkipped>,
    mut started: MessageReader<LoadingStageStarted>,
    progress: Option<Res<LoadingProgress>>,
    panels: Query<(Entity, &ErrorPanel)>,
) {
    let mut resumed: Vec<Entity> = retrying.read().map(|message| message.stage).collect();
    resumed.extend(skipped.read().map(|message| message.stage));
    resumed.extend(started.read().map(|message| message.stage));
    let nothing_blocked = progress.as_ref().is_some_and(|progress| progress.blocked.is_none());

    for (entity, panel) in &panels {
        if panel.fatal || !(resumed.contains(&panel.stage) || nothing_blocked) {
            continue;
        }
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::ui::widgets::display_text::display_safe;

    #[test]
    fn panel_texts_fit_their_fonts() {
        for text in [TITLE, RETRY, SKIP, QUIT] {
            assert!(display_safe(text), "{text:?}");
        }
        let body = error_body(
            "Armour parts",
            StageFailure::AssetsFailed { failed: 2 },
            Some("Left_03_Elbow.gltf: file not found"),
        );
        assert_eq!(body, "Armour parts: 2 files failed. Left_03_Elbow.gltf: file not found");
        assert_eq!(
            error_body("Armour parts", StageFailure::Stalled { secs: 30.0 }, None),
            "Armour parts: no progress for 30 s."
        );
        assert!(error_body("Br\u{fc}cke", StageFailure::MissingInput, None).is_ascii());
    }

    #[test]
    fn every_panel_despawn_reports_menu_closed() {
        use bevy::ecs::message::MessageCursor;
        let mut app = App::new();
        app.add_message::<MenuClosed>().add_observer(report_panel_closed);
        let stage = app.world_mut().spawn_empty().id();
        let first = app.world_mut().spawn(ErrorPanel { stage, fatal: false }).id();
        let second = app.world_mut().spawn(ErrorPanel { stage, fatal: true }).id();
        app.world_mut().despawn(first);
        app.world_mut().despawn(second);
        let mut cursor = MessageCursor::<MenuClosed>::default();
        let closed: Vec<MenuId> = cursor.read(app.world().resource::<Messages<MenuClosed>>()).map(|closed| closed.menu).collect();
        assert_eq!(closed, [MenuId::LoadingError, MenuId::LoadingError]);
    }

    #[test]
    fn key_hint_lists_only_offered_actions() {
        let prompts = vec![
            ("Retry", "Enter".to_owned()),
            ("Skip", "S".to_owned()),
            ("Quit", "Esc".to_owned()),
        ];
        assert_eq!(key_hint(&prompts, true, true), "Enter retry   S skip   Esc quit");
        assert_eq!(key_hint(&prompts, true, false), "Enter retry   Esc quit");
        assert_eq!(key_hint(&prompts, false, false), "Esc quit");
    }
}
