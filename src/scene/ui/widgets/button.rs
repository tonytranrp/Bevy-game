//! Text button built on the headless `ui_widgets::Button` (Bevy 0.20).
//! Clicks arrive as `Activate`; looks follow `Hovered` + `Pressed`.

use bevy::{picking::hover::Hovered, prelude::*, ui::Pressed, ui_widgets::Button};

use crate::sdk::schedule::GameSet;

const NORMAL: Color = Color::srgb(0.16, 0.17, 0.2);
const HOVERED: Color = Color::srgb(0.25, 0.27, 0.32);
const PRESSED: Color = Color::srgb(0.3, 0.42, 0.85);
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
    (
        Name::new(label),
        Button,
        Hovered::default(),
        Node {
            width: px(width),
            height: px(BUTTON_HEIGHT),
            border: UiRect::all(px(2)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(8)),
            ..default()
        },
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.15)),
        BackgroundColor(NORMAL),
        children![(Text::new(label), font)],
    )
}

fn style_buttons(mut buttons: Query<(&Hovered, Has<Pressed>, &mut BackgroundColor), With<Button>>) {
    for (hovered, pressed, mut background) in &mut buttons {
        let color = match (pressed, hovered.get()) {
            (true, _) => PRESSED,
            (false, true) => HOVERED,
            (false, false) => NORMAL,
        };
        if background.0 != color {
            background.0 = color;
        }
    }
}
