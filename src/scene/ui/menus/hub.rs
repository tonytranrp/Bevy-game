//! The hub / ready screen (lobby). Buttons only send requests; `logic/lobby` decides.
//!
//! The title, subtitle and version are the shared front-end elements: this layout only places
//! their spots. The lobby-only UI (buttons, status, key hints) is one fade group that rises in at
//! the end of the intro cinematic; its buttons stay disabled until `HubIntro::Ready`.
//!
//! Saves: Play continues the newest save (`logic/save/slots.rs`); a line under the status says which
//! ("Continue: slot <n>" or "New game") and, while a save is continued, NEW GAME sends `NewGameRequested`.

use bevy::{
    prelude::*,
    ui::InteractionDisabled,
    ui_widgets::{Activate, observe},
};

use crate::events::messages::{
    app::QuitRequested,
    lobby::ReadyToggleRequested,
    save::NewGameRequested,
    ui::{MenuId, MenuOpened},
};
use crate::logic::lobby::{LOCAL_SLOT, Lobby};
use crate::logic::save::slots::SaveSession;
use crate::scene::ui::frontend::{Spot, fade_group, hero_slot};
use crate::scene::ui::menus::report_closed;
use crate::scene::ui::theme::{DISABLED_TEXT, MUTED, SAGE};
use crate::scene::ui::widgets::button::button;
use crate::sdk::assets::frontend::{Group, UiHero};
use crate::sdk::assets::handles::ui::UiFonts;
use crate::sdk::schedule::{AppState, GameSet, HubIntro};

/// Layout (px, Design 1280x720).
const COLUMN_LEFT: f32 = 96.0;
const COLUMN_GAP: f32 = 14.0;
const SUBTITLE_GAP: f32 = 36.0;
const SETTINGS_GAP: f32 = 18.0;
const EDGE: f32 = 28.0;
/// Text sizes (px).
const TITLE_PX: f32 = 104.0;
const SUBTITLE_PX: f32 = 22.0;
const BUTTON_PX: f32 = 24.0;
const STATUS_PX: f32 = 16.0;
const SOON_PX: f32 = 16.0;
const HINT_PX: f32 = 13.0;
const VERSION_PX: f32 = 13.0;

#[derive(Component, Debug)]
struct ReadyButton;

#[derive(Component, Debug)]
struct LobbyStatus;

/// The "Continue: slot <n>" / "New game" line.
#[derive(Component, Debug)]
struct SaveChoice;

/// Shown only while a save is continued.
#[derive(Component, Debug)]
struct NewGameButton;

/// A lobby button: disabled until the intro is over.
#[derive(Component, Debug)]
struct LobbyButton;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::MainMenu), open_hub)
        .add_systems(OnEnter(HubIntro::Ready), enable_lobby_buttons)
        .add_systems(OnExit(AppState::MainMenu), report_closed(MenuId::Hub))
        .add_systems(
            Update,
            (
                show_lobby_state.run_if(resource_exists_and_changed::<Lobby>),
                show_save_choice.run_if(in_state(AppState::MainMenu).and_then(resource_exists::<SaveSession>)),
            )
                .in_set(GameSet::Presentation),
        );
}

fn text(value: &'static str, size: f32, color: Color) -> impl Bundle {
    (Text::new(value), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(color))
}

fn open_hub(mut commands: Commands, fonts: Res<UiFonts>, mut opened: MessageWriter<MenuOpened>) {
    commands.spawn((
        Name::new("Hub menu"),
        DespawnOnExit(AppState::MainMenu),
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            padding: UiRect::left(px(COLUMN_LEFT)),
            row_gap: px(COLUMN_GAP),
            ..default()
        },
        children![
            hero_slot(UiHero::Title, Spot::Lobby, TITLE_PX, Node::default()),
            hero_slot(
                UiHero::Subtitle,
                Spot::Lobby,
                SUBTITLE_PX,
                Node { margin: UiRect::bottom(px(SUBTITLE_GAP)), ..default() }
            ),
            (
                button("READY", fonts.display(BUTTON_PX)),
                ReadyButton,
                LobbyButton,
                InteractionDisabled,
                fade_group(Group::LobbyOnly),
                observe(|_: On<Activate>, mut ready: MessageWriter<ReadyToggleRequested>| {
                    ready.write(ReadyToggleRequested { slot: LOCAL_SLOT });
                }),
            ),
            (LobbyStatus, text("Press Ready when you are", STATUS_PX, SAGE), fade_group(Group::LobbyOnly)),
            (SaveChoice, text("New game", STATUS_PX, MUTED), fade_group(Group::LobbyOnly)),
            (
                button("NEW GAME", fonts.display(BUTTON_PX)),
                NewGameButton,
                LobbyButton,
                InteractionDisabled,
                fade_group(Group::LobbyOnly),
                observe(|_: On<Activate>, mut new_game: MessageWriter<NewGameRequested>| {
                    new_game.write(NewGameRequested);
                }),
            ),
            (
                Text::new("SETTINGS SOON"),
                fonts.display(SOON_PX),
                TextColor(DISABLED_TEXT),
                fade_group(Group::LobbyOnly),
                Node { margin: UiRect::top(px(SETTINGS_GAP)), ..default() },
            ),
            (
                button("QUIT", fonts.display(BUTTON_PX)),
                LobbyButton,
                InteractionDisabled,
                fade_group(Group::LobbyOnly),
                observe(|_: On<Activate>, mut quit: MessageWriter<QuitRequested>| {
                    quit.write(QuitRequested);
                }),
            ),
            (
                text("Enter / A  ready      Esc / B  cancel", HINT_PX, MUTED),
                fade_group(Group::LobbyOnly),
                Node { position_type: PositionType::Absolute, left: px(COLUMN_LEFT), bottom: px(EDGE), ..default() },
            ),
            hero_slot(
                UiHero::Version,
                Spot::Lobby,
                VERSION_PX,
                Node { position_type: PositionType::Absolute, right: px(EDGE), bottom: px(EDGE), ..default() }
            ),
        ],
    ));
    opened.write(MenuOpened { menu: MenuId::Hub });
}

/// The intro is over (or there was none): the buttons work.
fn enable_lobby_buttons(mut commands: Commands, buttons: Query<Entity, With<LobbyButton>>) {
    for button in &buttons {
        commands.entity(button).remove::<InteractionDisabled>();
    }
}

/// Which game Play starts: the continued save's slot, or a new game (NEW GAME only while a save is continued).
fn show_save_choice(
    session: Res<SaveSession>,
    choice: Query<Entity, With<SaveChoice>>,
    mut texts: Query<&mut Text>,
    mut buttons: Query<&mut Node, With<NewGameButton>>,
) {
    let line = session.continued_from.map_or_else(|| "New game".to_owned(), |slot| format!("Continue: slot {slot}"));
    for entity in &choice {
        if let Ok(mut text) = texts.get_mut(entity)
            && text.0 != line
        {
            text.0.clone_from(&line);
        }
    }
    let display = if session.continued_from.is_some() { Display::Flex } else { Display::None };
    for mut node in &mut buttons {
        if node.display != display {
            node.display = display;
        }
    }
}

fn show_lobby_state(
    lobby: Res<Lobby>,
    ready_buttons: Query<&Children, With<ReadyButton>>,
    mut texts: Query<&mut Text>,
    status: Query<Entity, With<LobbyStatus>>,
) {
    let ready = lobby.is_ready(LOCAL_SLOT);
    let label = if ready { "CANCEL" } else { "READY" };
    let line = match (ready, lobby.seconds_left()) {
        (true, Some(seconds)) => format!("Starting in {seconds}..."),
        (true, None) => "Waiting for other players...".to_owned(),
        (false, _) => "Press Ready when you are".to_owned(),
    };

    for children in &ready_buttons {
        let Some(&label_entity) = children.first() else { continue };
        if let Ok(mut text) = texts.get_mut(label_entity)
            && text.0 != label
        {
            label.clone_into(&mut text.0);
        }
    }
    for entity in &status {
        if let Ok(mut text) = texts.get_mut(entity)
            && text.0 != line
        {
            text.0.clone_from(&line);
        }
    }
}
