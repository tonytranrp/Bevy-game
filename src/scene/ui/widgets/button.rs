//! Text button built on the headless `ui_widgets::Button` (Bevy 0.20), in the green theme.
//! Clicks arrive as `Activate`; looks follow `Hovered` + `Pressed` (a button with
//! `InteractionDisabled` keeps its rest look).

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui::{InteractionDisabled, Pressed},
    ui_widgets::Button,
};

use crate::scene::ui::theme::{BUTTON, BUTTON_BORDER, BUTTON_HOVER, BUTTON_PRESSED, BUTTON_TEXT};
use crate::sdk::schedule::GameSet;
/// Width of a standard menu button (px).
const BUTTON_WIDTH: f32 = 220.0;
/// Height of every button (px).
const BUTTON_HEIGHT: f32 = 52.0;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, style_buttons.in_set(GameSet::Presentation));
}

/// A standard-width button. `font` styles the label (e.g. `UiFonts::display(22.0)`).
pub fn button(label: &'static str, font: TextFont) -> impl Bundle {
    button_sized(label, font, BUTTON_WIDTH)
}

/// A button `width` pixels wide. `font` styles the label; pass a default-font
/// `TextFont` when `UiFonts` may be missing (e.g. on a loading error panel).
pub fn button_sized(label: &'static str, font: TextFont, width: f32) -> impl Bundle {
    button_box(label, font, width, BUTTON_HEIGHT)
}

/// A button `width` x `height` pixels (compact rows, e.g. the pause menu's settings list).
pub fn button_box(label: impl Into<String>, font: TextFont, width: f32, height: f32) -> impl Bundle {
    let label: String = label.into();
    (
        Name::new(label.clone()),
        Button,
        Hovered::default(),
        Node {
            width: px(width),
            height: px(height),
            border: UiRect::all(px(2)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(8)),
            ..default()
        },
        BorderColor::all(BUTTON_BORDER),
        BackgroundColor(BUTTON),
        children![(Text::new(label), font, TextColor(BUTTON_TEXT))],
    )
}

/// A button's state and background.
type ButtonLook<'a> = (&'a Hovered, Has<Pressed>, Has<InteractionDisabled>, &'a mut BackgroundColor);

fn style_buttons(mut buttons: Query<ButtonLook, With<Button>>) {
    for (hovered, pressed, disabled, mut background) in &mut buttons {
        let color = match (disabled, pressed, hovered.get()) {
            (true, _, _) | (false, false, false) => BUTTON,
            (false, true, _) => BUTTON_PRESSED,
            (false, false, true) => BUTTON_HOVER,
        };
        if background.0 != color {
            background.0 = color;
        }
    }
}
