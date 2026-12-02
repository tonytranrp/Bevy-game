//! User interface (bevy_ui + ui_widgets).

pub mod hud;
pub mod menus;
pub mod widgets;

use bevy::prelude::*;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((hud::plugin, menus::pause::plugin, widgets::button::plugin));
    }
}
