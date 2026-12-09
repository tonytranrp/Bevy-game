//! Status line: movement mode and position, read through `PlayerQuery`.

use bevy::prelude::*;

use crate::logic::player::PlayerQuery;

#[derive(Component, Debug)]
pub(super) struct StatusLine;

/// The status line, `font_px` tall (`UiTuning`).
pub(super) fn status_line(font_px: f32) -> impl Bundle {
    (
        Name::new("Status line"),
        StatusLine,
        Text::default(),
        TextFont {
            font_size: FontSize::Px(font_px),
            ..default()
        },
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            left: px(12),
            ..default()
        },
    )
}

pub(super) fn update_status(player: PlayerQuery, mut lines: Query<&mut Text, With<StatusLine>>) {
    let (Some(view), Some(mode)) = (player.view(), player.mode()) else {
        return;
    };
    let text = format!(
        "{mode:?}  ·  x {:.1}  z {:.1}  ·  yaw {:.0}°  pitch {:.0}°",
        view.feet.x,
        view.feet.z,
        view.yaw.to_degrees(),
        view.pitch.to_degrees()
    );
    for mut line in &mut lines {
        if line.0 != text {
            line.0.clone_from(&text);
        }
    }
}
