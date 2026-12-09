//! Controls hint, built from the live key bindings (never hard-coded text),
//! so it stays correct after rebinding: rebuilt when binding entities are added and on every
//! `BindingsChanged` (a rebind that only removes bindings adds nothing).

use bevy::prelude::*;

use crate::events::messages::input::BindingsChanged;
use crate::sdk::input::prelude::{ActionOf, Binding, Bindings, GameplayInput, binding_label};

/// Order the actions are listed in.
const ORDER: [&str; 11] = [
    "Move", "Look", "Sprint", "Jump", "Crouch", "Zoom", "Aim", "Recenter", "Shoulder", "Pause", "Free camera",
];

#[derive(Component, Debug)]
pub(super) struct ControlsHint;

/// The hint text node, `font_px` tall (`UiTuning`).
pub(super) fn controls_hint(font_px: f32) -> impl Bundle {
    (
        Name::new("Controls hint"),
        ControlsHint,
        Text::default(),
        TextFont {
            font_size: FontSize::Px(font_px),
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
    mut changed: MessageReader<BindingsChanged>,
    actions: Query<(&Name, &Bindings), With<ActionOf<GameplayInput>>>,
    bindings: Query<&Binding>,
    mut hints: Query<&mut Text, With<ControlsHint>>,
) {
    let bindings_changed = changed.read().count() > 0;
    if added.is_empty() && !bindings_changed {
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
            (rank, format!("{}: {}", name.as_str(), keys.join(" ")), !keys.is_empty())
        })
        // An action without a keyboard / mouse binding gets no line (same as the loading prompts).
        .filter(|(_, _, has_keys)| *has_keys)
        .map(|(rank, line, _)| (rank, line))
        .collect();
    lines.sort();
    let mut text = lines.into_iter().map(|(_, line)| line).collect::<Vec<_>>().join("\n");
    text.push_str("\nClick: lock the mouse again");
    for mut hint in &mut hints {
        hint.0.clone_from(&text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::input::bindings::spawn_gameplay_actions;
    use crate::sdk::input::{BindingProfile, InputActionId, apply_action};
    use crate::sdk::input::rebind::{RebindChange, parse_change};

    fn hint_app() -> App {
        let mut app = App::new();
        app.add_message::<BindingsChanged>().add_systems(Update, rebuild_controls_hint);
        app.world_mut().spawn(controls_hint(14.0));
        let player = app.world_mut().spawn(GameplayInput).id();
        let mut commands = app.world_mut().commands();
        spawn_gameplay_actions(&mut commands, player);
        app.world_mut().flush();
        app
    }

    fn hint(app: &mut App) -> String {
        let mut texts = app.world_mut().query_filtered::<&Text, With<ControlsHint>>();
        texts.single(app.world()).map(|text| text.0.clone()).unwrap_or_default()
    }

    #[test]
    fn hint_lists_the_live_bindings_in_order() {
        let mut app = hint_app();
        app.update();
        let text = hint(&mut app);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.first(), Some(&"Move: W A S D"));
        assert!(lines.contains(&"Jump: Space"), "{text}");
        assert!(lines.contains(&"Aim: Mouse Right"), "{text}");
        assert!(!text.contains("Pad"), "gamepad inputs are left out: {text}");
        let sprint = lines.iter().position(|line| line.starts_with("Sprint")).expect("sprint");
        let jump = lines.iter().position(|line| line.starts_with("Jump")).expect("jump");
        assert!(sprint < jump, "listed in ORDER");
    }

    #[test]
    fn hint_follows_a_rebind_and_a_removal() {
        let mut app = hint_app();
        app.update();
        let change = parse_change("key:KeyF").expect("grammar");
        let profile = BindingProfile::default().rebind("gameplay.jump", change).expect("free key");
        let profile = profile
            .rebind("gameplay.crouch", RebindChange::Clear(crate::sdk::input::rebind::DeviceKind::KeyboardMouse))
            .expect("pad left");
        let mut state = bevy::ecs::system::SystemState::<(Commands, Query<(Entity, &InputActionId, Option<&Bindings>)>)>::new(app.world_mut());
        let (mut commands, query) = state.get_mut(app.world_mut()).expect("params");
        apply_action(&mut commands, &profile, "gameplay.jump", &query);
        apply_action(&mut commands, &profile, "gameplay.crouch", &query);
        state.apply(app.world_mut());
        app.world_mut().write_message(BindingsChanged);
        app.update();
        let text = hint(&mut app);
        assert!(text.lines().any(|line| line == "Jump: F"), "{text}");
        assert!(!text.lines().any(|line| line.starts_with("Crouch")), "no keyboard binding left: no line: {text}");
    }
}
