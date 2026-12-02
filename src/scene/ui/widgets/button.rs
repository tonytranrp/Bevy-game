//! Text button built on the headless `ui_widgets::Button` (Bevy 0.20).
//! Clicks arrive as `Activate`; looks follow `Hovered` + `Pressed`.

use bevy::{picking::hover::Hovered, prelude::*, ui::Pressed, ui_widgets::Button};

use crate::sdk::schedule::GameSet;

const NORMAL: Color = Color::srgb(0.16, 0.17, 0.2);
const HOVERED: Color = Color::srgb(0.25, 0.27, 0.32);
const PRESSED: Color = Color::srgb(0.3, 0.42, 0.85);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, style_buttons.in_set(GameSet::Presentation));
}

pub fn button(label: &'static str) -> impl Bundle {
    (
        Name::new(label),
        Button,
        Hovered::default(),
        Node {
            width: px(220),
            height: px(52),
            border: UiRect::all(px(2)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(8)),
            ..default()
        },
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.15)),
        BackgroundColor(NORMAL),
        children![(
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(22.0),
                ..default()
            },
        )],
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
