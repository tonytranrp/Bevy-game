//! The front end's presentation: the shared elements carried from the boot screen into the
//! lobby, and the hand-off between them (title moment -> cinematic -> lobby).
//!
//! `logic/frontend` and `logic/loading` decide *when*; this module only shows it.
//! - `drivers.rs`: the `f32` driver components the clips animate, and their channels.
//! - `director.rs`: builds the clips from `frontend.ron`, plays them.
//! - `cues.rs`: keyframe events -> typed messages.
//! - `heroes.rs`: shared UI elements, their spots and docking; retires the boot layout.
//! - `flight.rs`: shared UI motion between spots (pure maths + placement).
//! - `groups.rs`: group fades (loading-only, prompt, lobby-only) and the glow pulse.
//! - `backdrop.rs`: the UI half of the background stub.
//!
//! The 3D side lives in `scene/world/frontend` (camera, lights, background) and
//! `scene/characters/sentinel/frontend.rs` (the character, its turn and visor).

mod backdrop;
mod cues;
pub mod director;
pub mod drivers;
mod flash;
pub mod flight;
pub mod groups;
pub mod heroes;
#[cfg(test)]
mod tests;

use bevy::app::AnimationSystems;
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use bevy::ui::UiSystems;

use crate::scene::ui::widgets::display_text::DisplayTextSystems;
use crate::scene::ui::widgets::fade::UiFadeSystems;
use crate::sdk::schedule::{AppState, FrontEnd};

pub use groups::{FadeGroup, GlowTarget, fade_group};
pub use heroes::{RetireAfterHandoff, Spot, hero_slot};

/// Front-end presentation in `PostUpdate`: after the clips are applied (`AnimationSystems`),
/// before transforms propagate and UI is laid out, so every driver value shows this frame.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrontEndSystems;

pub fn plugin(app: &mut App) {
    app.init_resource::<flight::SpotRects>()
        .configure_sets(
            PostUpdate,
            FrontEndSystems
                .after(AnimationSystems)
                .before(TransformSystems::Propagate)
                .before(UiSystems::Prepare)
                .before(DisplayTextSystems)
                .before(UiFadeSystems)
                .run_if(in_state(FrontEnd)),
        )
        .add_plugins((director::plugin, cues::plugin))
        .add_systems(OnEnter(FrontEnd), (clear_spot_rects, heroes::spawn_heroes, backdrop::spawn_backdrop))
        .add_systems(
            PostUpdate,
            (
                flight::record_spot_rects,
                heroes::dock_heroes,
                heroes::retire_boot_layout.run_if(in_state(AppState::MainMenu)),
                flight::place_heroes,
                flash::damp_flashing,
                groups::apply_groups,
                groups::apply_glow,
            )
                .chain()
                .in_set(FrontEndSystems),
        );
}

fn clear_spot_rects(mut rects: ResMut<flight::SpotRects>) {
    rects.0.clear();
}
