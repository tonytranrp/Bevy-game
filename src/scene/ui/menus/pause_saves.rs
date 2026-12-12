//! The pause screen's SAVE GAME panel: one row per save slot (`save.ron` `slots`) with what it holds (the game's
//! short id, the region, how long ago it was saved; "this game" for the current one) and a SAVE button that sends
//! `SaveGameRequested { slot }`. Facts come back as the usual toasts (`GameSaved` / `SaveRefused`). A manual save
//! may write over another game's slot: the row says whose it is before the player presses.

use std::time::{Duration, SystemTime};

use bevy::prelude::*;
use bevy::ui_widgets::Activate;

use crate::events::messages::save::SaveGameRequested;
use crate::logic::save::SavePolicy;
use crate::logic::save::slots::{SaveSession, SlotDirectory};
use crate::scene::ui::widgets::button::button_box;
use crate::scene::world::regions::ground::region_name;
use crate::sdk::assets::handles::ui::UiFonts;
use crate::sdk::assets::ui_tuning::UiTuning;
use crate::sdk::save::dto::game::{GameId, SlotOwner};
use crate::sdk::schedule::{GameSet, GameState};
use crate::sdk::settings::AccessibilitySettings;
use crate::sdk::world::RegionCatalog;

/// Width of a slot's description (designed px, times the text scale; longer lines wrap).
const DESCRIPTION_PX: f32 = 520.0;
/// Widest description (screen px): with the SAVE button it still fits a 1280 px window at text scale 2.
const DESCRIPTION_MAX_PX: f32 = 820.0;
/// The SAVE button (designed px, times the text scale).
const SAVE_BUTTON_PX: (f32, f32) = (110.0, 32.0);

/// A SAVE button: which slot.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveToSlot(pub u32);

/// The description text of a slot.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotText(pub u32);

/// The rows container (filled once by [`refresh_slots`]).
#[derive(Component, Debug)]
pub struct SlotRows;

pub fn plugin(app: &mut App) {
    app.add_observer(save_to_slot)
        .add_systems(Update, refresh_slots.in_set(GameSet::Presentation).run_if(in_state(GameState::Paused)));
}

/// Builds the panel into `body` (`pause.rs` adds the BACK button).
pub fn spawn_panel(commands: &mut Commands, body: Entity, fonts: &UiFonts, tuning: &UiTuning) {
    commands.entity(body).with_child((Text::new("SAVE GAME"), fonts.display(tuning.text.pause_button)));
    commands
        .entity(body)
        .with_child((SlotRows, Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }));
}

/// Pure: "just now", "5 min ago", "3 h ago", "2 d ago" (`None` without a time).
pub fn age_text(saved_at: Option<SystemTime>, now: SystemTime) -> String {
    let Some(age) = saved_at.map(|at| now.duration_since(at).unwrap_or(Duration::ZERO)) else {
        return "time unknown".to_owned();
    };
    let minutes = age.as_secs() / 60;
    match minutes {
        0 => "just now".to_owned(),
        1..60 => format!("{minutes} min ago"),
        60..1440 => format!("{} h ago", minutes / 60),
        _ => format!("{} d ago", minutes / 1440),
    }
}

/// Pure: a game id as the 6 hex digits a player can tell apart.
pub fn short_id(game_id: GameId) -> String {
    format!("{game_id}").chars().take(6).collect()
}

/// Pure: one slot's line.
pub fn slot_line(slot: u32, owner: Option<&SlotOwner>, current: GameId, region: &str, now: SystemTime) -> String {
    match owner {
        None => format!("Slot {slot}: checking..."),
        Some(SlotOwner::Empty) => format!("Slot {slot}: empty"),
        Some(SlotOwner::Unknown(reason)) => format!("Slot {slot}: cannot be read ({reason})"),
        Some(SlotOwner::Game { game_id, saved_at, .. }) => {
            let whose =
                if *game_id == current { "this game".to_owned() } else { format!("game {}", short_id(*game_id)) };
            format!("Slot {slot}: {whose} - {region} - {}", age_text(*saved_at, now))
        }
    }
}

/// Fills the rows once, then keeps every slot's line current (exclusive: reads the directory and the catalog).
pub fn refresh_slots(world: &mut World) {
    let slots = world.get_resource::<SavePolicy>().map_or(0, |policy| policy.slots);
    let scale = world.get_resource::<AccessibilitySettings>().map_or(1.0, AccessibilitySettings::text_scale);
    let font_px = world.get_resource::<UiTuning>().map_or(14.0, |tuning| tuning.text.pause_hint);
    let display = world
        .get_resource::<UiFonts>()
        .map_or_else(|| TextFont { font_size: FontSize::Px(font_px), ..default() }, |fonts| fonts.display(font_px));
    let mut empty_rows = world.query_filtered::<Entity, (With<SlotRows>, Without<Children>)>();
    let to_fill: Vec<Entity> = empty_rows.iter(world).collect();
    for rows in to_fill {
        for slot in 0..slots {
            let mut row = world.spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(12),
                    ..default()
                },
                ChildOf(rows),
            ));
            row.with_child((
                SlotText(slot),
                Text::new(String::new()),
                TextFont { font_size: FontSize::Px(font_px), ..default() },
                Node { width: px((DESCRIPTION_PX * scale).min(DESCRIPTION_MAX_PX)), ..default() },
            ));
            let (width, height) = (SAVE_BUTTON_PX.0 * scale, SAVE_BUTTON_PX.1 * scale);
            row.with_child((button_box("SAVE", display.clone(), width, height), SaveToSlot(slot)));
        }
    }
    let now = SystemTime::now();
    let current = world.get_resource::<SaveSession>().map(|session| session.game_id);
    let catalog = world.get_resource::<RegionCatalog>().cloned();
    let owners: Vec<SlotOwner> = world
        .get_resource::<SlotDirectory>()
        .and_then(SlotDirectory::owners)
        .map(<[SlotOwner]>::to_vec)
        .unwrap_or_default();
    let mut texts = world.query::<(&SlotText, &mut Text)>();
    for (slot, mut text) in texts.iter_mut(world) {
        let owner = owners.get(usize::try_from(slot.0).unwrap_or(usize::MAX));
        let region = match owner {
            Some(SlotOwner::Game { region: Some(region), .. }) => region_name(catalog.as_ref(), region),
            _ => "somewhere".to_owned(),
        };
        let line = slot_line(slot.0, owner, current.unwrap_or(GameId(0)), &region, now);
        if text.0 != line {
            text.0 = line;
        }
    }
}

/// A SAVE button was pressed: one `SaveGameRequested` for its slot.
pub fn save_to_slot(activate: On<Activate>, buttons: Query<&SaveToSlot>, mut saves: MessageWriter<SaveGameRequested>) {
    if let Ok(SaveToSlot(slot)) = buttons.get(activate.entity) {
        saves.write(SaveGameRequested { slot: *slot });
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::message::MessageCursor;

    use super::*;
    use crate::logic::world::test_support::drain;

    #[test]
    fn a_save_button_sends_one_save_for_its_slot() {
        let mut app = App::new();
        app.add_message::<SaveGameRequested>().add_observer(save_to_slot);
        let mut saves = MessageCursor::<SaveGameRequested>::default();
        let button = app.world_mut().spawn(SaveToSlot(2)).id();
        let other = app.world_mut().spawn_empty().id();
        app.world_mut().trigger(Activate { entity: button });
        app.world_mut().trigger(Activate { entity: other });
        app.world_mut().flush();
        assert_eq!(drain(&app, &mut saves), vec![SaveGameRequested { slot: 2 }]);
    }

    #[test]
    fn slot_lines_say_whose_save_it_is() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let me = GameId(0xabc1_2345_0000_0001);
        let other = SlotOwner::Game {
            game_id: GameId(0x1234_5678_9abc_def1),
            saved_at: Some(now - Duration::from_mins(5)),
            region: None,
        };
        let mine = SlotOwner::Game { game_id: me, saved_at: Some(now - Duration::from_hours(2)), region: None };
        assert_eq!(slot_line(0, Some(&SlotOwner::Empty), me, "x", now), "Slot 0: empty");
        assert_eq!(
            slot_line(1, Some(&other), me, "Verdant Valley", now),
            "Slot 1: game 123456 - Verdant Valley - 5 min ago"
        );
        assert_eq!(slot_line(2, Some(&mine), me, "Test", now), "Slot 2: this game - Test - 2 h ago");
        assert_eq!(slot_line(3, None, me, "x", now), "Slot 3: checking...");
        assert_eq!(age_text(None, now), "time unknown");
        assert_eq!(age_text(Some(now + Duration::from_secs(5)), now), "just now", "a clock step back never panics");
        assert_eq!(age_text(Some(now - Duration::from_hours(72)), now), "3 d ago");
    }
}
