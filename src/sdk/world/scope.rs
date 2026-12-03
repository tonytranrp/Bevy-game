//! Region scope: entities that belong to the loaded region.
//!
//! Everything spawned for a region (teleport pads, energy sites, resource nodes, stations, and later the
//! terrain, foliage and zone scenes) carries [`RegionScoped`]. `logic::world` runs
//! [`despawn_region_scoped`] when the region is left (leaving `AppState::InGame`: travel to another region
//! or the return to the menu), so nothing of one region survives into the next.

use bevy::prelude::*;

use super::ids::RegionId;

/// Marks an entity as part of a loaded region; it is despawned when that region is left.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct RegionScoped(pub RegionId);

/// Despawns every [`RegionScoped`] entity (and its children).
pub fn despawn_region_scoped(mut commands: Commands, scoped: Query<Entity, With<RegionScoped>>) {
    for entity in &scoped {
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn despawns_only_scoped_entities() {
        let mut app = App::new();
        let region = RegionId::new("test_region").expect("id");
        let scoped = app.world_mut().spawn(RegionScoped(region)).id();
        let child = app.world_mut().spawn(ChildOf(scoped)).id();
        let kept = app.world_mut().spawn(Name::new("kept")).id();
        app.add_systems(Update, despawn_region_scoped);
        app.update();
        assert!(app.world().get_entity(scoped).is_err());
        assert!(app.world().get_entity(child).is_err(), "children go with their region parent");
        assert!(app.world().get_entity(kept).is_ok());
    }
}
