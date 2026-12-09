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
/// Character bodies (the player's capsule). Not a camera blocker: the boom passes through the Sentinel.
pub const PLAYER_BODY: Group = Group::GROUP_3;

/// The feet's ground rays (only used in scene queries).
pub const GROUND_PROBE: Group = Group::GROUP_4;

/// Groups of the feet's ground rays: everything solid except character bodies (and the camera probe).
pub fn ground_probe_groups() -> CollisionGroups {
    CollisionGroups::new(GROUND_PROBE, Group::ALL.difference(PLAYER_BODY).difference(CAMERA_PROBE))
}

/// Groups of the camera sweep: a probe that only looks for camera blockers.
pub fn camera_probe_groups() -> CollisionGroups {
    CollisionGroups::new(CAMERA_PROBE, CAMERA_BLOCKER)
}

/// Groups of a character body: member of [`PLAYER_BODY`], collides with everything except the camera probe.
pub fn player_body_groups() -> CollisionGroups {
    CollisionGroups::new(PLAYER_BODY, Group::ALL.difference(CAMERA_PROBE))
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

    #[test]
    fn the_camera_probe_never_sees_a_character_body() {
        let (probe, body) = (camera_probe_groups(), player_body_groups());
        assert!((PLAYER_BODY & (CAMERA_BLOCKER | CAMERA_PROBE)).is_empty());
        // Rapier: interaction needs both memberships to be in the other's filter.
        let interacts = probe.memberships.intersects(body.filters) && body.memberships.intersects(probe.filters);
        assert!(!interacts);
        // The feet's ground rays skip the body too, but see the default world colliders.
        let ground = ground_probe_groups();
        assert!(!(ground.memberships.intersects(body.filters) && body.memberships.intersects(ground.filters)));
        assert!(ground.filters.contains(CAMERA_BLOCKER) && (GROUND_PROBE & (CAMERA_PROBE | PLAYER_BODY)).is_empty());
        // The body still collides with the default (all-groups) world colliders.
        assert!(body.filters.intersects(Group::ALL) && body.filters.contains(CAMERA_BLOCKER));
    }
}
