//! Collision groups. Rapier tests groups both ways: two colliders interact only if each one's
//! memberships intersect the other's filter. Colliders without `CollisionGroups` are members of every
//! group and accept every group, so the terrain heightfield and plain props block the camera by default;
//! a prop the camera should pass through (a small plant, a pole that fades instead) gets groups without
//! [`CAMERA_BLOCKER`].

use bevy_rapier3d::prelude::{CollisionGroups, Group};

/// Static world geometry the camera boom must not pass through.
pub const CAMERA_BLOCKER: Group = Group::GROUP_1;
/// The camera's own probe shape (only used in scene queries).
pub const CAMERA_PROBE: Group = Group::GROUP_2;

/// Groups of the camera sweep: a probe that only looks for camera blockers.
pub fn camera_probe_groups() -> CollisionGroups {
    CollisionGroups::new(CAMERA_PROBE, CAMERA_BLOCKER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_are_distinct_and_the_probe_only_sees_blockers() {
        assert!((CAMERA_BLOCKER & CAMERA_PROBE).is_empty());
        let probe = camera_probe_groups();
        assert_eq!(probe.filters, CAMERA_BLOCKER);
        assert!(probe.memberships.contains(CAMERA_PROBE));
    }
}
