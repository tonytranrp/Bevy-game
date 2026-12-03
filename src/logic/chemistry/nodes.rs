//! Resource nodes: spawned for the entered region from its manifest, emptied by gathering, full again
//! `respawn_secs` (game time, `recipes.ron`) after depletion.
//!
//! Depletion is remembered per `(region, node)` in [`NodeLedger`] against the world clock, so a node
//! stays empty while the player is in another region and is full again on return once its time passed.

use std::collections::BTreeMap;

use bevy::prelude::*;

use crate::events::messages::world::RegionEntered;
use crate::events::triggers::world::ResourceNodeRespawned;
use crate::logic::time_weather::WorldClock;
use crate::logic::world::CurrentRegion;
use crate::sdk::world::config::ChemistryConfig;
use crate::sdk::world::{NodeId, NodeKindId, RegionId, RegionScoped};

/// A gatherable node of the loaded region.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct ResourceNode {
    pub id: NodeId,
    pub region: RegionId,
    pub kind: NodeKindId,
    /// Units left.
    pub amount: u32,
    /// Clock `elapsed_secs` at which an empty node is full again.
    pub respawn_at_secs: Option<f64>,
}

/// When each depleted node respawns: `(region, node) -> clock elapsed_secs`.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct NodeLedger(pub BTreeMap<(RegionId, NodeId), f64>);

/// On `RegionEntered`: one [`ResourceNode`] per manifest spawn, empty while its ledger time has not passed.
pub(super) fn spawn_region_nodes(
    mut commands: Commands,
    mut entered: MessageReader<RegionEntered>,
    current: Res<CurrentRegion>,
    config: Res<ChemistryConfig>,
    clock: Res<WorldClock>,
    mut ledger: ResMut<NodeLedger>,
) {
    let Some(visit) = current.just_entered(&mut entered) else {
        return;
    };
    let now = clock.elapsed_secs;
    for spawn in &visit.manifest.resource_nodes {
        let Some(kind) = config.node_kind(&spawn.kind) else {
            warn!("resource node {}: unknown kind {}, not spawned", spawn.id, spawn.kind);
            continue;
        };
        let key = (visit.region.clone(), spawn.id.clone());
        let respawn_at_secs = match ledger.0.get(&key) {
            Some(at) if *at > now => Some(*at),
            Some(_) => {
                ledger.0.remove(&key);
                None
            }
            None => None,
        };
        commands.spawn((
            Name::new(format!("Resource node {}", spawn.id)),
            ResourceNode {
                id: spawn.id.clone(),
                region: visit.region.clone(),
                kind: spawn.kind.clone(),
                amount: if respawn_at_secs.is_some() { 0 } else { kind.capacity },
                respawn_at_secs,
            },
            Transform::from_translation(Vec3::from_array(spawn.position)),
            RegionScoped(visit.region.clone()),
        ));
    }
}

/// Refills every node whose respawn time passed and triggers `ResourceNodeRespawned` on it.
pub(super) fn respawn_nodes(
    mut commands: Commands,
    clock: Res<WorldClock>,
    config: Res<ChemistryConfig>,
    mut ledger: ResMut<NodeLedger>,
    mut nodes: Query<(Entity, &mut ResourceNode)>,
) {
    let now = clock.elapsed_secs;
    for (entity, mut node) in &mut nodes {
        let Some(at) = node.respawn_at_secs else {
            continue;
        };
        if at > now {
            continue;
        }
        let capacity = config.node_kind(&node.kind).map_or(0, |kind| kind.capacity);
        node.amount = capacity;
        node.respawn_at_secs = None;
        ledger.0.remove(&(node.region.clone(), node.id.clone()));
        commands.trigger(ResourceNodeRespawned { entity });
    }
}
