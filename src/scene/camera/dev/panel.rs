//! Adds the camera tuning panel and makes the game camera egui's primary context (egui only creates
//! one automatically for the first camera ever, the front-end one).

use bevy::prelude::*;

use crate::sdk::camera::GameCamera;
use crate::sdk::camera::dev_panel::{self, PrimaryEguiContext};

pub fn plugin(app: &mut App) {
    app.add_plugins(dev_panel::plugin).add_observer(make_primary);
}

fn make_primary(add: On<Add<GameCamera>>, mut commands: Commands) {
    commands.entity(add.event().entity).insert(PrimaryEguiContext);
}
