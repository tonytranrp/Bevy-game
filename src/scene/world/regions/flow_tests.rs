//! End-to-end flows through the real orders and the presentation (B5): repair -> power on -> the site's
//! placeholder lights up; gather until a node is empty -> it goes dark -> it comes back on the world clock;
//! a refused order -> a toast. Headless, the placeholder ground path (no heightmap needed).

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;

use crate::events::messages::chemistry::{GatherRequested, InventoryChanged};
use crate::events::messages::energy::{SitePowerOnRequested, SitePoweredOn, SiteRepairRequested};
use crate::events::messages::ui::ShowNotification;
use crate::events::messages::world::RegionUnlocked;
use crate::logic::chemistry::Inventory;
use crate::logic::chemistry::nodes::ResourceNode;
use crate::logic::player::Player;
use crate::logic::time_weather::WorldClock;
use crate::logic::world::test_support::{drain, enter_region, id, send, test_region, world_app};
use crate::scene::world::feedback::notify_refusals;
use crate::sdk::schedule::GameSet;
use crate::sdk::sky::SkyPlugin;
use crate::sdk::terrain::{TerrainBuildProgress, TerrainPlugin};
use crate::sdk::world::config::{ChemistryConfig, EnergyConfig};
use crate::sdk::world::{EnergySiteKind, RegionGround, SiteState};

use super::visuals::{NodeVisual, SiteVisual, VisualAssets};

fn flow_app() -> App {
    let mut app = world_app();
    app.init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .add_plugins((TerrainPlugin, SkyPlugin, super::plugin))
        .add_systems(Update, notify_refusals.in_set(GameSet::Presentation));
    app.update();
    let mut manifest = test_region();
    manifest.terrain.heightmap = "Regions/TestRegion/terrain/not_baked.r16".to_owned();
    enter_region(&mut app, manifest, "test_spawn");
    // Wait for the placeholder ground (its collider puts the content on the ground).
    let deadline = std::time::Instant::now() + std::time::Duration::from_mins(2);
    while std::time::Instant::now() < deadline {
        app.update();
        let world = app.world_mut();
        if world
            .query::<(&RegionGround, &TerrainBuildProgress)>()
            .iter(world)
            .any(|(ground, progress)| ground.placeholder && progress.collider_ready)
        {
            app.update();
            return app;
        }
        std::thread::yield_now();
    }
    panic!("the placeholder ground was not built");
}

/// The material handle of the only visual with marker `M` under `parent` (or of every one, if `parent` is None).
fn visual_material<M: Component>(app: &mut App, parent: Option<Entity>) -> Vec<Handle<StandardMaterial>> {
    let mut query = app.world_mut().query_filtered::<(&ChildOf, &MeshMaterial3d<StandardMaterial>), With<M>>();
    query
        .iter(app.world())
        .filter(|(child_of, _)| parent.is_none_or(|parent| child_of.parent() == parent))
        .map(|(_, material)| material.0.clone())
        .collect()
}

#[test]
fn repair_then_power_on_lights_the_site_and_unlocks_nothing_new_here() {
    let mut app = flow_app();
    let mut powered = MessageCursor::<SitePoweredOn>::default();
    let mut unlocked = MessageCursor::<RegionUnlocked>::default();
    let assets = app.world().resource::<VisualAssets>().clone();
    let plan = app
        .world()
        .resource::<EnergyConfig>()
        .kind(EnergySiteKind::Hydro)
        .map(|tuning| tuning.repair.clone())
        .expect("hydro tuning");
    let chemistry = app.world().resource::<ChemistryConfig>().clone();
    for cost in &plan.step_cost {
        app.world_mut().resource_mut::<Inventory>().set_count(&cost.item, cost.amount * plan.steps, &chemistry);
    }

    // Power on while broken: refused, the site stays broken.
    send(&mut app, SitePowerOnRequested { site: id("test_dam") });
    app.update();
    assert_eq!(visual_material::<SiteVisual>(&mut app, None), vec![assets.site_material(SiteState::Broken).clone()]);

    send(&mut app, SiteRepairRequested { site: id("test_dam") });
    app.update();
    assert_eq!(visual_material::<SiteVisual>(&mut app, None), vec![assets.site_material(SiteState::Repairing).clone()]);
    for _ in 1..plan.steps {
        send(&mut app, SiteRepairRequested { site: id("test_dam") });
        app.update();
    }
    app.update();
    assert_eq!(visual_material::<SiteVisual>(&mut app, None), vec![assets.site_material(SiteState::Repaired).clone()]);
    send(&mut app, SitePowerOnRequested { site: id("test_dam") });
    app.update();
    app.update();
    assert_eq!(
        drain(&app, &mut powered).iter().map(|fact| fact.site.to_string()).collect::<Vec<_>>(),
        vec!["test_dam".to_owned()]
    );
    assert_eq!(visual_material::<SiteVisual>(&mut app, None), vec![assets.site_material(SiteState::Powered).clone()]);
    assert!(drain(&app, &mut unlocked).is_empty(), "the test dam unlocks no region in the shipped catalog");
}

#[test]
fn gathering_empties_a_node_and_the_clock_brings_it_back() {
    let mut app = flow_app();
    let mut changes = MessageCursor::<InventoryChanged>::default();
    let mut toasts = MessageCursor::<ShowNotification>::default();
    let assets = app.world().resource::<VisualAssets>().clone();
    let (node, at) = {
        let mut nodes = app.world_mut().query::<(Entity, &ResourceNode, &Transform)>();
        nodes
            .iter(app.world())
            .find(|(_, node, _)| node.id.as_str() == "test_quartz_01")
            .map(|(entity, _, at)| (entity, *at))
            .expect("node")
    };
    let gatherer = app.world_mut().spawn((Player, at)).id();
    assert_eq!(visual_material::<NodeVisual>(&mut app, Some(node)), vec![assets.node_material(true).clone()]);

    let mut moved = 0;
    for _ in 0..100 {
        send(&mut app, GatherRequested { node, gatherer });
        app.update();
        moved += drain(&app, &mut changes).len();
        if app.world().get::<ResourceNode>(node).is_some_and(|node| node.amount == 0) {
            break;
        }
    }
    assert!(moved > 0, "items went into the inventory");
    app.update();
    assert_eq!(visual_material::<NodeVisual>(&mut app, Some(node)), vec![assets.node_material(false).clone()]);

    // Gathering an empty node: refused with a toast.
    drain(&app, &mut toasts);
    send(&mut app, GatherRequested { node, gatherer });
    app.update();
    app.update();
    let texts: Vec<String> = drain(&app, &mut toasts).into_iter().map(|toast| toast.text).collect();
    assert_eq!(texts, vec!["Cannot gather: it is empty for now".to_owned()]);

    // The world clock passes the respawn time: the node is full and bright again.
    let respawn_at = app.world().get::<ResourceNode>(node).and_then(|node| node.respawn_at_secs).expect("respawn time");
    app.world_mut().resource_mut::<WorldClock>().elapsed_secs = respawn_at + 1.0;
    app.update();
    app.update();
    assert!(app.world().get::<ResourceNode>(node).is_some_and(|node| node.amount > 0));
    assert_eq!(visual_material::<NodeVisual>(&mut app, Some(node)), vec![assets.node_material(true).clone()]);
}
