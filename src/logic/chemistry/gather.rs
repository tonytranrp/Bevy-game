//! The one handler of `GatherRequested`.
//!
//! Rule: the node exists and has tuning, is not depleted, the gatherer is within `gather_range_m`
//! (`recipes.ron`) and the inventory has room. Then `min(per_gather, left, room)` units move into the
//! inventory (`ResourceGathered` + `InventoryChanged`); an emptied node starts its respawn timer and
//! triggers `ResourceNodeDepleted`. Otherwise `GatherRefused` with the first failed rule.
//!
//! Positions: nodes and gatherers are root entities, so their `Transform` is their world position.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::events::messages::chemistry::{GatherRefusal, GatherRefused, GatherRequested, InventoryChanged, ResourceGathered};
use crate::events::triggers::world::ResourceNodeDepleted;
use crate::logic::time_weather::WorldClock;
use crate::sdk::world::config::ChemistryConfig;

use super::inventory::Inventory;
use super::nodes::{NodeLedger, ResourceNode};

/// The facts a gather order can produce.
#[derive(SystemParam)]
pub(super) struct GatherWriters<'w> {
    gathered: MessageWriter<'w, ResourceGathered>,
    refused: MessageWriter<'w, GatherRefused>,
    changed: MessageWriter<'w, InventoryChanged>,
}

/// The single handler of `GatherRequested` (see the module doc).
#[allow(clippy::too_many_arguments, reason = "the order, its facts and every resource the rule reads")]
pub(super) fn handle_gather_requests(
    mut commands: Commands,
    mut requests: MessageReader<GatherRequested>,
    config: Res<ChemistryConfig>,
    clock: Res<WorldClock>,
    mut inventory: ResMut<Inventory>,
    mut ledger: ResMut<NodeLedger>,
    mut nodes: Query<(&mut ResourceNode, &Transform)>,
    gatherers: Query<&Transform, Without<ResourceNode>>,
    mut out: GatherWriters,
) {
    for request in requests.read() {
        let refuse = |reason| GatherRefused { node: request.node, reason };
        let Ok((mut node, node_at)) = nodes.get_mut(request.node) else {
            out.refused.write(refuse(GatherRefusal::UnknownNode));
            continue;
        };
        let Some(kind) = config.node_kind(&node.kind) else {
            out.refused.write(refuse(GatherRefusal::NoTuning));
            continue;
        };
        if node.amount == 0 {
            out.refused.write(refuse(GatherRefusal::Depleted));
            continue;
        }
        let in_range = gatherers
            .get(request.gatherer)
            .is_ok_and(|at| at.translation.distance(node_at.translation) <= config.gather_range_m);
        if !in_range {
            out.refused.write(refuse(GatherRefusal::OutOfRange));
            continue;
        }
        let wanted = kind.per_gather.min(node.amount);
        let Some(change) = inventory.add(&kind.item, wanted, &config) else {
            out.refused.write(refuse(GatherRefusal::InventoryFull));
            continue;
        };
        let taken = u32::try_from(change.delta).unwrap_or(0);
        node.amount = node.amount.saturating_sub(taken);
        out.gathered.write(ResourceGathered { node: node.id.clone(), item: kind.item.clone(), amount: taken });
        out.changed.write(change.message());
        if node.amount == 0 {
            let at = clock.elapsed_secs + f64::from(kind.respawn_secs);
            node.respawn_at_secs = Some(at);
            ledger.0.insert((node.region.clone(), node.id.clone()), at);
            commands.trigger(ResourceNodeDepleted { entity: request.node });
        }
    }
}
