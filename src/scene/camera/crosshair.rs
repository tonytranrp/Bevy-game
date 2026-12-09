//! The aim crosshair: a small dot in the middle of the screen, hidden until the Aim camera is live.

use bevy::prelude::*;

use crate::sdk::camera::{CameraBrain, CameraModeKind};
use crate::sdk::schedule::{AppState, GameSet, GameState};

/// The crosshair node.
#[derive(Component, Debug)]
pub struct Crosshair;

/// Crosshair look (px, sRGBA).
const SIZE_PX: f32 = 6.0;
const COLOR: Color = Color::srgba(1.0, 1.0, 1.0, 0.85);

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::InGame), spawn_crosshair)
        .add_systems(Update, show_while_aiming.in_set(GameSet::Presentation));
}

fn spawn_crosshair(mut commands: Commands) {
    commands.spawn((
        Name::new("Crosshair"),
        Crosshair,
        Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            top: percent(50),
            width: px(SIZE_PX),
            height: px(SIZE_PX),
            margin: UiRect::all(px(-SIZE_PX / 2.0)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(COLOR),
        Visibility::Hidden,
        DespawnOnExit(AppState::InGame),
    ));
}

/// Pure: visible only while playing with the Aim camera live.
pub fn crosshair_visible(live: Option<CameraModeKind>, playing: bool) -> bool {
    playing && live == Some(CameraModeKind::Aim)
}

fn show_while_aiming(
    state: Option<Res<State<GameState>>>,
    brains: Query<&CameraBrain>,
    mut crosshairs: Query<&mut Visibility, With<Crosshair>>,
) {
    let playing = state.is_some_and(|state| *state.get() == GameState::Playing);
    let visible = crosshair_visible(brains.iter().next().and_then(|brain| brain.live_kind), playing);
    let wanted = if visible { Visibility::Inherited } else { Visibility::Hidden };
    for mut visibility in &mut crosshairs {
        visibility.set_if_neq(wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_while_aiming() {
        assert!(crosshair_visible(Some(CameraModeKind::Aim), true));
        assert!(!crosshair_visible(Some(CameraModeKind::Aim), false), "hidden while paused");
        assert!(!crosshair_visible(Some(CameraModeKind::ThirdPersonOrbit), true));
        assert!(!crosshair_visible(None, true));
    }
}
