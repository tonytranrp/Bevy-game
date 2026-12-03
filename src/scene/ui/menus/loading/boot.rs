//! The boot loading screen (`AppState::Boot`): spots for the shared title, subtitle and version,
//! the progress bar, item line and stage checklist on the left; the character builds up in 3D
//! on the right (`scene/characters/sentinel/assembly.rs`), behind this UI.
//!
//! At 100 % the title moment fades the loading-only UI and shows "PRESS ANY KEY" (both driven by
//! `scene/ui/frontend`). The camera, background and shared elements belong to the front end;
//! this layout outlives `Boot` until the shared elements have left its spots (then it is retired).

use bevy::prelude::*;

use crate::events::messages::ui::{MenuClosed, MenuId, MenuOpened};
use crate::scene::ui::frontend::{RetireAfterHandoff, Spot, fade_group, hero_slot};
use crate::scene::ui::theme::{CREAM, LEAF_LIGHT, SAGE};
use crate::scene::ui::widgets::display_text::{default_font, display_text};
use crate::sdk::assets::frontend::{Group, UiHero};
use crate::sdk::schedule::{AppState, FrontEnd};

use super::checklist::StageChecklist;
use super::progress_bar::{LoadingText, progress_track};
use super::veil::loading_veil;

/// Display-font prompt of the title moment: letters and spaces only.
const PROMPT: &str = "PRESS ANY KEY";

/// Left column position and width (px, Design 1280x720).
const COLUMN_LEFT: f32 = 96.0;
const COLUMN_TOP: f32 = 190.0;
const COLUMN_WIDTH: f32 = 440.0;
const COLUMN_GAP: f32 = 30.0;
const TITLE_GAP: f32 = 6.0;
const PROGRESS_GAP: f32 = 10.0;
const CHECKLIST_GAP: f32 = 11.0;
const VERSION_BOTTOM: f32 = 34.0;
/// Text sizes (px).
const TITLE_PX: f32 = 56.0;
const SUBTITLE_PX: f32 = 13.0;
const HEADLINE_PX: f32 = 16.0;
const ITEM_LINE_PX: f32 = 13.0;
const VERSION_PX: f32 = 12.0;
const PROMPT_PX: f32 = 20.0;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::Boot), open_boot_screen)
        .add_systems(OnExit(AppState::Boot), report_closed);
}

fn open_boot_screen(mut commands: Commands, mut opened: MessageWriter<MenuOpened>) {
    commands.spawn((
        Name::new("Boot screen"),
        // Front-end scoped and retired by the front end: the shared elements dock in its spots.
        DespawnOnExit(FrontEnd),
        RetireAfterHandoff,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        Pickable::IGNORE,
        children![
            left_column(),
            hero_slot(UiHero::Version, Spot::Boot, VERSION_PX, Node {
                position_type: PositionType::Absolute,
                left: px(COLUMN_LEFT),
                bottom: px(VERSION_BOTTOM),
                ..default()
            }),
        ],
    ));

    commands.spawn((loading_veil(), DespawnOnExit(AppState::Boot)));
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
        children![title_block(), progress_area(), checklist()],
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
            hero_slot(UiHero::Title, Spot::Boot, TITLE_PX, Node::default()),
            hero_slot(UiHero::Subtitle, Spot::Boot, SUBTITLE_PX, Node::default()),
        ],
    )
}

/// The progress block, with the title moment's prompt laid over its top (same place, so the
/// layout never moves when one fades out and the other in).
fn progress_area() -> impl Bundle {
    (
        Name::new("Progress area"),
        Node {
            flex_direction: FlexDirection::Column,
            ..default()
        },
        children![progress_block(), prompt()],
    )
}

fn progress_block() -> impl Bundle {
    (
        Name::new("Progress block"),
        fade_group(Group::LoadingOnly),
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

/// "PRESS ANY KEY": invisible until the title moment (its group starts at opacity 0).
fn prompt() -> impl Bundle {
    (
        Name::new("Prompt"),
        fade_group(Group::Prompt),
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            ..default()
        },
        Pickable::IGNORE,
        children![display_text(PROMPT, PROMPT_PX, LEAF_LIGHT)],
    )
}

fn checklist() -> impl Bundle {
    (
        Name::new("Checklist"),
        StageChecklist,
        fade_group(Group::LoadingOnly),
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(CHECKLIST_GAP),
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
        assert!(display_safe(PROMPT));
    }
}
