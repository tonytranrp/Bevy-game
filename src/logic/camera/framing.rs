//! Framing target picker (STUB, Phase 2 consumes it): the nearest interactable (energy site, resource
//! node; NPCs later) within `framing.radius_m` of the player becomes its `CameraFramingTarget`. The
//! framing modifier (`sdk/camera/modifiers/framing.rs`) uses it in Phase 2.

use bevy::prelude::*;

use crate::logic::chemistry::nodes::ResourceNode;
use crate::logic::energy::sites::EnergySite;
use crate::logic::player::components::Player;
use crate::sdk::camera::CameraTuning;

/// The interactable the camera should frame with the player, if any.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct CameraFramingTarget(pub Option<(Entity, Vec3)>);

/// Pure: the nearest candidate within `radius_m` of `from` (ties: the lowest entity index).
pub fn pick_framing_target(from: Vec3, candidates: &[(Entity, Vec3)], radius_m: f32) -> Option<(Entity, Vec3)> {
    candidates
        .iter()
        .copied()
        .filter(|(_, at)| at.is_finite() && at.distance(from) <= radius_m)
        .min_by(|a, b| a.1.distance(from).total_cmp(&b.1.distance(from)).then(a.0.index_u32().cmp(&b.0.index_u32())))
}

/// `CameraSet::Targets`: updates every player's framing target.
pub fn pick_framing_targets(
    mut commands: Commands,
    tuning: Res<CameraTuning>,
    players: Query<(Entity, &Transform, Option<&CameraFramingTarget>), With<Player>>,
    interactables: Query<(Entity, &Transform), (Or<(With<EnergySite>, With<ResourceNode>)>, Without<Player>)>,
) {
    let candidates: Vec<(Entity, Vec3)> =
        interactables.iter().map(|(entity, transform)| (entity, transform.translation)).collect();
    for (player, transform, current) in &players {
        let wanted =
            CameraFramingTarget(pick_framing_target(transform.translation, &candidates, tuning.framing.radius_m));
        if current != Some(&wanted) {
            commands.entity(player).insert(wanted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_within_the_radius() {
        let e = |i: u32| Entity::from_raw_u32(i).unwrap_or(Entity::PLACEHOLDER);
        let candidates =
            [(e(1), Vec3::new(5.0, 0.0, 0.0)), (e(2), Vec3::new(2.0, 0.0, 0.0)), (e(3), Vec3::new(0.0, 0.0, 9.0))];
        assert_eq!(pick_framing_target(Vec3::ZERO, &candidates, 6.0).map(|(entity, _)| entity), Some(e(2)));
        assert_eq!(pick_framing_target(Vec3::ZERO, &candidates, 1.0), None);
        let tie = [(e(7), Vec3::X), (e(4), Vec3::NEG_X)];
        assert_eq!(pick_framing_target(Vec3::ZERO, &tie, 6.0).map(|(entity, _)| entity), Some(e(4)));
        assert_eq!(pick_framing_target(Vec3::ZERO, &[(e(1), Vec3::splat(f32::NAN))], 6.0), None);
    }
}
