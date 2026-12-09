//! In-game HUD: controls hint and status line (the aim crosshair is `scene/camera/crosshair.rs`).
//! Hidden while paused, driven by the `GamePaused` / `GameResumed` events.

mod controls_hint;
mod status;

use bevy::prelude::*;

use crate::events::messages::{
    app::{GamePaused, GameResumed},
    ui::HudVisibilityChanged,
};
use crate::sdk::assets::ui_tuning::UiTuning;
use crate::sdk::schedule::{AppState, GameSet};

/// Root node of the HUD.
#[derive(Component, Debug)]
pub struct HudRoot;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::InGame), spawn_hud).add_systems(
        Update,
        (
            toggle_hud_on_pause,
            controls_hint::rebuild_controls_hint,
            status::update_status,
        )
            .in_set(GameSet::Presentation),
    );
}

fn spawn_hud(mut commands: Commands, tuning: Res<UiTuning>) {
    commands.spawn((
        Name::new("HUD"),
        HudRoot,
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        DespawnOnExit(AppState::InGame),
        children![
            controls_hint::controls_hint(tuning.text.hud_hint),
            status::status_line(tuning.text.hud_status)
        ],
    ));
}

fn toggle_hud_on_pause(
    mut paused: MessageReader<GamePaused>,
    mut resumed: MessageReader<GameResumed>,
    mut hud: Query<&mut Visibility, With<HudRoot>>,
    mut changed: MessageWriter<HudVisibilityChanged>,
) {
    // If both arrive in one frame, the later state wins: resumed.
    let visible = match (paused.read().count() > 0, resumed.read().count() > 0) {
        (_, true) => true,
        (true, false) => false,
        (false, false) => return,
    };
    for mut visibility in &mut hud {
        *visibility = if visible { Visibility::Inherited } else { Visibility::Hidden };
    }
    changed.write(HudVisibilityChanged { visible });
}
