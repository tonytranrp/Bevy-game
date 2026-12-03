//! Entry point. Only starts Bevy and the five layer plugins; each layer wires
//! its own sub-plugins (utils <- sdk <- events <- logic <- scene).
//!
//! Demo controls: WASD move, Shift sprint, mouse look, wheel / arrow keys FOV,
//! Esc pause (Esc or Resume to continue), click to re-lock the mouse.

mod events;
mod logic;
mod scene;
mod sdk;
mod utils;

use bevy::prelude::*;

fn main() {
    // Must run before DefaultPlugins creates the task pools.
    sdk::schedule::task_pools::init_io_task_pool();

    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins((
            utils::UtilsPlugin,
            sdk::SdkPlugin,
            events::EventsPlugin,
            logic::LogicPlugin,
            scene::ScenePlugin,
        ))
        .run();
}
