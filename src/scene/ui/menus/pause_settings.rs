//! The pause screen's SETTINGS panel: the fields of every flat registered settings section
//! (`sdk::settings::fields::live_fields`) with their live values, one section at a time (a tab per section) and in
//! pages that fit the screen at any text scale. Bools get a TOGGLE, numbers - / +, choice fields (enums) < / >.
//! A press sends ONE `ChangeSettingRequested` with the cycled value; the section's own rules decide (a refused value
//! comes back as `SettingRefused`, shown as a toast by `scene/world/feedback.rs`).
//!
//! The grid (tabs, rows, pager) is rebuilt when the tab, the page, the text scale or the field list changes; the
//! values refresh every frame while the panel is open. Sizes are the designed pixels times the text scale.

use bevy::prelude::*;
use bevy::ui_widgets::Activate;

use crate::events::messages::settings::ChangeSettingRequested;
use crate::scene::ui::theme::ACTIVE;
use crate::scene::ui::widgets::button::button_box;
use crate::sdk::assets::handles::ui::UiFonts;
use crate::sdk::assets::ui_tuning::UiTuning;
use crate::sdk::schedule::{GameSet, GameState};
use crate::sdk::settings::AccessibilitySettings;
use crate::sdk::settings::fields::{FieldKind, LiveField, cycled_value, live_fields};

/// Width of a TOGGLE button (designed px; - / + and < / > are [`SMALL_BUTTON_SHARE`] of it).
const CYCLE_BUTTON_PX: f32 = 96.0;
/// Share of [`CYCLE_BUTTON_PX`] for the small buttons.
const SMALL_BUTTON_SHARE: f32 = 0.45;
/// Height of a row's buttons (designed px).
const ROW_BUTTON_HEIGHT_PX: f32 = 28.0;
/// Gap between rows (designed px).
const ROW_GAP_PX: f32 = 4.0;
/// Width of a field's name column (designed px).
const NAME_COLUMN_PX: f32 = 190.0;
/// Width of a field's value column (designed px).
const VALUE_COLUMN_PX: f32 = 110.0;
/// Height the rows may take (screen px, NOT scaled: a larger text scale shows fewer rows per page). Fits a
/// 1280 x 720 window at text scale 2 with the title, tabs, pager and BACK.
const ROWS_AREA_PX: f32 = 390.0;
/// Width of a section tab (designed px).
const TAB_BUTTON_PX: f32 = 150.0;
/// Symbol buttons draw their glyph this much larger than the row text.
const SYMBOL_FONT_SHARE: f32 = 1.3;

/// Which section and page the panel shows (kept while the game runs).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SettingsView {
    pub section: usize,
    pub page: usize,
}

/// A cycle control: which field, and which way it moves.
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

/// A section tab.
#[derive(Component, Debug, Clone, Copy)]
pub struct SettingsTab(pub usize);

/// A pager button (+1 / -1 page).
#[derive(Component, Debug, Clone, Copy)]
pub struct SettingsPageStep(pub i32);

/// The grid container; remembers what it was built for.
#[derive(Component, Debug, Default)]
pub struct SettingsGrid {
    built: Option<GridKey>,
}

/// What a grid shows: rebuilt when it changes.
#[derive(Debug, Clone, PartialEq)]
struct GridKey {
    view: SettingsView,
    scale_bits: u32,
    keys: Vec<String>,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<SettingsView>()
        .add_observer(cycle_setting)
        .add_observer(pick_tab)
        .add_observer(step_page)
        .add_systems(Update, refresh_values.in_set(GameSet::Presentation).run_if(in_state(GameState::Paused)));
}

/// Builds the panel into `body` (`pause.rs` adds the BACK button). The grid is filled by [`refresh_values`].
pub fn spawn_panel(commands: &mut Commands, body: Entity, fonts: &UiFonts, tuning: &UiTuning) {
    commands.entity(body).with_child((Text::new("SETTINGS"), fonts.display(tuning.text.pause_button)));
    commands.entity(body).with_child((
        SettingsGrid::default(),
        Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(10), ..default() },
    ));
}

/// The sections that have fields, in registration order, with their fields.
fn sections(fields: &[LiveField]) -> Vec<(String, Vec<&LiveField>)> {
    let mut sections: Vec<(String, Vec<&LiveField>)> = Vec::new();
    for field in fields {
        match sections.iter_mut().find(|(key, _)| key == field.section()) {
            Some((_, list)) => list.push(field),
            None => sections.push((field.section().to_owned(), vec![field])),
        }
    }
    sections
}

/// Rows per page at text `scale`. Pure.
pub fn rows_per_page(scale: f32) -> usize {
    let scale = if scale.is_finite() { scale.max(0.1) } else { 1.0 };
    let row = (ROW_BUTTON_HEIGHT_PX + ROW_GAP_PX) * scale;
    let mut rows: u16 = 1;
    while rows < 100 && f32::from(rows + 1) * row <= ROWS_AREA_PX {
        rows += 1;
    }
    usize::from(rows)
}

/// `view` moved into range for `section_count` sections and the chosen section's `pages`. Pure.
fn clamp_view(view: SettingsView, section_count: usize, pages: impl Fn(usize) -> usize) -> SettingsView {
    let section = view.section.min(section_count.saturating_sub(1));
    SettingsView { section, page: view.page.min(pages(section).saturating_sub(1)) }
}

/// Builds the grids that are out of date, then keeps the values current (exclusive: reads the registry).
pub fn refresh_values(world: &mut World) {
    let fields = live_fields(world);
    let scale = world.get_resource::<AccessibilitySettings>().map_or(1.0, AccessibilitySettings::text_scale);
    let per_page = rows_per_page(scale);
    let sections = sections(&fields);
    let pages = |section: usize| sections.get(section).map_or(1, |(_, list)| list.len().div_ceil(per_page).max(1));
    let wanted = world.get_resource::<SettingsView>().copied().unwrap_or_default();
    let view = clamp_view(wanted, sections.len(), pages);
    if view != wanted {
        world.insert_resource(view);
    }
    let key =
        GridKey { view, scale_bits: scale.to_bits(), keys: fields.iter().map(|field| field.key.clone()).collect() };

    let mut grids = world.query::<(Entity, &SettingsGrid)>();
    let outdated: Vec<Entity> =
        grids.iter(world).filter(|(_, grid)| grid.built.as_ref() != Some(&key)).map(|(entity, _)| entity).collect();
    if !outdated.is_empty() {
        let fonts = Fonts::read(world, scale);
        let page_fields: Vec<&LiveField> = sections
            .get(view.section)
            .map(|(_, list)| list.iter().skip(view.page * per_page).take(per_page).copied().collect())
            .unwrap_or_default();
        let tabs: Vec<String> = sections.iter().map(|(name, _)| name.to_uppercase()).collect();
        for grid in outdated {
            world.entity_mut(grid).despawn_related::<Children>();
            build_grid(world, grid, &fonts, &tabs, &page_fields, view, pages(view.section));
            if let Some(mut built) = world.get_mut::<SettingsGrid>(grid) {
                built.built = Some(key.clone());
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

/// Fonts and the scale for one build.
struct Fonts {
    scale: f32,
    /// Row text (designed px; `UiScaleRoot` scales it).
    text_px: f32,
    button: TextFont,
}

impl Fonts {
    fn read(world: &World, scale: f32) -> Self {
        let text_px = world.get_resource::<UiTuning>().map_or(14.0, |tuning| tuning.text.pause_hint);
        let button = world
            .get_resource::<UiFonts>()
            .map_or_else(|| TextFont { font_size: FontSize::Px(text_px), ..default() }, |fonts| fonts.display(text_px));
        Self { scale, text_px, button }
    }

    fn button(&self, label: impl Into<String>, width_px: f32) -> impl Bundle {
        button_box(label, self.button.clone(), width_px * self.scale, ROW_BUTTON_HEIGHT_PX * self.scale)
    }

    /// A small symbol button (- + < >): Bevy's default font, the display font has no such glyphs.
    fn symbol(&self, label: &'static str, width_px: f32) -> impl Bundle {
        let font = TextFont { font_size: FontSize::Px(self.text_px * SYMBOL_FONT_SHARE), ..default() };
        button_box(label, font, width_px * self.scale, ROW_BUTTON_HEIGHT_PX * self.scale)
    }

    fn text(&self, text: impl Into<String>, width_px: f32) -> impl Bundle {
        (
            Text::new(text),
            TextFont { font_size: FontSize::Px(self.text_px), ..default() },
            Node { width: px(width_px * self.scale), ..default() },
        )
    }
}

fn build_grid(
    world: &mut World,
    grid: Entity,
    fonts: &Fonts,
    tabs: &[String],
    fields: &[&LiveField],
    view: SettingsView,
    pages: usize,
) {
    let row_node = |gap: f32| Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: px(gap * fonts.scale),
        ..default()
    };
    let tab_row = world.spawn((row_node(8.0), ChildOf(grid))).id();
    for (index, name) in tabs.iter().enumerate() {
        let tab = world.spawn((fonts.button(name.clone(), TAB_BUTTON_PX), SettingsTab(index), ChildOf(tab_row))).id();
        if index == view.section {
            // The open tab: the accent border.
            world.entity_mut(tab).insert(BorderColor::all(ACTIVE));
        }
    }

    let rows = world
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(ROW_GAP_PX * fonts.scale),
                min_height: px(ROWS_AREA_PX),
                ..default()
            },
            ChildOf(grid),
        ))
        .id();
    let small = CYCLE_BUTTON_PX * SMALL_BUTTON_SHARE;
    for field in fields {
        let mut row = world.spawn((row_node(8.0), ChildOf(rows)));
        row.with_child(fonts.text(field.name(), NAME_COLUMN_PX));
        row.with_child((SettingValue { key: field.key.clone() }, fonts.text(field.value.clone(), VALUE_COLUMN_PX)));
        let cycle = |up: bool| CycleSetting { key: field.key.clone(), up };
        match field.kind {
            FieldKind::Bool => {
                row.with_child((fonts.button("TOGGLE", CYCLE_BUTTON_PX), cycle(true)));
            }
            FieldKind::Number => {
                row.with_child((fonts.symbol("-", small), cycle(false)));
                row.with_child((fonts.symbol("+", small), cycle(true)));
            }
            FieldKind::Choice => {
                row.with_child((fonts.symbol("<", small), cycle(false)));
                row.with_child((fonts.symbol(">", small), cycle(true)));
            }
            FieldKind::Other => {}
        }
    }

    if pages > 1 {
        let mut nav = world.spawn((row_node(12.0), ChildOf(grid)));
        nav.with_child((fonts.symbol("<", CYCLE_BUTTON_PX * SMALL_BUTTON_SHARE), SettingsPageStep(-1)));
        nav.with_child((
            Text::new(format!("page {} / {pages}", view.page + 1)),
            TextFont { font_size: FontSize::Px(fonts.text_px), ..default() },
        ));
        nav.with_child((fonts.symbol(">", CYCLE_BUTTON_PX * SMALL_BUTTON_SHARE), SettingsPageStep(1)));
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

fn pick_tab(activate: On<Activate>, tabs: Query<&SettingsTab>, mut view: ResMut<SettingsView>) {
    let Ok(tab) = tabs.get(activate.entity) else { return };
    view.set_if_neq(SettingsView { section: tab.0, page: 0 });
}

/// The page moves by one (the grid build clamps it to the section's pages).
fn step_page(activate: On<Activate>, steps: Query<&SettingsPageStep>, mut view: ResMut<SettingsView>) {
    let Ok(step) = steps.get(activate.entity) else { return };
    let page = if step.0 < 0 { view.page.saturating_sub(1) } else { view.page + 1 };
    view.page = page;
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

    fn press(app: &mut App, key: &str, up: bool) {
        let button = app.world_mut().spawn(CycleSetting { key: key.to_owned(), up }).id();
        app.world_mut().trigger(Activate { entity: button });
        app.world_mut().flush();
    }

    /// A cycle press sends exactly one `ChangeSettingRequested`; a value the section refuses comes back as a toast.
    #[test]
    fn a_cycle_sends_one_request_and_a_refusal_toasts() {
        let mut app = settings_menu_app();
        let mut requests = MessageCursor::<ChangeSettingRequested>::default();
        let mut toasts = MessageCursor::<ShowNotification>::default();
        press(&mut app, "accessibility.reduce_flashing", true);
        let sent: Vec<(String, String)> =
            drain(&app, &mut requests).into_iter().map(|request| (request.key, request.value)).collect();
        assert_eq!(sent, [("accessibility.reduce_flashing".to_owned(), "true".to_owned())]);
        app.update();
        assert!(app.world().resource::<AccessibilitySettings>().reduce_flashing, "applied by the settings rules");

        // At the largest text scale, "+" asks for more: refused, and the player sees why.
        app.world_mut().resource_mut::<AccessibilitySettings>().ui_scale = 2.0;
        press(&mut app, "accessibility.ui_scale", true);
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

    /// A choice field (the shoulder) cycles through its listed variants and the camera settings follow.
    #[test]
    fn a_choice_field_cycles_its_variants() {
        let mut app = settings_menu_app();
        let mut requests = MessageCursor::<ChangeSettingRequested>::default();
        let shoulder = |app: &App| {
            live_fields(app.world()).into_iter().find(|field| field.key == "camera.shoulder").map(|field| field.value)
        };
        let before = shoulder(&app).expect("the camera section lists the shoulder");
        press(&mut app, "camera.shoulder", true);
        let sent = drain(&app, &mut requests);
        assert_eq!(sent.len(), 1);
        app.update();
        let after = shoulder(&app).expect("still listed");
        assert_ne!(before, after, "moved to the next choice");
        assert_eq!(after, sent[0].value);
    }

    #[test]
    fn pages_shrink_with_the_text_scale_and_views_clamp() {
        assert!(rows_per_page(1.0) >= 12, "the camera section fits one page at 1x");
        assert!(rows_per_page(2.0) * 2 >= 12 && rows_per_page(2.0) >= 5);
        assert_eq!(rows_per_page(f32::NAN), rows_per_page(1.0));
        let pages = |section: usize| if section == 0 { 2 } else { 1 };
        assert_eq!(clamp_view(SettingsView { section: 9, page: 9 }, 3, pages), SettingsView { section: 2, page: 0 });
        assert_eq!(clamp_view(SettingsView { section: 0, page: 5 }, 3, pages), SettingsView { section: 0, page: 1 });
    }
}
