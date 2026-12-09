//! PLACEHOLDER visuals for the region's logic data entities (shapes and finishes from `region_visuals.ron`):
//!
//! - `TeleportPad` -> a disc, grey while locked, glowing once its point is unlocked (`UnlockState`);
//! - `EnergySite` -> a block whose finish follows the site state in `SiteLedger` (Broken / Repairing /
//!   Repaired / Powered);
//! - `ResourceNode` -> a ball, bright while it has units, dark while it waits for its respawn;
//! - `RefineStation` -> a bench-sized block.
//!
//! An `On<Add<T>>` observer gives each data entity one visual child (so the region despawn takes it along);
//! the state systems then swap the child's material whenever the state differs (they also catch states set
//! by a save load). Meshes and materials are shared ([`VisualAssets`]).

use bevy::prelude::*;

use crate::logic::chemistry::nodes::ResourceNode;
use crate::logic::chemistry::refine::RefineStation;
use crate::logic::energy::SiteLedger;
use crate::logic::energy::sites::EnergySite;
use crate::logic::world::UnlockState;
use crate::logic::world::current::TeleportPad;
use crate::sdk::world::SiteState;

use crate::sdk::world::config::visuals::{Finish, RegionVisuals};

/// The shared meshes and materials of every placeholder (made once the config and the asset stores exist).
#[derive(Resource, Debug, Clone)]
pub struct VisualAssets {
    pad_mesh: Handle<Mesh>,
    site_mesh: Handle<Mesh>,
    node_mesh: Handle<Mesh>,
    station_mesh: Handle<Mesh>,
    pad_locked: Handle<StandardMaterial>,
    pad_unlocked: Handle<StandardMaterial>,
    /// Broken, Repairing, Repaired, Powered.
    site: [Handle<StandardMaterial>; 4],
    node_available: Handle<StandardMaterial>,
    node_depleted: Handle<StandardMaterial>,
    station: Handle<StandardMaterial>,
}

impl VisualAssets {
    /// The material of a site state.
    pub fn site_material(&self, state: SiteState) -> &Handle<StandardMaterial> {
        let [broken, repairing, repaired, powered] = &self.site;
        match state {
            SiteState::Broken => broken,
            SiteState::Repairing => repairing,
            SiteState::Repaired => repaired,
            SiteState::Powered => powered,
        }
    }

    /// The material of a pad.
    pub fn pad_material(&self, unlocked: bool) -> &Handle<StandardMaterial> {
        if unlocked { &self.pad_unlocked } else { &self.pad_locked }
    }

    /// The material of a node.
    pub fn node_material(&self, available: bool) -> &Handle<StandardMaterial> {
        if available { &self.node_available } else { &self.node_depleted }
    }
}

/// Marks a pad's placeholder visual.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct PadVisual;

/// Marks a site's placeholder visual.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct SiteVisual;

/// Marks a node's placeholder visual.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct NodeVisual;

/// Marks a station's placeholder visual.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct StationVisual;

fn material(finish: &Finish) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb_from_array(finish.color),
        emissive: LinearRgba::from(Color::srgb_from_array(finish.emissive)) * finish.emissive_strength,
        perceptual_roughness: finish.roughness,
        ..default()
    }
}

/// `Startup`: builds [`VisualAssets`] (skipped when the mesh or material store is missing, e.g. a minimal test app).
pub(super) fn prepare_visual_assets(
    mut commands: Commands,
    visuals: Res<RegionVisuals>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        warn!("no mesh or material store: region placeholders are not drawn");
        return;
    };
    let [sx, sy, sz] = visuals.site.size_m;
    let [tx, ty, tz] = visuals.station.size_m;
    let site = &visuals.site;
    commands.insert_resource(VisualAssets {
        pad_mesh: meshes.add(Cylinder::new(visuals.pad.radius_m, visuals.pad.thickness_m)),
        site_mesh: meshes.add(Cuboid::new(sx, sy, sz)),
        node_mesh: meshes.add(Sphere::new(visuals.node.radius_m)),
        station_mesh: meshes.add(Cuboid::new(tx, ty, tz)),
        pad_locked: materials.add(material(&visuals.pad.locked)),
        pad_unlocked: materials.add(material(&visuals.pad.unlocked)),
        site: [&site.broken, &site.repairing, &site.repaired, &site.powered]
            .map(|finish| materials.add(material(finish))),
        node_available: materials.add(material(&visuals.node.available)),
        node_depleted: materials.add(material(&visuals.node.depleted)),
        station: materials.add(material(&visuals.station.finish)),
    });
}

/// Gives `parent` one visual child: `mesh` with `material`, lifted by `lift` so it sits on the data position.
fn add_visual(
    commands: &mut Commands,
    parent: Entity,
    marker: impl Bundle,
    mesh: &Handle<Mesh>,
    material: &Handle<StandardMaterial>,
    lift: f32,
) {
    // The data entity has a Transform; it needs visibility for its child to be drawn.
    commands.entity(parent).insert(Visibility::Inherited);
    commands.spawn((
        Name::new("Placeholder visual"),
        marker,
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(0.0, lift, 0.0),
        ChildOf(parent),
    ));
}

/// Observer: a pad gets its disc.
pub(super) fn add_pad_visual(
    add: On<Add<TeleportPad>>,
    mut commands: Commands,
    assets: Option<Res<VisualAssets>>,
    visuals: Res<RegionVisuals>,
) {
    let Some(assets) = assets else { return };
    add_visual(
        &mut commands,
        add.event().entity,
        PadVisual,
        &assets.pad_mesh,
        assets.pad_material(false),
        visuals.pad.thickness_m * 0.5,
    );
}

/// Observer: a site gets its block (state material set by [`update_site_visuals`]).
pub(super) fn add_site_visual(
    add: On<Add<EnergySite>>,
    mut commands: Commands,
    assets: Option<Res<VisualAssets>>,
    visuals: Res<RegionVisuals>,
) {
    let Some(assets) = assets else { return };
    let lift = visuals.site.size_m[1] * 0.5;
    add_visual(
        &mut commands,
        add.event().entity,
        SiteVisual,
        &assets.site_mesh,
        assets.site_material(SiteState::Broken),
        lift,
    );
}

/// Observer: a node gets its ball.
pub(super) fn add_node_visual(
    add: On<Add<ResourceNode>>,
    mut commands: Commands,
    assets: Option<Res<VisualAssets>>,
    visuals: Res<RegionVisuals>,
) {
    let Some(assets) = assets else { return };
    add_visual(
        &mut commands,
        add.event().entity,
        NodeVisual,
        &assets.node_mesh,
        assets.node_material(true),
        visuals.node.radius_m,
    );
}

/// Observer: a station gets its block.
pub(super) fn add_station_visual(
    add: On<Add<RefineStation>>,
    mut commands: Commands,
    assets: Option<Res<VisualAssets>>,
    visuals: Res<RegionVisuals>,
) {
    let Some(assets) = assets else { return };
    let lift = visuals.station.size_m[1] * 0.5;
    add_visual(&mut commands, add.event().entity, StationVisual, &assets.station_mesh, &assets.station, lift);
}

/// Swaps the material only when it differs (no change-detection churn).
fn show(material: &mut Mut<MeshMaterial3d<StandardMaterial>>, wanted: &Handle<StandardMaterial>) {
    if material.0 != *wanted {
        material.0 = wanted.clone();
    }
}

/// Site finishes follow `SiteLedger`.
pub(super) fn update_site_visuals(
    assets: Option<Res<VisualAssets>>,
    ledger: Res<SiteLedger>,
    sites: Query<&EnergySite>,
    mut visuals: Query<(&ChildOf, &mut MeshMaterial3d<StandardMaterial>), With<SiteVisual>>,
) {
    let Some(assets) = assets else { return };
    for (parent, mut material) in &mut visuals {
        let Ok(site) = sites.get(parent.parent()) else { continue };
        let state = ledger.0.get(&site.id).map_or(SiteState::Broken, |record| record.state);
        show(&mut material, assets.site_material(state));
    }
}

/// Node finishes follow their units left.
pub(super) fn update_node_visuals(
    assets: Option<Res<VisualAssets>>,
    nodes: Query<&ResourceNode>,
    mut visuals: Query<(&ChildOf, &mut MeshMaterial3d<StandardMaterial>), With<NodeVisual>>,
) {
    let Some(assets) = assets else { return };
    for (parent, mut material) in &mut visuals {
        let Ok(node) = nodes.get(parent.parent()) else { continue };
        show(&mut material, assets.node_material(node.amount > 0));
    }
}

/// Pad finishes follow `UnlockState`.
pub(super) fn update_pad_visuals(
    assets: Option<Res<VisualAssets>>,
    unlocks: Res<UnlockState>,
    pads: Query<&TeleportPad>,
    mut visuals: Query<(&ChildOf, &mut MeshMaterial3d<StandardMaterial>), With<PadVisual>>,
) {
    let Some(assets) = assets else { return };
    for (parent, mut material) in &mut visuals {
        let Ok(pad) = pads.get(parent.parent()) else { continue };
        show(&mut material, assets.pad_material(unlocks.is_point_unlocked(&pad.region, &pad.point)));
    }
}
