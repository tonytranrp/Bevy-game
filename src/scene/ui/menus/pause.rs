//! Pause screen: shown while `GameState::Paused`. Buttons only send requests;
//! `logic/state` decides what actually happens.

use bevy::{prelude::*, ui_widgets::{Activate, observe}};

use crate::events::messages::{
    app::{QuitRequested, ResumeRequested, ReturnToMenuRequested},
    ui::{MenuId, MenuOpened},
};
use crate::scene::ui::menus::report_closed;
use crate::scene::ui::widgets::button::button;
use crate::sdk::assets::handles::ui::UiFonts;
use crate::sdk::assets::ui_tuning::UiTuning;
use crate::sdk::schedule::GameState;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(GameState::Paused), open_pause_menu)
        .add_systems(OnExit(GameState::Paused), report_closed(MenuId::Pause));
}

fn open_pause_menu(mut commands: Commands, fonts: Res<UiFonts>, tuning: Res<UiTuning>, mut opened: MessageWriter<MenuOpened>) {
    let text = &tuning.text;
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
            (Text::new("PAUSED"), fonts.display(text.pause_title)),
            (
                button("RESUME", fonts.display(text.pause_button)),
                observe(|_: On<Activate>, mut resume: MessageWriter<ResumeRequested>| {
                    resume.write(ResumeRequested);
                }),
            ),
            (
                button("MAIN MENU", fonts.display(text.pause_button)),
                observe(|_: On<Activate>, mut to_menu: MessageWriter<ReturnToMenuRequested>| {
                    to_menu.write(ReturnToMenuRequested);
                }),
            ),
            (
                button("QUIT", fonts.display(text.pause_button)),
                observe(|_: On<Activate>, mut quit: MessageWriter<QuitRequested>| {
                    quit.write(QuitRequested);
                }),
            ),
            (
                Text::new("Esc to resume"),
                TextFont {
                    font_size: FontSize::Px(text.pause_hint),
                    ..default()
                },
                TextColor(Color::srgba(1.0, 1.0, 1.0, 0.7)),
            ),
        ],
    ));
    opened.write(MenuOpened { menu: MenuId::Pause });
}
