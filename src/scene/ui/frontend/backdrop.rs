//! The UI half of the shared background (STUB): the forest shade behind the left column, kept
//! from the boot screen into the lobby. The 3D half (clear colour, environment placeholder) is
//! `scene/world/frontend/stage.rs`. The valley environment replaces both later.

use bevy::prelude::*;

use crate::scene::ui::theme::FOREST;
use crate::sdk::schedule::FrontEnd;

/// Darkening behind the left column: opacity at the left edge, and where it ends (%).
const SHADE_ALPHA: f32 = 0.85;
const SHADE_END_PERCENT: f32 = 55.0;
/// Below every other UI root.
const BACKDROP_Z: i32 = -1;

/// The shade (one per front-end visit).
#[derive(Component, Debug)]
pub struct BackdropShade;

/// `OnEnter(FrontEnd)`.
pub(super) fn spawn_backdrop(mut commands: Commands) {
    commands.spawn((
        Name::new("Backdrop shade (background STUB)"),
        BackdropShade,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        // Darkens the left column only; the centre and right stay clear for the character.
        BackgroundGradient::from(LinearGradient::to_right(vec![
            ColorStop::percent(FOREST.with_alpha(SHADE_ALPHA), 0),
            ColorStop::percent(FOREST.with_alpha(0.0), SHADE_END_PERCENT),
        ])),
        GlobalZIndex(BACKDROP_Z),
        Pickable::IGNORE,
        DespawnOnExit(FrontEnd),
    ));
}
