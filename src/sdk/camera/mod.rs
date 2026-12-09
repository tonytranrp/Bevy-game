//! The game camera toolkit (`Design/GAME-Camera.md`): virtual cameras picked and blended by a brain,
//! pure mode solves, ordered modifiers, render profiles. Data, pure maths and Bevy glue only; the game
//! rules (which mode when, facing, travel cuts, order handlers) live in `logic/camera`, spawning and
//! presentation in `scene/camera`.
//!
//! ```text
//! RigInput ─> brain picks the live virtual camera ─> mode solve (pure) ─> smoothing ─> collision,
//!          capsule guard, terrain clamp ─> blend ─> apply to the Camera3d ─> effects (shake, FOV kick)
//! ```
//!
//! - `pose.rs`: `CameraPose`, `RigFrame`, blending. `brain.rs`: `CameraBrain`, `VirtualCamera`.
//! - `input.rs`: `RigInput`. `modes/`: one `solve` per mode. `modifiers/`: smoothing ... self fade.
//! - `render.rs`: render profiles, `game_camera`. `config.rs` + `validate.rs`: `CameraTuning`
//!   (`assets/config/camera.ron`). `systems.rs`: the ECS stages. `dev_reload.rs` (dev): live reload;
//!   `dev_panel.rs` (dev): the egui tuning panel (added by `scene/camera/dev`).
//! - `layers.rs`: render layers.
//!
//! System sets (in `Update`, inside `GameSet::Presentation`, chained):
//! `CameraSet::Input -> Targets -> Solve -> Modify -> Collide -> Blend -> Apply -> Effects`. Everything
//! but `Apply` runs only while `GameState::Playing`; `Apply` keeps the last pose while paused.

pub mod brain;
pub mod config;
#[cfg(feature = "dev")]
pub mod dev_panel;
#[cfg(any(test, feature = "dev"))]
pub mod dev_reload;
pub mod input;
pub mod layers;
pub mod modes;
pub mod modifiers;
pub mod pose;
pub mod render;
pub mod systems;
pub mod validate;

#[cfg(test)]
mod golden;

use bevy::prelude::*;

use crate::sdk::assets::embedded::install;
use crate::sdk::schedule::{GameSet, GameState};
use crate::sdk::settings::CameraSettings;

pub use brain::{BlendSpec, CameraBrain, VirtualCamera};
pub use config::CameraTuning;
pub use input::{MovementState, RigInput};
pub use modes::{CameraMode, CameraModeKind};
#[cfg(test)]
pub use pose::CameraPose;
pub use render::{GameCamera, RenderProfileKind, game_camera};
pub use systems::{CameraEffects, CameraFollow};

/// Camera stages, in this order (see the module docs).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraSet {
    /// Action values -> camera intents (logic).
    Input,
    /// `RigInput` from the followed target; framing targets (logic).
    Targets,
    /// Live camera selection + mode solves.
    Solve,
    /// Follow smoothing (+ look-ahead and framing later).
    Modify,
    /// Collision, capsule guard, terrain clamp.
    Collide,
    /// Brain blends.
    Blend,
    /// Pose onto the real camera (also while paused).
    Apply,
    /// Shake, impulses, FOV kick.
    Effects,
}

/// Camera tuning, settings, the pipeline stages and the render profile observer.
pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        install::<CameraTuning>(app);
        let tuning = app.world().get_resource::<CameraTuning>().cloned().unwrap_or_else(CameraTuning::fallback);
        app.insert_resource(CameraSettings::from_tuning(&tuning));

        let playing = in_state(GameState::Playing);
        app.configure_sets(
            Update,
            (
                CameraSet::Input,
                CameraSet::Targets,
                CameraSet::Solve,
                CameraSet::Modify,
                CameraSet::Collide,
                CameraSet::Blend,
                CameraSet::Apply,
                CameraSet::Effects,
            )
                .chain()
                .in_set(GameSet::Presentation),
        )
        .add_observer(render::apply_render_profile)
        .add_systems(
            Update,
            (
                (systems::select_live, systems::solve_cameras).chain().in_set(CameraSet::Solve).run_if(playing.clone()),
                systems::modify_cameras.in_set(CameraSet::Modify).run_if(playing.clone()),
                systems::collide_cameras.in_set(CameraSet::Collide).run_if(playing.clone()),
                systems::blend_brains.in_set(CameraSet::Blend).run_if(playing.clone()),
                systems::apply_cameras.in_set(CameraSet::Apply),
                systems::apply_effects.in_set(CameraSet::Effects).run_if(playing),
                (systems::clamp_settings, systems::sync_render_profile)
                    .chain()
                    .before(CameraSet::Apply)
                    .in_set(GameSet::Presentation),
                systems::apply_tuning_changes
                    .run_if(resource_changed::<CameraTuning>)
                    .before(CameraSet::Apply)
                    .in_set(GameSet::Presentation),
            ),
        );
        #[cfg(feature = "dev")]
        app.add_plugins(dev_reload::plugin);
    }
}
