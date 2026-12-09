//! Shared headless test harness for the world rules: a minimal app (no window, no renderer) with the world
//! data, the four world rule plugins, manual time, and a way to stand in a region without a loading run.

use std::time::Duration;

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};

use crate::events::EventsPlugin;
use crate::logic::chemistry::ChemistryPlugin;
use crate::logic::energy::EnergyPlugin;
use crate::logic::time_weather::TimeWeatherPlugin;
use crate::sdk::assets::handles::region::LoadedRegion;
use crate::sdk::assets::loaders::region_manifest::parse_manifest;
use crate::sdk::schedule::{AppState, SchedulePlugin};
use crate::sdk::world::{RegionId, RegionManifest, TeleportPointId, WorldDataPlugin};

use super::WorldRulesPlugin;
use super::current::PendingRegion;

/// Game time per `app.update()` after the first.
pub const FRAME: Duration = Duration::from_millis(100);

/// A validated shipped manifest.
pub fn shipped_manifest(path: &str) -> RegionManifest {
    let full = format!("{}/assets/{path}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&full).expect("manifest file");
    parse_manifest(&text).unwrap_or_else(|errors| panic!("{path}: {errors}"))
}

/// The shipped test region.
pub fn test_region() -> RegionManifest {
    shipped_manifest("Regions/TestRegion/region.ron")
}

/// An id from text (tests only).
pub fn id<T: TryFrom<String>>(text: &str) -> T
where
    T::Error: std::fmt::Debug,
{
    T::try_from(text.to_owned()).expect("valid id")
}

/// The world rule plugins on a minimal app (state `Boot`, manual time).
pub fn world_app() -> App {
    let mut app = App::new();
    app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default(), StatesPlugin, TimePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
        .add_plugins((SchedulePlugin, EventsPlugin, WorldDataPlugin, crate::sdk::assets::loaders::plugin))
        .add_plugins((WorldRulesPlugin, TimeWeatherPlugin, EnergyPlugin, ChemistryPlugin));
    app
}

/// Arrives in `manifest`'s region at `point` the way a finished loading run does (pending region + loaded
/// manifest, then `InGame`), and runs the arrival frame.
pub fn enter_region(app: &mut App, manifest: RegionManifest, point: &str) {
    let region: RegionId = manifest.id.clone();
    let handle = app.world_mut().resource_mut::<Assets<RegionManifest>>().add(manifest);
    app.world_mut().insert_resource(PendingRegion { region: region.clone(), point: id::<TeleportPointId>(point) });
    app.world_mut().insert_resource(LoadedRegion { region, manifest: handle });
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::InGame);
    app.update();
}

/// Leaves the region (a loading screen) and arrives in `manifest`'s region again at `point`.
pub fn reenter_region(app: &mut App, manifest: RegionManifest, point: &str) {
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::LoadingRegion);
    app.update();
    enter_region(app, manifest, point);
}

/// Sends a message as if a system had written it.
pub fn send<M: Message>(app: &mut App, message: M) {
    app.world_mut().resource_mut::<Messages<M>>().write(message);
}

/// Messages of type `M` written since the cursor last read.
pub fn drain<M: Message + Clone>(app: &App, cursor: &mut MessageCursor<M>) -> Vec<M> {
    cursor.read(app.world().resource::<Messages<M>>()).cloned().collect()
}

/// The current app state.
pub fn app_state(app: &App) -> AppState {
    *app.world().resource::<State<AppState>>().get()
}
