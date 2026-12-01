//! First-person view model setup, following Bevy's
//! `examples/camera/first_person_view_model.rs` (Bevy 0.20).
//!
//! | Key Binding | Action       |
//! |:------------|:-------------|
//! | mouse       | Look around  |
//! | arrow up    | Decrease FOV |
//! | arrow down  | Increase FOV |

mod hud;
mod player;
mod world;

use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins((player::PlayerPlugin, world::WorldPlugin, hud::HudPlugin))
        .run();
}
