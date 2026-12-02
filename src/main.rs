//! First-person view model setup, following Bevy's
//! `examples/camera/first_person_view_model.rs` (Bevy 0.20).
//!
//! | Key Binding | Action       |
//! |:------------|:-------------|
//! | mouse       | Look around  |
//! | arrow up    | Decrease FOV |
//! | arrow down  | Increase FOV |

// Architecture layers (stubs for now): utils <- sdk <- events <- logic <- scene.
mod events;
mod logic;
mod scene;
mod sdk;
mod utils;

// Current first-person demo; moves into the layers above later.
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
