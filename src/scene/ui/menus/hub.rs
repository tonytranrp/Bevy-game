//! The hub / ready screen. Buttons only send requests; `logic/lobby` decides.

use bevy::{
    prelude::*,
    ui_widgets::{Activate, observe},
};

use crate::events::messages::{
    app::QuitRequested,
    lobby::ReadyToggleRequested,
    ui::{MenuClosed, MenuId, MenuOpened},
};
use crate::logic::lobby::{LOCAL_SLOT, Lobby};
use crate::scene::ui::widgets::button::button;
use crate::sdk::assets::handles::ui::UiFonts;
use crate::sdk::schedule::{AppState, GameSet};

/// Display-font text must be letters and spaces only (see `UiFonts`).
const TITLE: &str = "SENTINEL";
/// Spaced out by hand: Bevy text has no letter-spacing setting.
const SUBTITLE: &str = "C R I M S O N   S H A D O W";
const ACCENT: Color = Color::srgb(0.92, 0.3, 0.27);
const DIM: Color = Color::srgba(1.0, 1.0, 1.0, 0.55);

#[derive(Component, Debug)]
struct ReadyButton;

#[derive(Component, Debug)]
struct LobbyStatus;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::MainMenu), open_hub)
        .add_systems(OnExit(AppState::MainMenu), report_closed)
        .add_systems(
            Update,
            show_lobby_state
                .in_set(GameSet::Presentation)
                .run_if(resource_exists_and_changed::<Lobby>),
        );
}

fn text(value: &'static str, size: f32, color: Color) -> impl Bundle {
    (Text::new(value), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(color))
}

fn display(value: &'static str, font: TextFont, color: Color) -> impl Bundle {
    (Text::new(value), font, TextColor(color))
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
            padding: UiRect::left(px(96)),
            row_gap: px(14),
            ..default()
        },
        children![
            display(TITLE, fonts.display(104.0), Color::WHITE),
            (display(SUBTITLE, fonts.display(22.0), ACCENT), Node { margin: UiRect::bottom(px(36)), ..default() }),
            (
                button("READY", fonts.display(24.0)),
                ReadyButton,
                observe(|_: On<Activate>, mut ready: MessageWriter<ReadyToggleRequested>| {
                    ready.write(ReadyToggleRequested { slot: LOCAL_SLOT });
                }),
            ),
            (LobbyStatus, text("Press Ready when you are", 16.0, DIM)),
            (display("SETTINGS SOON", fonts.display(16.0), Color::srgba(1.0, 1.0, 1.0, 0.3)), Node {
                margin: UiRect::top(px(18)),
                ..default()
            }),
            (
                button("QUIT", fonts.display(24.0)),
                observe(|_: On<Activate>, mut quit: MessageWriter<QuitRequested>| {
                    quit.write(QuitRequested);
                }),
            ),
            (
                text("Enter / A  ready      Esc / B  cancel", 13.0, DIM),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(96),
                    bottom: px(28),
                    ..default()
                },
            ),
            (
                text(concat!("v", env!("CARGO_PKG_VERSION")), 13.0, DIM),
                Node {
                    position_type: PositionType::Absolute,
                    right: px(28),
                    bottom: px(28),
                    ..default()
                },
            ),
        ],
    ));
    opened.write(MenuOpened { menu: MenuId::Hub });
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
            text.0 = label.to_owned();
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

fn report_closed(mut closed: MessageWriter<MenuClosed>) {
    closed.write(MenuClosed { menu: MenuId::Hub });
}
