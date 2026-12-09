//! Mode rules: which camera mode shows. An override from `CameraModeRequested` (dev free camera, a
//! fixed spot) wins; otherwise aiming shows `Aim`, climbing would show `Traversal` (Phase 2: no climbing
//! yet, and no traversal camera, so it falls back to the orbit), and everything else the orbit. Pause
//! freezes the camera because every rule and camera stage runs only while `GameState::Playing`.
//!
//! The rules only enable / disable the player's virtual cameras; the brain (`sdk/camera/brain.rs`) shows
//! the highest-priority enabled one and blends.

use bevy::prelude::*;

use crate::sdk::camera::modes::fixed::FixedShot;
use crate::sdk::camera::{CameraMode, CameraModeKind, CameraTuning, MovementState, RigInput, VirtualCamera};
use crate::sdk::terrain::TerrainQuery;

/// Priorities of the player's virtual cameras (higher wins when enabled).
pub mod priority {
    pub const ORBIT: i32 = 10;
    pub const AIM: i32 = 20;
    pub const FIXED: i32 = 30;
    #[cfg(feature = "dev")]
    pub const DEV_FREE: i32 = 40;
}

/// A mode forced by `CameraModeRequested` (cleared by requesting the orbit).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CameraModeOverride {
    pub mode: Option<CameraModeKind>,
    /// Fixed spot index (`camera.ron` `spots`) for `Fixed`.
    pub spot: Option<usize>,
}

/// Held this frame (from the Aim action).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AimHeld(pub bool);

/// Pure: the wanted mode. Override > aim > traversal > orbit.
pub fn pick_mode(override_mode: Option<CameraModeKind>, aim_held: bool, movement: MovementState) -> CameraModeKind {
    if let Some(mode) = override_mode {
        return mode;
    }
    if aim_held {
        return CameraModeKind::Aim;
    }
    if movement == MovementState::Climb {
        return CameraModeKind::Traversal;
    }
    CameraModeKind::ThirdPersonOrbit
}

/// Pure: the mode actually shown: `wanted` if a virtual camera of that kind exists, else the orbit.
pub fn effective_mode(wanted: CameraModeKind, available: &[CameraModeKind]) -> CameraModeKind {
    if available.contains(&wanted) { wanted } else { CameraModeKind::ThirdPersonOrbit }
}

/// `CameraSet::Targets`: enables the virtual camera of the effective mode (the orbit always stays
/// enabled as the fallback) and points the fixed camera at its spot.
pub fn apply_mode_rules(
    tuning: Res<CameraTuning>,
    rules: Res<CameraModeOverride>,
    aim: Res<AimHeld>,
    terrain: TerrainQuery,
    brains: Query<&RigInput>,
    mut cameras: Query<&mut VirtualCamera>,
) {
    let available: Vec<CameraModeKind> = cameras.iter().map(VirtualCamera::kind).collect();
    for mut camera in &mut cameras {
        let movement = brains.get(camera.brain).map_or(MovementState::Idle, |input| input.movement);
        let shown = effective_mode(pick_mode(rules.mode, aim.0, movement), &available);
        let kind = camera.kind();
        let enabled = kind == CameraModeKind::ThirdPersonOrbit || kind == shown;
        if camera.enabled != enabled {
            camera.enabled = enabled;
        }
        if let (true, CameraMode::Fixed(shot), Some(spot)) =
            (enabled, &mut camera.mode, rules.spot.and_then(|index| tuning.spots.get(index)))
        {
            let [x, _, z] = spot.position;
            let wanted = FixedShot::from_spot(spot, terrain.height_at(Vec2::new(x, z)));
            if *shot != wanted {
                *shot = wanted;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_order() {
        use CameraModeKind::*;
        assert_eq!(pick_mode(None, false, MovementState::Walk), ThirdPersonOrbit);
        assert_eq!(pick_mode(None, true, MovementState::Walk), Aim);
        assert_eq!(pick_mode(None, false, MovementState::Climb), Traversal);
        assert_eq!(pick_mode(None, true, MovementState::Climb), Aim, "aiming wins over climbing");
        assert_eq!(pick_mode(Some(DevFree), true, MovementState::Walk), DevFree, "an override wins");
        let available = [ThirdPersonOrbit, Aim, Fixed];
        assert_eq!(effective_mode(Traversal, &available), ThirdPersonOrbit, "no traversal camera yet");
        assert_eq!(effective_mode(Aim, &available), Aim);
        assert_eq!(effective_mode(DevFree, &available), ThirdPersonOrbit, "normal builds have no free camera");
    }
}
