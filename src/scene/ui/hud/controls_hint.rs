//! Controls hint, built from the live key bindings (never hard-coded text),
//! so it stays correct after rebinding.

use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

use crate::sdk::input::{GameplayInput, binding_label};

/// Order the actions are listed in.
const ORDER: [&str; 9] = ["Move", "Look", "Sprint", "Zoom", "Aim", "Recenter", "Shoulder", "Pause", "Free camera"];

#[derive(Component, Debug)]
pub(super) struct ControlsHint;

pub(super) fn controls_hint() -> impl Bundle {
    (
        Name::new("Controls hint"),
        ControlsHint,
        Text::default(),
        TextFont {
            font_size: FontSize::Px(14.0),
            ..default()
        },
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(12),
            left: px(12),
            ..default()
        },
    )
}

pub(super) fn rebuild_controls_hint(
    added: Query<(), Added<Binding>>,
    actions: Query<(&Name, &Bindings), With<ActionOf<GameplayInput>>>,
    bindings: Query<&Binding>,
    mut hints: Query<&mut Text, With<ControlsHint>>,
) {
    if added.is_empty() {
        return;
    }
    let mut lines: Vec<(usize, String)> = actions
        .iter()
        .map(|(name, action_bindings)| {
            // Keyboard and mouse only, to keep the hint short.
            let keys: Vec<String> = bindings
                .iter_many(action_bindings)
                .matched()
                .map(binding_label)
                .filter(|label| !label.is_empty() && !label.starts_with("Pad"))
                .collect();
            let rank = ORDER.iter().position(|o| *o == name.as_str()).unwrap_or(ORDER.len());
            (rank, format!("{}: {}", name.as_str(), keys.join(" ")))
        })
        .collect();
    lines.sort();
    let mut text = lines.into_iter().map(|(_, line)| line).collect::<Vec<_>>().join("\n");
    text.push_str("\nClick: lock the mouse again");
    for mut hint in &mut hints {
        hint.0.clone_from(&text);
    }
}
