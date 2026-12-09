//! The live rig followers, run every frame after Bevy's animation evaluation (`AnimationSystems`) and
//! before transform propagation (so skinning and every `GlobalTransform` see them the same frame):
//!
//! - the knee link: `Knee_Link_Upper` from the knee's read-back angle through the link table. The clips
//!   key it only at keyframes and interpolate linearly in between, up to ~10 degrees off in fast moves (Run,
//!   Land); computing it live removes that error and keeps it right while clips blend.
//! - the helper bones: `k` times their source joint's read-back angle, so the half-angle rules stay exact
//!   when several clips blend (a blend of two helper rotations is not the helper of the blended joint).
//! - the root height: [`RigBinding::root_rest_blend`] cancels part of the clips' feet-on-ground root offset.

use bevy::prelude::*;
use bevy::transform::TransformSystems;

use super::binding::{BoundLeg, RigBinding};
use super::maths::{helper_pose, joint_rotation, read_back};

/// The live rig's set (`PostUpdate`, after `AnimationSystems`, before `TransformSystems::Propagate`).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RigFollowSet;

/// The stages inside [`RigFollowSet`], in order.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RigStage {
    /// [`cancel_root_height`].
    RootHeight,
    /// Whole-body lean and landing dip (`sdk/animation/secondary.rs`).
    Lean,
    /// Foot IK and pelvis height (`foot_ik.rs`).
    FootIk,
    /// [`follow_rig`]: helpers and the knee link from the final main joints.
    Followers,
    /// Head look-at (`sdk/animation/gaze.rs`), on the final body.
    Gaze,
}

/// Schedules [`cancel_root_height`] and [`follow_rig`] (and orders the stages).
pub fn plugin(app: &mut App) {
    app.configure_sets(PostUpdate, RigFollowSet.after(bevy::app::AnimationSystems).before(TransformSystems::Propagate))
        .configure_sets(
            PostUpdate,
            (RigStage::RootHeight, RigStage::Lean, RigStage::FootIk, RigStage::Followers, RigStage::Gaze)
                .chain()
                .in_set(RigFollowSet),
        )
        .add_systems(PostUpdate, cancel_root_height.in_set(RigStage::RootHeight))
        .add_systems(PostUpdate, follow_rig.in_set(RigStage::Followers));
}

/// The rotations the followers want for one leg, from its main joints' current local rotations:
/// `(entity, rotation)` for every helper, then the link.
pub fn follower_rotations(leg: &BoundLeg, joint_rotation_of: impl Fn(Entity) -> Option<Quat>) -> Vec<(Entity, Quat)> {
    let poses: Vec<Option<f32>> = leg
        .joints
        .iter()
        .map(|joint| joint_rotation_of(joint.entity).map(|q| read_back(joint.rest_local, joint.axis_local, q)))
        .collect();
    let mut out = Vec::with_capacity(leg.helpers.len() + 1);
    for helper in &leg.helpers {
        if let Some(Some(source)) = poses.get(helper.source) {
            let pose = helper_pose(helper.k, *source);
            out.push((helper.bone.entity, joint_rotation(helper.bone.rest_local, helper.bone.axis_local, pose)));
        }
    }
    if let Some(Some(knee)) = poses.get(leg.link.knee) {
        let swing = leg.link.table.swing_deg(knee.to_degrees()).to_radians();
        out.push((leg.link.bone.entity, joint_rotation(leg.link.bone.rest_local, leg.link.bone.axis_local, swing)));
    }
    out
}

/// Writes the helper and link transforms of every bound character.
pub fn follow_rig(bindings: Query<&RigBinding>, mut transforms: Query<&mut Transform>) {
    for binding in &bindings {
        for leg in &binding.legs {
            let wanted = follower_rotations(leg, |entity| transforms.get(entity).ok().map(|t| t.rotation));
            for (entity, rotation) in wanted {
                if let Ok(mut transform) = transforms.get_mut(entity) {
                    transform.rotation = rotation;
                }
            }
        }
    }
}

/// Cancels part of the clips' root height offset ([`RigBinding::root_rest_blend`]).
pub fn cancel_root_height(bindings: Query<&RigBinding>, mut transforms: Query<&mut Transform>) {
    for binding in &bindings {
        let (root, rest) = binding.root;
        let blend = binding.root_rest_blend.clamp(0.0, 1.0);
        if blend > 0.0
            && let Ok(mut transform) = transforms.get_mut(root)
        {
            let y = transform.translation.y + (rest.y - transform.translation.y) * blend;
            transform.translation.y = y;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::animation::animation_curves::{AnimatableCurve, AnimatableKeyframeCurve};
    use bevy::animation::graph::AnimationGraphHandle;
    use bevy::animation::{AnimatedBy, AnimationTargetId, RepeatAnimation, animated_field};
    use bevy::time::{TimePlugin, TimeUpdateStrategy};

    use super::*;
    use crate::sdk::animation::rig::binding::{BoundBone, BoundLink};
    use crate::sdk::animation::rig::maths::LinkTable;

    /// A clip bends a knee 0 -> 90 degrees over 1 s; the link follows through a 2:1 table. After each update,
    /// the link's *global* transform must match this frame's knee: the follower ran after the animation and
    /// before transform propagation.
    #[test]
    fn followers_run_after_the_animation_and_before_propagation() {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin::default(),
            TimePlugin,
            TransformPlugin,
            bevy::animation::AnimationPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(50)))
        .add_plugins(plugin);

        let knee_name = Name::new("Knee");
        let knee_id = AnimationTargetId::from_name(&knee_name);
        let mut clip = AnimationClip::default();
        let curve = AnimatableKeyframeCurve::new([
            (0.0, Quat::IDENTITY),
            (1.0, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        ])
        .expect("curve");
        clip.add_curve_to_target(knee_id, AnimatableCurve::new(animated_field!(Transform::rotation), curve));
        let clip = app.world_mut().resource_mut::<Assets<AnimationClip>>().add(clip);
        let (graph, node) = AnimationGraph::from_clip(clip);
        let graph = app.world_mut().resource_mut::<Assets<AnimationGraph>>().add(graph);
        let mut player = AnimationPlayer::default();
        player.play(node).set_repeat(RepeatAnimation::Forever);

        let root = app.world_mut().spawn((player, AnimationGraphHandle(graph), Transform::default())).id();
        let knee =
            app.world_mut().spawn((knee_name, knee_id, AnimatedBy(root), Transform::default(), ChildOf(root))).id();
        let link = app.world_mut().spawn((Transform::default(), ChildOf(root))).id();
        let bone = |entity| BoundBone { entity, rest_local: Quat::IDENTITY, axis_local: Vec3::X };
        let table = LinkTable::new(vec![(0.0, 0.0), (90.0, 45.0)]).expect("table");
        let leg = BoundLeg {
            joints: vec![bone(knee)],
            limits: vec![crate::sdk::animation::rig::data::FULL_RANGE],
            helpers: Vec::new(),
            link: BoundLink { bone: bone(link), knee: 0, table },
            ik: None,
        };
        app.world_mut().spawn(RigBinding { legs: vec![leg], root: (root, Vec3::ZERO), root_rest_blend: 0.0 });

        let mut checked = 0;
        for _ in 0..15 {
            app.update();
            let knee_rotation = app.world().get::<Transform>(knee).map(|t| t.rotation).expect("knee");
            let (_, knee_angle) = knee_rotation.to_axis_angle();
            if knee_angle < 0.05 {
                continue;
            }
            let expected = Quat::from_rotation_x(knee_angle / 2.0);
            let global = app.world().get::<GlobalTransform>(link).map(GlobalTransform::rotation).expect("link");
            assert!(
                crate::sdk::animation::rig::maths::rotation_angle(global, expected) < 1e-5,
                "link {global} vs knee/2 {expected}"
            );
            checked += 1;
        }
        assert!(checked >= 10, "the knee moved on most frames ({checked})");
    }

    #[test]
    fn root_height_cancel() {
        let mut world = World::new();
        let root = world.spawn(Transform::from_xyz(0.0, -0.3, 0.0)).id();
        world.spawn(RigBinding { legs: Vec::new(), root: (root, Vec3::new(0.0, 0.1, 0.0)), root_rest_blend: 0.5 });
        let _ = bevy::ecs::system::RunSystemOnce::run_system_once(&mut world, cancel_root_height);
        let y = world.get::<Transform>(root).map_or(f32::NAN, |t| t.translation.y);
        assert!((y + 0.1).abs() < 1e-6, "half way from -0.3 to the rest 0.1: {y}");
    }
}
