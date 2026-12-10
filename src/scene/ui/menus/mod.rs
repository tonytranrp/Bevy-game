//! Menus and full-screen UI.
//!
//! Menus follow the app / game states (the hub is `MainMenu`, the pause menu `GameState::Paused`,
//! the loading screens their loading states). Each reports `MenuOpened` when it opens and, through
//! [`report_closed`], `MenuClosed` when its state ends.

pub mod hub;
pub mod loading;
pub mod pause;
#[cfg(feature = "dev")]
mod pause_dev;
pub mod pause_saves;
pub mod pause_settings;

use bevy::prelude::*;

use crate::events::messages::ui::{MenuClosed, MenuId};

/// The shared `OnExit` system of a state-scoped menu: reports `menu` closed.
pub fn report_closed(menu: MenuId) -> impl Fn(MessageWriter<MenuClosed>) {
    move |mut closed: MessageWriter<MenuClosed>| {
        closed.write(MenuClosed { menu });
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::message::MessageCursor;

    use super::*;

    #[test]
    fn report_closed_writes_one_message_for_its_menu() {
        let mut app = App::new();
        app.add_message::<MenuClosed>().add_systems(Update, report_closed(MenuId::Pause));
        app.update();
        let mut cursor = MessageCursor::<MenuClosed>::default();
        let menus: Vec<MenuId> =
            cursor.read(app.world().resource::<Messages<MenuClosed>>()).map(|closed| closed.menu).collect();
        assert_eq!(menus, [MenuId::Pause]);
    }
}
