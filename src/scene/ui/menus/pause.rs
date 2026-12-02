//! Pause screen: shown while `GameState::Paused`. Buttons only send requests;
//! `logic/state` decides what actually happens.

use bevy::{prelude::*, ui_widgets::{Activate, observe}};

use crate::events::messages::{
    app::{QuitRequested, ResumeRequested},
    ui::{MenuClosed, MenuId, MenuOpened},
};
use crate::scene::ui::widgets::button::button;
use crate::sdk::schedule::GameState;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(GameState::Paused), open_pause_menu)
        .add_systems(OnExit(GameState::Paused), report_closed);
}

fn open_pause_menu(mut commands: Commands, mut opened: MessageWriter<MenuOpened>) {
    commands.spawn((
        Name::new("Pause menu"),
        DespawnOnExit(GameState::Paused),
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(14),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        GlobalZIndex(10),
        children![
            (
                Text::new("Paused"),
                TextFont {
                    font_size: FontSize::Px(42.0),
                    ..default()
                },
            ),
            (
                button("Resume"),
                observe(|_: On<Activate>, mut resume: MessageWriter<ResumeRequested>| {
                    resume.write(ResumeRequested);
                }),
            ),
            (
                button("Quit"),
                observe(|_: On<Activate>, mut quit: MessageWriter<QuitRequested>| {
                    quit.write(QuitRequested);
                }),
            ),
            (
                Text::new("Esc to resume"),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::srgba(1.0, 1.0, 1.0, 0.7)),
            ),
        ],
    ));
    opened.write(MenuOpened { menu: MenuId::Pause });
}

fn report_closed(mut closed: MessageWriter<MenuClosed>) {
    closed.write(MenuClosed { menu: MenuId::Pause });
}
