//! Region content on the ground: the manifest's heights are grey-box estimates, so once the region ground has its
//! collider, every region data entity (teleport pads, energy sites, resource nodes, refining stations) is moved
//! onto the ground under its x/z, once per region entry. Rules that compare positions (the pad sensor, the
//! gather range) then agree with where the player can actually stand. On the placeholder ground (which passes
//! through the manifest heights) this changes almost nothing.

use bevy::prelude::*;

use crate::logic::chemistry::nodes::ResourceNode;
use crate::logic::chemistry::refine::RefineStation;
use crate::logic::energy::sites::EnergySite;
use crate::sdk::terrain::{TerrainBuildProgress, TerrainQuery};
use crate::sdk::world::{RegionGround, RegionId, RegionScoped};

use super::current::{CurrentRegion, TeleportPad};

/// The region whose content was put on the ground (`None` after leaving).
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct GroundedRegion(pub Option<RegionId>);

/// Region data entities that stand on the ground.
type GroundedContent =
    (With<RegionScoped>, Or<(With<TeleportPad>, With<EnergySite>, With<ResourceNode>, With<RefineStation>)>);

/// `WorldSet::Travel`: once the ground collider exists, moves the region's content onto it (see the module doc).
pub(super) fn ground_region_content(
    current: Res<CurrentRegion>,
    grounds: Query<&TerrainBuildProgress, With<RegionGround>>,
    terrain: TerrainQuery,
    mut grounded: ResMut<GroundedRegion>,
    mut content: Query<&mut Transform, GroundedContent>,
) {
    let Some(region) = current.region() else {
        return;
    };
    if grounded.0.as_ref() == Some(region) || !grounds.iter().any(|progress| progress.collider_ready) {
        return;
    }
    for mut at in &mut content {
        if let Some(height) = terrain.height_at(at.translation.xz()).filter(|height| height.is_finite()) {
            at.translation.y = height;
        }
    }
    grounded.0 = Some(region.clone());
}

/// `OnExit(InGame)`: the next arrival grounds its content again.
pub(super) fn forget_grounded_region(mut grounded: ResMut<GroundedRegion>) {
    if grounded.0.is_some() {
        grounded.0 = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::world::test_support::{enter_region, test_region, world_app};
    use crate::sdk::terrain::build::TerrainData;
    use crate::sdk::terrain::desc::TerrainRoot;
    use crate::sdk::terrain::{Heightmap, HeightmapLayout};
    use crate::utils::math::heightfield::ChunkLayout;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn content_lands_on_the_ground_once_it_has_a_collider() {
        let mut app = world_app();
        app.update();
        let layout = HeightmapLayout { samples: 3, size_m: 1536.0, height_min_m: 0.0, height_max_m: 450.0 };
        let data = TerrainData {
            map: Heightmap::new(layout, vec![42.0; 9]).expect("flat map"),
            holes: None,
            layout: ChunkLayout::new(3, 2).expect("layout"),
            material: Handle::default(),
        };
        let ground = app
            .world_mut()
            .spawn((
                TerrainRoot,
                data,
                RegionGround { placeholder: false },
                TerrainBuildProgress { meshes_total: 1, meshes_ready: 0, collider_ready: false },
            ))
            .id();
        enter_region(&mut app, test_region(), "test_spawn");
        app.update();
        let heights = |app: &mut App| -> Vec<f32> {
            let mut query = app.world_mut().query_filtered::<&Transform, GroundedContent>();
            query.iter(app.world()).map(|at| at.translation.y).collect()
        };
        let before = heights(&mut app);
        assert_eq!(before.len(), 3 + 1 + 6 + 4);
        assert!(before.iter().any(|y| (*y - 42.0).abs() > 1.0), "manifest heights until the collider exists");

        app.world_mut().entity_mut(ground).insert(TerrainBuildProgress {
            meshes_total: 1,
            meshes_ready: 0,
            collider_ready: true,
        });
        app.update();
        for y in heights(&mut app) {
            assert_exact_eq!(y, 42.0);
        }
        assert_eq!(app.world().resource::<GroundedRegion>().0, Some(test_region().id));
    }
}
