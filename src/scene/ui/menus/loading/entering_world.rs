//! "Entering the world" (`AppState::LoadingGame`, and `AppState::LoadingRegion` for travel): a card at the bottom with the
//! title, percent, progress bar and the default controls as key chips.
//! The valley scene behind it comes later (`MenuSceneAssets`); for now a gradient.

use bevy::prelude::*;

use crate::events::messages::ui::{MenuClosed, MenuId, MenuOpened};
use crate::logic::loading::ascii_only;
use crate::scene::ui::theme::{
    CHIP, CHIP_TEXT, CREAM_BRIGHT, FOREST, FOREST_DEEP, FOREST_TOP, KEYCAP, KEYCAP_TEXT, LEAF_LIGHT, PANEL,
    PANEL_BORDER, PANEL_SHADOW,
};
use crate::scene::ui::widgets::display_text::{default_font, display_text};
use crate::sdk::input::default_gameplay_prompts;
use crate::sdk::schedule::AppState;

use super::progress_bar::{LoadingText, progress_track};
use super::veil::loading_veil;

/// Display-font title: letters and spaces only.
const TITLE: &str = "ENTERING THE WORLD";

/// Card layout (px, Design 1280x720).
const CARD_BOTTOM: f32 = 56.0;
const CARD_WIDTH: f32 = 700.0;
const CARD_PADDING_X: f32 = 32.0;
const CARD_PADDING_Y: f32 = 26.0;
const CARD_GAP: f32 = 18.0;
const CARD_RADIUS: f32 = 20.0;
const CARD_SHADOW_Y: f32 = 18.0;
const CARD_SHADOW_BLUR: f32 = 50.0;
const CHIP_GAP: f32 = 10.0;
const CHIP_INNER_GAP: f32 = 8.0;
const CHIP_PADDING_X: f32 = 10.0;
const CHIP_PADDING_Y: f32 = 6.0;
const CHIP_RADIUS: f32 = 8.0;
const KEYCAP_PADDING_X: f32 = 7.0;
const KEYCAP_PADDING_Y: f32 = 2.0;
const KEYCAP_RADIUS: f32 = 5.0;
/// Text sizes (px).
const TITLE_PX: f32 = 28.0;
const PERCENT_PX: f32 = 16.0;
const CHIP_PX: f32 = 13.0;

/// The states that show this card: the first entry and travel between regions (its headline names the
/// region being entered).
const SHOWN_IN: [AppState; 2] = [AppState::LoadingGame, AppState::LoadingRegion];

pub(super) fn plugin(app: &mut App) {
    for state in SHOWN_IN {
        app.add_systems(OnEnter(state), open_entering_world)
            .add_systems(OnExit(state), report_closed);
    }
}

fn open_entering_world(mut commands: Commands, state: Res<State<AppState>>, mut opened: MessageWriter<MenuOpened>) {
    let scoped = DespawnOnExit(*state.get());

    commands.spawn((
        Name::new("Entering the world camera"),
        Camera2d,
        Camera {
            clear_color: ClearColorConfig::Custom(FOREST),
            ..default()
        },
        scoped.clone(),
    ));

    let card = commands
        .spawn((
            Name::new("Entering the world card"),
            Node {
                width: px(CARD_WIDTH),
                flex_direction: FlexDirection::Column,
                row_gap: px(CARD_GAP),
                padding: UiRect::axes(px(CARD_PADDING_X), px(CARD_PADDING_Y)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(CARD_RADIUS)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(PANEL_BORDER),
            BoxShadow::new(PANEL_SHADOW, px(0), px(CARD_SHADOW_Y), px(0), px(CARD_SHADOW_BLUR)),
            children![
                (
                    Name::new("Title row"),
                    Node {
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Baseline,
                        ..default()
                    },
                    children![
                        display_text(TITLE, TITLE_PX, CREAM_BRIGHT),
                        (LoadingText::Percent, Text::new("0%"), default_font(PERCENT_PX), TextColor(LEAF_LIGHT)),
                    ],
                ),
                progress_track(CARD_WIDTH - 2.0 * CARD_PADDING_X),
            ],
        ))
        .id();

    let chips = commands
        .spawn((
            Name::new("Controls"),
            Node {
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(CHIP_GAP),
                row_gap: px(CHIP_GAP),
                ..default()
            },
            ChildOf(card),
        ))
        .id();
    for (action, keys) in default_gameplay_prompts() {
        commands.spawn((key_chip(action, &keys), ChildOf(chips)));
    }

    commands
        .spawn((
            Name::new("Entering the world"),
            scoped.clone(),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::End,
                align_items: AlignItems::Center,
                padding: UiRect::bottom(px(CARD_BOTTOM)),
                ..default()
            },
            BackgroundGradient::from(LinearGradient::to_bottom(vec![
                FOREST_TOP.into(),
                FOREST.into(),
                FOREST_DEEP.into(),
            ])),
        ))
        .add_child(card);

    commands.spawn((loading_veil(), scoped));
    opened.write(MenuOpened { menu: MenuId::Loading });
}

/// One control reminder: keycap with the keys, then the action name.
fn key_chip(action: &'static str, keys: &str) -> impl Bundle {
    (
        Name::new(format!("Chip {action}")),
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(CHIP_INNER_GAP),
            padding: UiRect::axes(px(CHIP_PADDING_X), px(CHIP_PADDING_Y)),
            border_radius: BorderRadius::all(px(CHIP_RADIUS)),
            ..default()
        },
        BackgroundColor(CHIP),
        children![
            (
                Node {
                    padding: UiRect::axes(px(KEYCAP_PADDING_X), px(KEYCAP_PADDING_Y)),
                    border_radius: BorderRadius::all(px(KEYCAP_RADIUS)),
                    ..default()
                },
                BackgroundColor(KEYCAP),
                children![(Text::new(ascii_only(keys)), default_font(CHIP_PX), TextColor(KEYCAP_TEXT))],
            ),
            (Text::new(ascii_only(action)), default_font(CHIP_PX), TextColor(CHIP_TEXT)),
        ],
    )
}

fn report_closed(mut closed: MessageWriter<MenuClosed>) {
    closed.write(MenuClosed { menu: MenuId::Loading });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::ui::widgets::display_text::display_safe;

    #[test]
    fn title_fits_the_display_font() {
        assert!(display_safe(TITLE));
    }
}
