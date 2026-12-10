//! The pause screen's SETTINGS panel: every field of every flat registered settings section
//! (`sdk::settings::fields::live_fields`) with its live value; bools get a TOGGLE, numbers - / +, other values
//! are shown only. A press sends ONE `ChangeSettingRequested` with the cycled value; the section's own rules
//! decide (a refused value comes back as `SettingRefused`, shown as a toast by `scene/world/feedback.rs`). Values
//! refresh every frame while the panel is open.

use bevy::prelude::*;
use bevy::ui_widgets::Activate;

use crate::events::messages::settings::ChangeSettingRequested;
use crate::scene::ui::widgets::button::button_box;
use crate::sdk::assets::handles::ui::UiFonts;
use crate::sdk::assets::ui_tuning::UiTuning;
use crate::sdk::schedule::{GameSet, GameState};
use crate::sdk::settings::fields::{FieldKind, cycled_value, live_fields};

/// Width of a cycle button (px, the designed size; the text follows the UI scale).
const CYCLE_BUTTON_PX: f32 = 96.0;
/// Height of a row's buttons (px).
const ROW_BUTTON_HEIGHT_PX: f32 = 28.0;
/// Width of a field's name column (px).
const NAME_COLUMN_PX: f32 = 230.0;
/// Width of a field's value column (px).
const VALUE_COLUMN_PX: f32 = 110.0;
/// Height of the row list before it wraps into another column (px).
const ROWS_MAX_HEIGHT_PX: f32 = 470.0;

/// A cycle control: which field, and which way a number moves.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct CycleSetting {
    pub key: String,
    pub up: bool,
}

/// The value text of one field.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct SettingValue {
    pub key: String,
}

pub fn plugin(app: &mut App) {
    app.add_observer(cycle_setting)
        .add_systems(Update, refresh_values.in_set(GameSet::Presentation).run_if(in_state(GameState::Paused)));
}

/// Builds the panel's rows into `body` (`pause.rs` adds the BACK button).
pub fn spawn_panel(commands: &mut Commands, body: Entity, fonts: &UiFonts, tuning: &UiTuning) {
    let text = &tuning.text;
    commands.entity(body).with_child((Text::new("SETTINGS"), fonts.display(text.pause_title)));
    // The rows are filled by `refresh_values` on the next frame (it reads the world).
    commands.entity(body).with_child((
        SettingsRows,
        Node {
            flex_direction: FlexDirection::Column,
            flex_wrap: FlexWrap::Wrap,
            max_height: px(ROWS_MAX_HEIGHT_PX),
            row_gap: px(4),
            column_gap: px(32),
            ..default()
        },
    ));
}

/// The rows container (filled once by [`refresh_values`]).
#[derive(Component, Debug)]
pub struct SettingsRows;

/// Fills the rows once, then keeps the values current (exclusive: the fields are read through the registry).
pub fn refresh_values(world: &mut World) {
    let fields = live_fields(world);
    let (font_px, button_font) = world
        .get_resource::<UiTuning>()
        .map_or((14.0, 16.0), |tuning| (tuning.text.pause_hint, tuning.text.pause_hint));
    let display = world.get_resource::<UiFonts>().map(|fonts| fonts.display(button_font));
    let mut empty_rows = world.query_filtered::<Entity, (With<SettingsRows>, Without<Children>)>();
    let to_fill: Vec<Entity> = empty_rows.iter(world).collect();
    for rows in to_fill {
        for field in &fields {
            let mut row = world.spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                },
                ChildOf(rows),
            ));
            row.with_child((
                Text::new(field.key.clone()),
                TextFont { font_size: FontSize::Px(font_px), ..default() },
                Node { width: px(NAME_COLUMN_PX), ..default() },
            ));
            row.with_child((
                SettingValue { key: field.key.clone() },
                Text::new(field.value.clone()),
                TextFont { font_size: FontSize::Px(font_px), ..default() },
                Node { width: px(VALUE_COLUMN_PX), ..default() },
            ));
            let font =
                display.clone().unwrap_or_else(|| TextFont { font_size: FontSize::Px(button_font), ..default() });
            match field.kind {
                FieldKind::Bool => {
                    row.with_child((
                        button_box("TOGGLE", font, CYCLE_BUTTON_PX, ROW_BUTTON_HEIGHT_PX),
                        CycleSetting { key: field.key.clone(), up: true },
                    ));
                }
                FieldKind::Number => {
                    row.with_child((
                        button_box("-", font.clone(), CYCLE_BUTTON_PX * 0.45, ROW_BUTTON_HEIGHT_PX),
                        CycleSetting { key: field.key.clone(), up: false },
                    ));
                    row.with_child((
                        button_box("+", font, CYCLE_BUTTON_PX * 0.45, ROW_BUTTON_HEIGHT_PX),
                        CycleSetting { key: field.key.clone(), up: true },
                    ));
                }
                FieldKind::Other => {}
            }
        }
    }
    let mut values = world.query::<(&SettingValue, &mut Text)>();
    for (value, mut text) in values.iter_mut(world) {
        if let Some(field) = fields.iter().find(|field| field.key == value.key)
            && text.0 != field.value
        {
            text.0.clone_from(&field.value);
        }
    }
}

/// A cycle button was pressed: one `ChangeSettingRequested` with the field's next value.
pub fn cycle_setting(activate: On<Activate>, cycles: Query<&CycleSetting>, mut commands: Commands) {
    let Ok(cycle) = cycles.get(activate.entity) else { return };
    let cycle = cycle.clone();
    commands.queue(move |world: &mut World| {
        let Some(field) = live_fields(world).into_iter().find(|field| field.key == cycle.key) else { return };
        let Some(value) = cycled_value(&field, cycle.up) else { return };
        world.write_message(ChangeSettingRequested { key: cycle.key, value });
    });
}

#[cfg(test)]
mod tests {
    use bevy::ecs::message::MessageCursor;
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::events::EventsPlugin;
    use crate::events::messages::ui::ShowNotification;
    use crate::logic::settings::SettingsPersistencePlugin;
    use crate::logic::world::test_support::drain;
    use crate::sdk::assets::embedded::EmbeddedData;
    use crate::sdk::camera::CameraPlugin;
    use crate::sdk::save::storage::SettingsRoot;
    use crate::sdk::schedule::SchedulePlugin;
    use crate::sdk::settings::{AccessibilitySettings, GameSettingsPlugin};
    use crate::sdk::world::config::RegionVisuals;

    /// The settings stack (no file), the cycle observer and the toast system.
    fn settings_menu_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(SettingsRoot(None))
            .insert_resource(RegionVisuals::embedded().expect("shipped region visuals"))
            .add_plugins((SchedulePlugin, EventsPlugin, GameSettingsPlugin, CameraPlugin, SettingsPersistencePlugin))
            .add_observer(cycle_setting)
            .add_systems(Update, crate::scene::world::feedback::notify_persistence);
        app.update();
        app
    }

    /// A cycle press sends exactly one `ChangeSettingRequested`; a value the section refuses comes back as a toast.
    #[test]
    fn a_cycle_sends_one_request_and_a_refusal_toasts() {
        let mut app = settings_menu_app();
        let mut requests = MessageCursor::<ChangeSettingRequested>::default();
        let mut toasts = MessageCursor::<ShowNotification>::default();
        let toggle =
            app.world_mut().spawn(CycleSetting { key: "accessibility.reduce_flashing".to_owned(), up: true }).id();
        app.world_mut().trigger(Activate { entity: toggle });
        app.world_mut().flush();
        let sent: Vec<(String, String)> =
            drain(&app, &mut requests).into_iter().map(|request| (request.key, request.value)).collect();
        assert_eq!(sent, [("accessibility.reduce_flashing".to_owned(), "true".to_owned())]);
        app.update();
        assert!(app.world().resource::<AccessibilitySettings>().reduce_flashing, "applied by the settings rules");

        // At the largest text scale, "+" asks for more: refused, and the player sees why.
        app.world_mut().resource_mut::<AccessibilitySettings>().ui_scale = 2.0;
        let bigger = app.world_mut().spawn(CycleSetting { key: "accessibility.ui_scale".to_owned(), up: true }).id();
        app.world_mut().trigger(Activate { entity: bigger });
        app.world_mut().flush();
        assert_eq!(drain(&app, &mut requests).len(), 1, "one request per press");
        app.update();
        app.update();
        let shown: Vec<String> = drain(&app, &mut toasts).into_iter().map(|toast| toast.text).collect();
        assert!(
            shown.iter().any(|text| text.contains("accessibility.ui_scale") && text.contains("out of range")),
            "{shown:?}"
        );
        assert!((app.world().resource::<AccessibilitySettings>().ui_scale - 2.0).abs() < 1e-6, "unchanged");
    }
}
