//! "Exactly one handler per order", checked on the built game.
//!
//! Builds the whole plugin tree as `main.rs` does (`DefaultPlugins` with no window, no winit and no GPU
//! backend, then the five layer plugins), initialises every schedule, and walks every system with its
//! access. A system "reads" an order when its access reads the `Messages<T>` resource without writing it
//! (that is what a `MessageReader<T>` declares; a `MessageWriter<T>` writes it). Every `...Requested` message
//! in the `EventCatalog` must have exactly one such system, except the planned orders below (none) and the
//! dev cheats without `--features dev` (none).
//!
//! Bevy 0.20 does not expose a system's parameter types, so the resource access is the closest real
//! mechanism. Limits: an exclusive system (`&mut World`) or one reading the whole world declares no
//! per-resource access, so it cannot count as a handler (handlers are normal systems; the settings order is
//! queued by a reader and applied by an exclusive system after it); a system that both reads and writes the
//! same order does not count either. Run conditions (`on_message::<T>`) are not systems and the dev
//! message loggers (`MessageLogSystems`) are skipped.

use bevy::ecs::component::ComponentId;
use bevy::ecs::system::SystemAccess;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{RenderCreation, WgpuSettings};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;

use crate::events::{EventCatalog, EventKind};

/// Orders declared before their handler exists (combat is not built yet).
const PLANNED_ORDERS: &[&str] = &["DealDamageRequested"];

/// Dev cheats: their one handler exists only with `--features dev`.
const DEV_ONLY_ORDERS: &[&str] = &["RegionUnlockRequested"];

/// The game's plugin tree on a headless `DefaultPlugins` (no window, no event loop, no GPU), every
/// schedule initialised. Nothing is run: startup systems, file loads and asset loads never happen.
fn built_game() -> App {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
            .set(RenderPlugin {
                render_creation: RenderCreation::Automatic(Box::new(WgpuSettings { backends: None, ..default() })),
                ..default()
            })
            .disable::<WinitPlugin>()
            .disable::<bevy::log::LogPlugin>(),
    )
    .add_plugins((
        crate::utils::UtilsPlugin,
        crate::sdk::SdkPlugin,
        crate::events::EventsPlugin,
        crate::logic::LogicPlugin,
        super::ScenePlugin,
    ));
    app.finish();
    app.cleanup();
    // Out of the world while initialising (`initialize` reads a `Schedules` resource for the ignored
    // ambiguities: it finds an empty one, which only affects ambiguity reports), then put back.
    let world = app.world_mut();
    let mut schedules = world.remove_resource::<Schedules>().expect("schedules");
    for (label, schedule) in schedules.iter_mut() {
        if let Err(error) = schedule.initialize(world) {
            panic!("schedule {label:?} does not build: {error}");
        }
    }
    world.insert_resource(schedules);
    app
}

/// The names of the systems that read the resource `id` without writing it.
fn readers_of(app: &App, id: ComponentId) -> Vec<String> {
    let mut readers = Vec::new();
    for (_, schedule) in app.world().resource::<Schedules>().iter() {
        #[cfg(feature = "dev")]
        let loggers =
            schedule.graph().systems_in_set(crate::events::MessageLogSystems.intern()).cloned().unwrap_or_default();
        for (key, system) in schedule.systems_with_access().expect("initialised") {
            #[cfg(feature = "dev")]
            if loggers.contains(&key) {
                continue;
            }
            #[cfg(not(feature = "dev"))]
            let _ = key;
            let SystemAccess::Shared(access) = system.access() else { continue };
            let access = access.combined_access();
            if !access.has_read_all() && access.has_read(id) && !access.has_write(id) {
                readers.push(system.system().name().to_string());
            }
        }
    }
    readers
}

#[test]
fn every_order_has_exactly_one_handler_in_the_built_game() {
    let app = built_game();
    let catalog = app.world().resource::<EventCatalog>();

    let mut names: Vec<&str> = catalog.entries.iter().map(|entry| entry.name).collect();
    names.sort_unstable();
    let before = names.len();
    names.dedup();
    assert_eq!(names.len(), before, "every event name is registered once");

    let orders: Vec<_> = catalog.entries.iter().filter(|entry| entry.name.ends_with("Requested")).collect();
    assert!(orders.len() > 30, "orders not found in the catalog ({})", orders.len());
    let mut problems = Vec::new();
    for order in orders {
        assert_eq!(order.kind, EventKind::Message, "{} is an order, so a queued message", order.name);
        let Some(id) = order.messages.and_then(|type_id| app.world().components().get_id(type_id)) else {
            problems.push(format!("{}: Messages resource not registered", order.name));
            continue;
        };
        let handlers = readers_of(&app, id);
        let dev_only_off = DEV_ONLY_ORDERS.contains(&order.name) && !cfg!(feature = "dev");
        let expected = usize::from(!PLANNED_ORDERS.contains(&order.name) && !dev_only_off);
        if handlers.len() != expected {
            problems.push(format!(
                "{} ({}): {} reader(s), want {expected}: {handlers:?}",
                order.name,
                order.area,
                handlers.len()
            ));
        }
    }
    for listed in PLANNED_ORDERS.iter().chain(DEV_ONLY_ORDERS) {
        assert!(catalog.entries.iter().any(|entry| entry.name == *listed), "listed order {listed} is not registered");
    }
    assert!(problems.is_empty(), "orders without exactly one handler:\n{}", problems.join("\n"));
}

#[test]
fn the_walk_sees_known_handlers_and_ignores_writers() {
    use crate::events::messages::app::PauseRequested;
    let app = built_game();
    let id = app.world().components().get_id(std::any::TypeId::of::<Messages<PauseRequested>>()).expect("registered");
    let handlers = readers_of(&app, id);
    assert_eq!(handlers.len(), 1, "{handlers:?}");
    // The sender (`logic/player/input.rs` or the pause menu) writes it, so it is not counted.
    #[cfg(feature = "dev")]
    assert!(handlers.iter().all(|name| name.contains("pause")), "{handlers:?}");
}
