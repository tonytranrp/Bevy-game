//! A small dot in the middle of the screen.

use bevy::prelude::*;

pub fn crosshair() -> impl Bundle {
    (
        Name::new("Crosshair"),
        Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            top: percent(50),
            width: px(6),
            height: px(6),
            margin: UiRect::all(px(-3)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.85)),
    )
}
