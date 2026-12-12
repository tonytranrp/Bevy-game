//! Pause screen: shown while `GameState::Paused`. Buttons only send requests; `logic/state`, `logic/settings`
//! and `logic/save` decide what actually happens.
//!
//! Three panels in one body ([`PausePanel`], rebuilt when it changes): the main buttons, SETTINGS (every
//! registered settings field with its live value, cycled with `ChangeSettingRequested`, `pause_settings.rs`) and
//! SAVE GAME (the save slots, saved with `SaveGameRequested`, `pause_saves.rs`). The whole screen follows the
//! accessibility text scale (`UiScaleRoot`).

use bevy::{
    prelude::*,
    ui_widgets::{Activate, observe},
};

use crate::events::messages::{
    app::{QuitRequested, ResumeRequested, ReturnToMenuRequested},
    ui::{MenuId, MenuOpened},
};
use crate::scene::ui::menus::report_closed;
use crate::scene::ui::scale::UiScaleRoot;
use crate::scene::ui::widgets::button::button;
use crate::sdk::assets::handles::ui::UiFonts;
use crate::sdk::assets::ui_tuning::UiTuning;
use crate::sdk::schedule::{GameSet, GameState};

use super::{pause_saves, pause_settings};

/// Which panel the pause screen shows.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PausePanel {
    #[default]
    Main,
    Settings,
    Saves,
}

/// The container the current panel is built into.
#[derive(Component, Debug)]
pub struct PauseBody;

pub fn plugin(app: &mut App) {
    app.init_resource::<PausePanel>()
        .add_systems(OnEnter(GameState::Paused), (reset_panel, open_pause_menu).chain())
        .add_systems(OnExit(GameState::Paused), report_closed(MenuId::Pause))
        .add_systems(Update, build_panel.in_set(GameSet::Presentation).run_if(in_state(GameState::Paused)))
        .add_plugins((pause_settings::plugin, pause_saves::plugin));
    #[cfg(feature = "dev")]
    app.add_plugins(super::pause_dev::plugin);
}

fn reset_panel(mut panel: ResMut<PausePanel>) {
    panel.set_if_neq(PausePanel::Main);
}

fn open_pause_menu(mut commands: Commands, mut opened: MessageWriter<MenuOpened>) {
    commands.spawn((
        Name::new("Pause menu"),
        UiScaleRoot,
        DespawnOnExit(GameState::Paused),
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        GlobalZIndex(10),
        children![(
            PauseBody,
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(14),
                ..default()
            },
        )],
    ));
    opened.write(MenuOpened { menu: MenuId::Pause });
}

/// A button that switches the panel.
fn panel_button(label: &'static str, font: TextFont, to: PausePanel) -> impl Bundle {
    (
        button(label, font),
        observe(move |_: On<Activate>, mut panel: ResMut<PausePanel>| {
            panel.set_if_neq(to);
        }),
    )
}

/// Rebuilds the body when the panel changed or the screen just opened.
fn build_panel(
    mut commands: Commands,
    panel: Res<PausePanel>,
    bodies: Query<Entity, Added<PauseBody>>,
    all_bodies: Query<Entity, With<PauseBody>>,
    fonts: Res<UiFonts>,
    tuning: Res<UiTuning>,
) {
    let fresh: Vec<Entity> = bodies.iter().collect();
    let targets: Vec<Entity> = if panel.is_changed() { all_bodies.iter().collect() } else { fresh };
    for body in targets {
        commands.entity(body).despawn_related::<Children>();
        let text = &tuning.text;
        match *panel {
            PausePanel::Main => {
                commands.entity(body).with_children(|parent| {
                    parent.spawn((Text::new("PAUSED"), fonts.display(text.pause_title)));
                    parent.spawn((
                        button("RESUME", fonts.display(text.pause_button)),
                        observe(|_: On<Activate>, mut resume: MessageWriter<ResumeRequested>| {
                            resume.write(ResumeRequested);
                        }),
                    ));
                    parent.spawn(panel_button("SETTINGS", fonts.display(text.pause_button), PausePanel::Settings));
                    parent.spawn(panel_button("SAVE GAME", fonts.display(text.pause_button), PausePanel::Saves));
                    parent.spawn((
                        button("MAIN MENU", fonts.display(text.pause_button)),
                        observe(|_: On<Activate>, mut to_menu: MessageWriter<ReturnToMenuRequested>| {
                            to_menu.write(ReturnToMenuRequested);
                        }),
                    ));
                    parent.spawn((
                        button("QUIT", fonts.display(text.pause_button)),
                        observe(|_: On<Activate>, mut quit: MessageWriter<QuitRequested>| {
                            quit.write(QuitRequested);
                        }),
                    ));
                    parent.spawn((
                        Text::new("Esc to resume"),
                        TextFont { font_size: FontSize::Px(text.pause_hint), ..default() },
                        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.7)),
                    ));
                });
            }
            PausePanel::Settings => {
                pause_settings::spawn_panel(&mut commands, body, &fonts, &tuning);
                commands.entity(body).with_child(panel_button(
                    "BACK",
                    fonts.display(text.pause_button),
                    PausePanel::Main,
                ));
            }
            PausePanel::Saves => {
                pause_saves::spawn_panel(&mut commands, body, &fonts, &tuning);
                commands.entity(body).with_child(panel_button(
                    "BACK",
                    fonts.display(text.pause_button),
                    PausePanel::Main,
                ));
            }
        }
    }
}
