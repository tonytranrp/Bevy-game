//! User interface (`bevy_ui` + `ui_widgets`).

pub mod frontend;
pub mod hud;
pub mod menus;
pub mod notifications;
pub mod scale;
pub mod teleport;
pub mod theme;
pub mod widgets;

use bevy::prelude::*;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            frontend::plugin,
            hud::plugin,
            menus::hub::plugin,
            menus::loading::plugin,
            menus::pause::plugin,
            notifications::plugin,
            scale::plugin,
            widgets::button::plugin,
            widgets::display_text::plugin,
            widgets::fade::plugin,
        ));
    }
}
