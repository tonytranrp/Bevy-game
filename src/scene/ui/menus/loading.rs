//! Loading screen for `Boot` (menu assets) and `LoadingGame` (level assets).
//! It has its own 2D camera because no 3D scene exists while loading.

use bevy::prelude::*;

use crate::events::messages::ui::{MenuClosed, MenuId, MenuOpened};
use crate::sdk::assets::handles::ui::UiFonts;
use crate::sdk::schedule::{AppState, GameSet};

const BAR_WIDTH: f32 = 320.0;
/// Width of the sliding highlight, as a fraction of the bar.
const SLIDER_FRACTION: f32 = 0.3;

#[derive(Component, Debug)]
struct LoadingSlider;

pub fn plugin(app: &mut App) {
    for (state, caption) in [(AppState::Boot, "Starting up"), (AppState::LoadingGame, "Entering the world")] {
        app.add_systems(
            OnEnter(state),
            move |commands: Commands, fonts: Option<Res<UiFonts>>, opened: MessageWriter<MenuOpened>| {
                // Fonts are still loading during Boot: fall back to the default font then.
                let title = fonts.map_or_else(
                    || TextFont { font_size: FontSize::Px(28.0), ..default() },
                    |f| f.display(40.0),
                );
                open_loading_screen(commands, opened, state, caption, title);
            },
        )
        .add_systems(OnExit(state), report_closed);
    }
    app.add_systems(
        Update,
        animate_slider
            .in_set(GameSet::Presentation)
            .run_if(in_state(AppState::Boot).or_else(in_state(AppState::LoadingGame))),
    );
}

fn open_loading_screen(
    mut commands: Commands,
    mut opened: MessageWriter<MenuOpened>,
    state: AppState,
    caption: &'static str,
    title_font: TextFont,
) {
    commands.spawn((Name::new("Loading camera"), Camera2d, DespawnOnExit(state)));
    commands.spawn((
        Name::new("Loading screen"),
        DespawnOnExit(state),
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(16),
            ..default()
        },
        BackgroundColor(Color::srgb(0.035, 0.04, 0.055)),
        children![
            (Text::new("L O A D I N G"), title_font),
            (
                Text::new(caption),
                TextFont { font_size: FontSize::Px(14.0), ..default() },
                TextColor(Color::srgba(1.0, 1.0, 1.0, 0.55)),
            ),
            (
                Node {
                    width: px(BAR_WIDTH),
                    height: px(3),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
                children![(
                    LoadingSlider,
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(BAR_WIDTH * SLIDER_FRACTION),
                        height: percent(100),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.92, 0.3, 0.27)),
                )],
            ),
        ],
    ));
    opened.write(MenuOpened { menu: MenuId::Loading });
}

/// Indeterminate progress: a highlight sliding across the bar.
fn animate_slider(time: Res<Time<Real>>, mut sliders: Query<&mut Node, With<LoadingSlider>>) {
    let travel = BAR_WIDTH * (1.0 + SLIDER_FRACTION);
    let x = (time.elapsed_secs() * 260.0) % travel - BAR_WIDTH * SLIDER_FRACTION;
    for mut node in &mut sliders {
        node.left = px(x);
    }
}

fn report_closed(mut closed: MessageWriter<MenuClosed>) {
    closed.write(MenuClosed { menu: MenuId::Loading });
}
