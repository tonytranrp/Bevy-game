//! Putting the player on the ground after an arrival (contract C1: B sends `PlacePlayerRequested`, the player
//! rules handle it; nothing here writes the player's `Transform`).
//!
//! An arrival queues one pending placement (the latest wins):
//! - `RegionEntered` -> its `at` (or the saved spot, when a save load set an [`ArrivalOverride`] for that region;
//!   the override is used or dropped by the next arrival, never kept);
//! - `LocalTeleportCompleted` -> its `at`.
//!
//! [`send_pending_placement`] sends it as `PlacePlayerRequested` once
//! 1. a `Player` exists (region entry can come before the spawn: the placement simply waits), and
//! 2. the region ground (`RegionGround`) has its collider, or `arrival.ground_wait_secs` real seconds passed
//!    (then it is sent unsnapped with a warning, so a broken terrain never holds the player forever).
//!
//! The height is snapped to the ground under the arrival's x/z plus `arrival.ground_clearance_m` (manifest
//! heights are estimates); x, z and rotation stay as given. Tuning: `assets/config/regions.ron` `arrival`.

use bevy::prelude::*;

use crate::events::messages::player::PlacePlayerRequested;
use crate::events::messages::world::{LocalTeleportCompleted, RegionEntered};
use crate::logic::player::Player;
use crate::sdk::terrain::{TerrainBuildProgress, TerrainQuery};
use crate::sdk::world::catalog::ArrivalTuning;
use crate::sdk::world::{RegionCatalog, RegionGround, RegionId};

/// Where the next arrival into `region` puts the player instead of the teleport point (set by a save load).
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct ArrivalOverride {
    pub region: RegionId,
    pub at: Transform,
}

/// One placement waiting to be sent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PendingPlacement {
    /// Where to put the player (y is snapped when sent).
    pub at: Transform,
    /// `Time<Real>` elapsed seconds when it was queued (for the ground wait limit).
    pub queued_at_secs: f64,
}

/// The placement waiting for a player and solid ground (at most one: the latest arrival wins).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct PlayerPlacement {
    pub pending: Option<PendingPlacement>,
}

/// Pure: `at` with its height on `ground` plus `clearance` (unchanged without ground).
pub fn snap_to_ground(at: Transform, ground: Option<f32>, clearance: f32) -> Transform {
    match ground.filter(|height| height.is_finite()) {
        Some(height) => {
            Transform { translation: Vec3::new(at.translation.x, height + clearance, at.translation.z), ..at }
        }
        None => at,
    }
}

/// The arrival tuning, or a safe stand-in when the catalog is invalid (no catalog = no regions to arrive in,
/// so this only matters for robustness): no clearance, no waiting.
fn arrival_tuning(catalog: Option<&RegionCatalog>) -> ArrivalTuning {
    catalog.map_or(ArrivalTuning { ground_clearance_m: 0.0, ground_wait_secs: 0.0 }, |catalog| catalog.arrival)
}

/// `WorldSet::Travel`, after the travel handlers: arrivals queue a placement (the latest one wins).
pub(super) fn queue_arrivals(
    mut commands: Commands,
    mut entered: MessageReader<RegionEntered>,
    mut teleported: MessageReader<LocalTeleportCompleted>,
    arrival_override: Option<Res<ArrivalOverride>>,
    time: Res<Time<Real>>,
    mut placement: ResMut<PlayerPlacement>,
) {
    let now = time.elapsed_secs_f64();
    for entry in entered.read() {
        // The override is for one arrival: used if it is for this region, dropped as stale otherwise.
        if arrival_override.is_some() {
            commands.remove_resource::<ArrivalOverride>();
        }
        let at = match arrival_override.as_deref() {
            Some(spot) if spot.region == entry.region => spot.at,
            _ => entry.at,
        };
        placement.pending = Some(PendingPlacement { at, queued_at_secs: now });
    }
    for teleport in teleported.read() {
        placement.pending = Some(PendingPlacement { at: teleport.at, queued_at_secs: now });
    }
}

/// `WorldSet::Travel`, after [`queue_arrivals`]: sends the pending placement when a player and the ground are
/// there (see the module doc).
pub(super) fn send_pending_placement(
    catalog: Option<Res<RegionCatalog>>,
    time: Res<Time<Real>>,
    players: Query<Entity, With<Player>>,
    grounds: Query<&TerrainBuildProgress, With<RegionGround>>,
    terrain: TerrainQuery,
    mut placement: ResMut<PlayerPlacement>,
    mut requests: MessageWriter<PlacePlayerRequested>,
) {
    let Some(pending) = placement.pending else {
        return;
    };
    // One player today; with several, the first one found (the seat rules will pick later).
    let Some(player) = players.iter().next() else {
        return;
    };
    let tuning = arrival_tuning(catalog.as_deref());
    let ground_ready = grounds.iter().any(|progress| progress.collider_ready);
    let waited = time.elapsed_secs_f64() - pending.queued_at_secs;
    if !ground_ready && waited < f64::from(tuning.ground_wait_secs) {
        return;
    }
    let ground = terrain.height_at(pending.at.translation.xz());
    if !ground_ready {
        warn!("no region ground after {waited:.1} s: placing the player without snapping to the ground");
    } else if ground.is_none() {
        warn!("no ground under the arrival at {}: placing the player at the given height", pending.at.translation);
    }
    let at = snap_to_ground(pending.at, ground.filter(|_| ground_ready), tuning.ground_clearance_m);
    requests.write(PlacePlayerRequested { player, at });
    placement.pending = None;
}

/// `OnExit(InGame)`: a placement for the region being left is dropped (the next arrival queues its own).
pub(super) fn drop_pending_placement(mut placement: ResMut<PlayerPlacement>) {
    if placement.pending.is_some() {
        placement.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::message::MessageCursor;

    use super::*;
    use crate::logic::world::test_support::{drain, enter_region, send, test_region, world_app};
    use crate::sdk::schedule::AppState;
    use crate::sdk::terrain::Heightmap;
    use crate::sdk::terrain::HeightmapLayout;
    use crate::sdk::terrain::build::TerrainData;
    use crate::sdk::terrain::desc::TerrainRoot;
    use crate::utils::math::heightfield::ChunkLayout;
    use crate::utils::testing::assert_exact_eq;

    /// Flat ground at `height` over the whole test region, with its collider `ready` or not.
    fn spawn_ground(app: &mut App, height: f32, ready: bool) -> Entity {
        let layout = HeightmapLayout { samples: 3, size_m: 1536.0, height_min_m: 0.0, height_max_m: 450.0 };
        let map = Heightmap::new(layout, vec![height; 9]).expect("flat map");
        let data = TerrainData {
            map,
            holes: None,
            layout: ChunkLayout::new(3, 2).expect("layout"),
            material: Handle::default(),
        };
        app.world_mut()
            .spawn((
                TerrainRoot,
                data,
                RegionGround { placeholder: false },
                TerrainBuildProgress { meshes_total: 0, meshes_ready: 0, collider_ready: ready },
            ))
            .id()
    }

    fn placements(app: &App, cursor: &mut MessageCursor<PlacePlayerRequested>) -> Vec<PlacePlayerRequested> {
        drain(app, cursor)
    }

    fn clearance(app: &App) -> f32 {
        app.world().resource::<RegionCatalog>().arrival.ground_clearance_m
    }

    #[test]
    fn snap_keeps_x_z_and_rotation() {
        let at = Transform::from_xyz(1.0, 50.0, -2.0).with_rotation(Quat::from_rotation_y(0.7));
        let snapped = snap_to_ground(at, Some(12.0), 0.1);
        assert_exact_eq!(snapped.translation, Vec3::new(1.0, 12.1, -2.0));
        assert_eq!(snapped.rotation, at.rotation);
        assert_eq!(snap_to_ground(at, None, 0.1), at);
        assert_eq!(snap_to_ground(at, Some(f32::NAN), 0.1), at);
    }

    #[test]
    fn region_entry_places_the_player_once_on_the_ground() {
        let mut app = world_app();
        app.update();
        let mut cursor = MessageCursor::<PlacePlayerRequested>::default();
        let player = app.world_mut().spawn((Player, Transform::default())).id();
        let ground = spawn_ground(&mut app, 42.0, false);
        enter_region(&mut app, test_region(), "test_spawn");
        let entry =
            test_region().point(&crate::logic::world::test_support::id("test_spawn")).expect("point").transform();

        app.update();
        assert!(placements(&app, &mut cursor).is_empty(), "waits for the ground collider");
        app.world_mut().entity_mut(ground).insert(TerrainBuildProgress {
            meshes_total: 0,
            meshes_ready: 0,
            collider_ready: true,
        });
        app.update();
        let sent = placements(&app, &mut cursor);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].player, player);
        assert_exact_eq!(
            sent[0].at.translation,
            Vec3::new(entry.translation.x, 42.0 + clearance(&app), entry.translation.z)
        );
        assert_eq!(sent[0].at.rotation, entry.rotation);
        for _ in 0..3 {
            app.update();
        }
        assert!(placements(&app, &mut cursor).is_empty(), "sent once");
    }

    #[test]
    fn placement_waits_for_the_spawn_and_the_latest_entry_wins() {
        let mut app = world_app();
        app.update();
        let mut cursor = MessageCursor::<PlacePlayerRequested>::default();
        spawn_ground(&mut app, 10.0, true);
        enter_region(&mut app, test_region(), "test_spawn");
        app.update();
        assert!(placements(&app, &mut cursor).is_empty(), "no player yet");

        // A second arrival before the spawn replaces the pending one.
        let later = Transform::from_xyz(40.0, 160.0, -300.0);
        send(
            &mut app,
            crate::events::messages::world::LocalTeleportCompleted {
                point: crate::logic::world::test_support::id("test_dam"),
                at: later,
            },
        );
        app.update();
        assert!(placements(&app, &mut cursor).is_empty());

        let player = app.world_mut().spawn((Player, Transform::default())).id();
        app.update();
        let sent = placements(&app, &mut cursor);
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert_eq!(sent[0].player, player);
        assert_exact_eq!(sent[0].at.translation, Vec3::new(40.0, 10.0 + clearance(&app), -300.0));
    }

    #[test]
    fn without_ground_it_places_after_the_wait_limit() {
        let mut app = world_app();
        app.world_mut().resource_mut::<RegionCatalog>().arrival.ground_wait_secs = 0.5;
        app.update();
        let mut cursor = MessageCursor::<PlacePlayerRequested>::default();
        app.world_mut().spawn((Player, Transform::default()));
        enter_region(&mut app, test_region(), "test_spawn");
        let entry =
            test_region().point(&crate::logic::world::test_support::id("test_spawn")).expect("point").transform();
        let mut sent = Vec::new();
        for _ in 0..10 {
            app.update();
            sent.extend(placements(&app, &mut cursor));
        }
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].at, entry, "unsnapped: the manifest transform");
    }

    #[test]
    fn a_save_spot_overrides_the_entry_point_once_and_leaving_drops_the_pending_placement() {
        let mut app = world_app();
        app.update();
        let mut cursor = MessageCursor::<PlacePlayerRequested>::default();
        app.world_mut().spawn((Player, Transform::default()));
        spawn_ground(&mut app, 5.0, true);
        let spot = Transform::from_xyz(3.0, 99.0, 4.0);
        app.world_mut().insert_resource(ArrivalOverride { region: test_region().id, at: spot });
        enter_region(&mut app, test_region(), "test_spawn");
        app.update();
        let sent = placements(&app, &mut cursor);
        assert_eq!(sent.len(), 1);
        assert_exact_eq!(sent[0].at.translation, Vec3::new(3.0, 5.0 + clearance(&app), 4.0));
        assert!(app.world().get_resource::<ArrivalOverride>().is_none(), "used once");

        // An override for another region is dropped by the next arrival, never used.
        app.world_mut().insert_resource(ArrivalOverride {
            region: crate::logic::world::test_support::id("verdant_valley"),
            at: spot,
        });
        crate::logic::world::test_support::reenter_region(&mut app, test_region(), "test_spawn");
        app.update();
        assert!(app.world().get_resource::<ArrivalOverride>().is_none(), "stale override dropped");
        let sent = placements(&app, &mut cursor);
        assert!(sent.iter().all(|order| order.at.translation.xz() != spot.translation.xz()), "{sent:?}");

        app.world_mut().resource_mut::<PlayerPlacement>().pending =
            Some(PendingPlacement { at: spot, queued_at_secs: 0.0 });
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
        app.update();
        assert_eq!(app.world().resource::<PlayerPlacement>().pending, None);
    }
}
