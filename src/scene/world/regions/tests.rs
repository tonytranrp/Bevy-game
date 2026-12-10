//! Headless tests of the region presentation through the real world rules: ground and sky on entry (the
//! placeholder path builds for real, the baked path up to its `TerrainDesc`), placeholder visuals following
//! their data, the pad sensor, the player placement order, refusal toasts, and a full travel that removes
//! everything of the old region.

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;

use crate::events::messages::player::PlacePlayerRequested;
use crate::events::messages::ui::ShowNotification;
use crate::events::messages::world::{RegionTravelRequested, TeleportPointUnlocked};
use crate::logic::chemistry::nodes::ResourceNode;
use crate::logic::energy::SiteLedger;
use crate::logic::player::Player;
use crate::logic::world::test_support::{drain, enter_region, id, send, shipped_manifest, test_region, world_app};
use crate::scene::world::feedback::notify_refusals;
use crate::sdk::schedule::GameSet;
use crate::sdk::sky::{Sky, SkyPlugin};
use crate::sdk::terrain::{TerrainBuildProgress, TerrainDesc, TerrainPlugin};
use crate::sdk::world::{RegionCatalog, RegionGround, RegionManifest, RegionScoped, SiteState};

use super::visuals::{NodeVisual, PadVisual, SiteVisual, StationVisual, VisualAssets};

/// Every toast text sent so far (messages only live two frames; tests look later).
#[derive(Resource, Default)]
struct SeenToasts(Vec<String>);

fn collect_toasts(mut notes: MessageReader<ShowNotification>, mut seen: ResMut<SeenToasts>) {
    seen.0.extend(notes.read().map(|note| note.text.clone()));
}

fn toasts(app: &App) -> Vec<String> {
    app.world().resource::<SeenToasts>().0.clone()
}

/// The world rules plus the region presentation, terrain, sky and the refusal toasts on a headless app.
fn presentation_app() -> App {
    let mut app = world_app();
    app.init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_resource::<SeenToasts>()
        .add_plugins((TerrainPlugin, SkyPlugin, super::plugin))
        .add_systems(Update, notify_refusals.in_set(GameSet::Presentation))
        .add_systems(Last, collect_toasts);
    app.update();
    app
}

/// A shipped manifest whose heightmap file does not exist (the "not baked yet" case).
fn unbaked(mut manifest: RegionManifest) -> RegionManifest {
    manifest.terrain.heightmap = "Regions/TestRegion/terrain/not_baked.r16".to_owned();
    // Nothing generated: no splat maps, no water surfaces either.
    manifest.terrain.splat_maps = None;
    manifest.terrain.water = None;
    manifest.terrain.grass_density = None;
    manifest
}

/// Steps until `done` (bounded; async terrain tasks and asset loads need real frames).
fn update_until(app: &mut App, what: &str, done: impl Fn(&mut World) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_mins(2);
    while std::time::Instant::now() < deadline {
        app.update();
        if done(app.world_mut()) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("{what}: not reached within 2 min");
}

fn count<F: bevy::ecs::query::QueryFilter>(app: &mut App) -> usize {
    app.world_mut().query_filtered::<(), F>().iter(app.world()).count()
}

fn scoped_to(app: &mut App, region: &str) -> usize {
    app.world_mut().query::<&RegionScoped>().iter(app.world()).filter(|scope| scope.0.as_str() == region).count()
}

fn placeholder_ready(world: &mut World) -> bool {
    world
        .query::<(&RegionGround, &TerrainBuildProgress)>()
        .iter(world)
        .any(|(ground, progress)| ground.placeholder && progress.collider_ready)
}

#[test]
fn baked_terrain_gets_its_descriptor_and_a_sky() {
    // Without the LFS heightmap (CI) the terrain fails and the placeholder replaces it, which is a different test.
    let heightmap =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(test_region().terrain.heightmap);
    if !crate::utils::testing::lfs_asset_available(&heightmap) {
        return;
    }
    let mut app = presentation_app();
    enter_region(&mut app, test_region(), "test_spawn");
    app.update();
    let manifest = test_region();
    let mut roots = app.world_mut().query::<(&TerrainDesc, &RegionGround, &RegionScoped)>();
    let (desc, ground, scope) = roots.single(app.world()).expect("one terrain root");
    assert!(!ground.placeholder);
    assert_eq!(scope.0, manifest.id);
    assert_eq!(desc.size_m, Some(manifest.terrain.size_m));
    assert!(desc.collider);
    assert_eq!(
        desc.heightmap.path().map(|path| path.path().to_string_lossy().replace('\\', "/")),
        Some(manifest.terrain.heightmap.clone())
    );
    assert_eq!(count::<(With<Sky>, With<RegionScoped>)>(&mut app), 1);
}

#[test]
fn unbaked_region_gets_placeholder_ground_a_notice_and_the_player_on_it() {
    let mut app = presentation_app();
    let mut placed = MessageCursor::<PlacePlayerRequested>::default();
    let player = app.world_mut().spawn((Player, Transform::default())).id();
    enter_region(&mut app, unbaked(test_region()), "test_spawn");
    update_until(&mut app, "placeholder ground ready", placeholder_ready);
    update_until(&mut app, "placement sent", |world| !world.resource::<Messages<PlacePlayerRequested>>().is_empty());

    let texts = toasts(&app);
    assert!(
        texts.iter().any(|text| text == "Terrain of Test Region is not baked yet: placeholder ground"),
        "{texts:?}"
    );
    let sent = drain(&app, &mut placed);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].player, player);
    let entry = test_region().point(&id("test_spawn")).expect("point").transform();
    let clearance = app.world().resource::<RegionCatalog>().arrival.ground_clearance_m;
    assert_eq!(sent[0].at.translation.xz(), entry.translation.xz());
    // The placeholder passes (nearly) through the pad's own height.
    assert!((sent[0].at.translation.y - clearance - entry.translation.y).abs() < 2.0, "{}", sent[0].at.translation);
    assert_eq!(count::<(With<RegionGround>, With<TerrainDesc>)>(&mut app), 1, "the failed root was replaced");
}

#[test]
fn placeholder_visuals_follow_their_data() {
    let mut app = presentation_app();
    let mut unlocked = MessageCursor::<TeleportPointUnlocked>::default();
    let player = app.world_mut().spawn((Player, Transform::default())).id();
    enter_region(&mut app, unbaked(test_region()), "test_spawn");
    app.update();
    assert_eq!(count::<With<PadVisual>>(&mut app), 3);
    assert_eq!(count::<With<SiteVisual>>(&mut app), 1);
    assert_eq!(count::<With<NodeVisual>>(&mut app), 6);
    assert_eq!(count::<With<StationVisual>>(&mut app), 4);
    let assets = app.world().resource::<VisualAssets>().clone();
    let material_of = |app: &mut App, marker: fn(&World, Entity) -> bool| -> Vec<Handle<StandardMaterial>> {
        let mut query = app.world_mut().query::<(Entity, &MeshMaterial3d<StandardMaterial>)>();
        let world = app.world();
        query.iter(world).filter(|(entity, _)| marker(world, *entity)).map(|(_, material)| material.0.clone()).collect()
    };
    let is_site = |world: &World, entity| world.get::<SiteVisual>(entity).is_some();
    let is_node = |world: &World, entity| world.get::<NodeVisual>(entity).is_some();
    assert_eq!(material_of(&mut app, is_site), vec![assets.site_material(SiteState::Broken).clone()]);

    // Site state -> finish.
    for state in [SiteState::Repairing, SiteState::Repaired, SiteState::Powered] {
        if let Some(record) = app.world_mut().resource_mut::<SiteLedger>().0.get_mut(&id("test_dam")) {
            record.state = state;
        }
        app.update();
        assert_eq!(material_of(&mut app, is_site), vec![assets.site_material(state).clone()], "{state:?}");
    }
    // Node emptied -> dark; refilled -> bright.
    let node = {
        let mut nodes = app.world_mut().query::<(Entity, &ResourceNode)>();
        nodes
            .iter(app.world())
            .find(|(_, node)| node.id.as_str() == "test_quartz_01")
            .map(|(entity, _)| entity)
            .expect("node")
    };
    if let Some(mut data) = app.world_mut().get_mut::<ResourceNode>(node) {
        data.amount = 0;
    }
    app.update();
    let depleted =
        material_of(&mut app, is_node).iter().filter(|handle| **handle == *assets.node_material(false)).count();
    assert_eq!(depleted, 1);

    // Pad sensor: stepping on the locked dam pad unlocks it and lights its disc.
    let dam = {
        let mut pads = app.world_mut().query::<(&crate::logic::world::current::TeleportPad, &Transform)>();
        pads.iter(app.world()).find(|(pad, _)| pad.point.as_str() == "test_dam").map(|(_, at)| *at).expect("dam pad")
    };
    if let Some(mut at) = app.world_mut().get_mut::<Transform>(player) {
        *at = dam;
    }
    app.update();
    app.update();
    let points: Vec<String> = drain(&app, &mut unlocked).into_iter().map(|fact| fact.point.to_string()).collect();
    assert!(points.contains(&"test_dam".to_owned()), "{points:?}");
    let lit = {
        let mut pads = app.world_mut().query_filtered::<&MeshMaterial3d<StandardMaterial>, With<PadVisual>>();
        pads.iter(app.world()).filter(|material| material.0 == *assets.pad_material(true)).count()
    };
    assert_eq!(lit, 2, "the entry pad (unlocked by default) and the dam pad");
}

#[test]
fn travel_replaces_every_region_scoped_entity_and_refusals_become_toasts() {
    let mut app = presentation_app();
    app.world_mut().spawn((Player, Transform::default()));
    enter_region(&mut app, unbaked(test_region()), "test_spawn");
    update_until(&mut app, "first region ground", placeholder_ready);
    assert!(scoped_to(&mut app, "test_region") > 0);

    send(&mut app, RegionTravelRequested { region: id("test_region"), point: id("test_spawn") });
    app.update();
    app.update();
    let texts = toasts(&app);
    assert!(texts.contains(&"Cannot travel to Test Region: you are already in this region".to_owned()), "{texts:?}");

    send(&mut app, RegionTravelRequested { region: id("verdant_valley"), point: id("valley_mouth") });
    app.update();
    app.update();
    assert_eq!(scoped_to(&mut app, "test_region"), 0, "the old region is gone");
    assert_eq!(count::<With<PadVisual>>(&mut app), 0, "visual children went with their data");

    // The loading run finishes: arrival in the valley.
    let valley = unbaked(shipped_manifest("Regions/VerdantValley/region.ron"));
    let (pads, sites, nodes, stations) =
        (valley.teleport_points.len(), valley.energy_sites.len(), valley.resource_nodes.len(), valley.stations.len());
    enter_region(&mut app, valley, "valley_mouth");
    update_until(&mut app, "valley ground", placeholder_ready);
    assert_eq!(scoped_to(&mut app, "test_region"), 0);
    assert_eq!(count::<With<PadVisual>>(&mut app), pads);
    assert_eq!(count::<With<SiteVisual>>(&mut app), sites);
    assert_eq!(count::<With<NodeVisual>>(&mut app), nodes);
    assert_eq!(count::<With<StationVisual>>(&mut app), stations);
    assert_eq!(count::<(With<Sky>, With<RegionScoped>)>(&mut app), 1);
    // Ground + sky + data entities (visuals are children, not scoped themselves).
    assert_eq!(scoped_to(&mut app, "verdant_valley"), 2 + pads + sites + nodes + stations);
}

/// P6: a loading stage asks for the ground early; the scene spawns it (marked `PrebuiltGround`) and the arrival
/// reuses that root instead of spawning a second terrain.
#[test]
fn prebuilt_ground_is_reused_on_arrival() {
    use crate::sdk::assets::handles::region::LoadedRegion;
    use crate::sdk::terrain::prebuild::{GroundPrebuildRequested, PrebuiltGround};

    let mut app = presentation_app();
    let manifest = test_region();
    let region = manifest.id.clone();
    let handle = app.world_mut().resource_mut::<Assets<RegionManifest>>().add(manifest);
    app.world_mut().insert_resource(LoadedRegion { region, manifest: handle });
    app.world_mut().insert_resource(GroundPrebuildRequested);
    app.update();
    assert!(!app.world().contains_resource::<GroundPrebuildRequested>(), "the request is answered once");
    let prebuilt: Vec<Entity> =
        app.world_mut().query_filtered::<Entity, With<PrebuiltGround>>().iter(app.world()).collect();
    assert_eq!(prebuilt.len(), 1, "one ground root built behind the loading screen");

    enter_region(&mut app, test_region(), "test_spawn");
    app.update();
    assert_eq!(count::<With<PrebuiltGround>>(&mut app), 0, "the arrival took the prebuilt root over");
    let others = app
        .world_mut()
        .query::<(Entity, &RegionGround, &TerrainDesc)>()
        .iter(app.world())
        .filter(|(root, ground, _)| !ground.placeholder && Some(root) != prebuilt.first())
        .count();
    assert_eq!(others, 0, "no second terrain root on arrival");
}
