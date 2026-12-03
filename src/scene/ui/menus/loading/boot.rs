//! The boot loading screen (`AppState::Boot`): title, progress bar, item line and
//! stage checklist on the left; the character builds up in 3D on the right
//! (`scene/characters/sentinel/assembly.rs`), behind this UI.

use bevy::prelude::*;

use crate::events::messages::ui::{MenuClosed, MenuId, MenuOpened};
use crate::scene::ui::theme::{CREAM, CREAM_BRIGHT, FOREST, LEAF, LEAF_LIGHT, MUTED, PALE_GREEN, SAGE};
use crate::scene::ui::widgets::display_text::{default_font, display_text};
use crate::sdk::schedule::AppState;

use super::checklist::StageChecklist;
use super::progress_bar::{LoadingText, progress_track};
use super::veil::loading_veil;

/// Display-font text: letters and spaces only.
const TITLE: &str = "SENTINEL";
/// Spaced out by hand: Bevy text has no letter-spacing setting.
const SUBTITLE: &str = "C R I M S O N   S H A D O W";
const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

/// Left column position and width (px, Design 1280x720).
const COLUMN_LEFT: f32 = 96.0;
const COLUMN_TOP: f32 = 190.0;
const COLUMN_WIDTH: f32 = 440.0;
const COLUMN_GAP: f32 = 30.0;
const TITLE_GAP: f32 = 6.0;
const SUBTITLE_GAP: f32 = 10.0;
const PROGRESS_GAP: f32 = 10.0;
const CHECKLIST_GAP: f32 = 11.0;
const LEAF_DOT: f32 = 10.0;
const VERSION_BOTTOM: f32 = 34.0;
/// Text sizes (px).
const TITLE_PX: f32 = 56.0;
const SUBTITLE_PX: f32 = 13.0;
const HEADLINE_PX: f32 = 16.0;
const ITEM_LINE_PX: f32 = 13.0;
const VERSION_PX: f32 = 12.0;
/// Darkening behind the left column: opacity at the left edge, and where it ends (%).
const SHADE_ALPHA: f32 = 0.85;
const SHADE_END_PERCENT: f32 = 55.0;
/// The UI camera draws over the 3D preview camera (order 0).
const UI_CAMERA_ORDER: isize = 1;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::Boot), open_boot_screen)
        .add_systems(OnExit(AppState::Boot), report_closed);
}

fn open_boot_screen(mut commands: Commands, mut opened: MessageWriter<MenuOpened>) {
    let scoped = DespawnOnExit(AppState::Boot);

    commands.spawn((
        Name::new("Loading UI camera"),
        Camera2d,
        Camera {
            order: UI_CAMERA_ORDER,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        IsDefaultUiCamera,
        scoped.clone(),
    ));

    commands.spawn((
        Name::new("Boot screen"),
        scoped.clone(),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        // Darkens the left column only; the centre and right stay clear for the character.
        BackgroundGradient::from(LinearGradient::to_right(vec![
            ColorStop::percent(FOREST.with_alpha(SHADE_ALPHA), 0),
            ColorStop::percent(FOREST.with_alpha(0.0), SHADE_END_PERCENT),
        ])),
        Pickable::IGNORE,
        children![left_column(), version_text()],
    ));

    commands.spawn((loading_veil(), scoped));
    opened.write(MenuOpened { menu: MenuId::Loading });
}

fn left_column() -> impl Bundle {
    (
        Name::new("Left column"),
        Node {
            position_type: PositionType::Absolute,
            left: px(COLUMN_LEFT),
            top: px(COLUMN_TOP),
            width: px(COLUMN_WIDTH),
            flex_direction: FlexDirection::Column,
            row_gap: px(COLUMN_GAP),
            ..default()
        },
        children![title_block(), progress_block(), checklist()],
    )
}

fn title_block() -> impl Bundle {
    (
        Name::new("Title block"),
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(TITLE_GAP),
            ..default()
        },
        children![
            display_text(TITLE, TITLE_PX, CREAM_BRIGHT),
            (
                Name::new("Subtitle row"),
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(SUBTITLE_GAP),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (
                        Name::new("Leaf dot"),
                        Node {
                            width: px(LEAF_DOT),
                            height: px(LEAF_DOT),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(LEAF),
                    ),
                    display_text(SUBTITLE, SUBTITLE_PX, PALE_GREEN),
                ],
            ),
        ],
    )
}

fn progress_block() -> impl Bundle {
    (
        Name::new("Progress block"),
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(PROGRESS_GAP),
            ..default()
        },
        children![
            (
                Name::new("Headline row"),
                Node {
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Baseline,
                    ..default()
                },
                children![
                    (LoadingText::Headline, Text::default(), default_font(HEADLINE_PX), TextColor(CREAM)),
                    (LoadingText::Percent, Text::new("0%"), default_font(HEADLINE_PX), TextColor(LEAF_LIGHT)),
                ],
            ),
            progress_track(COLUMN_WIDTH),
            (LoadingText::ItemLine, Text::default(), default_font(ITEM_LINE_PX), TextColor(SAGE)),
        ],
    )
}

fn checklist() -> impl Bundle {
    (
        Name::new("Checklist"),
        StageChecklist,
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(CHECKLIST_GAP),
            ..default()
        },
    )
}

fn version_text() -> impl Bundle {
    (
        Name::new("Version"),
        Text::new(VERSION),
        default_font(VERSION_PX),
        TextColor(MUTED),
        Node {
            position_type: PositionType::Absolute,
            left: px(COLUMN_LEFT),
            bottom: px(VERSION_BOTTOM),
            ..default()
        },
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
    fn boot_texts_fit_their_fonts() {
        assert!(display_safe(TITLE));
        assert!(display_safe(SUBTITLE));
        assert!(VERSION.chars().all(|c| c.is_ascii_graphic()));
    }
}
