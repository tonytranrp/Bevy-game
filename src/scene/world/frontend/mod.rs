//! The front end's 3D side, shared by the boot screen and the lobby (FrontEnd-scoped):
//! `camera.rs` (the one camera, its rig, depth of field and bloom) and `stage.rs` (lights,
//! background STUB). Driven by `scene/ui/frontend` drivers.

pub mod camera;
pub mod stage;

use bevy::prelude::*;

use crate::scene::ui::frontend::FrontEndSystems;
use crate::sdk::schedule::FrontEnd;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(FrontEnd), (camera::spawn_camera, stage::spawn_stage))
        .add_systems(PostUpdate, camera::drive_camera.in_set(FrontEndSystems));
}
