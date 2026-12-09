//! Foot IK on the real Sentinel leg geometry (rest transforms from the rig golden fixture, rules from the leg
//! JSONs) standing on Rapier slopes: the solved soles must sit on the ground.

use std::collections::HashMap;
use std::time::Duration;

use bevy::time::TimeUpdateStrategy;
use bevy_rapier3d::prelude::Collider;

use super::binding::{NamedHierarchy, RestNode, bind_rig};
use super::follow::RigFollowSet;
use super::foot_ik::FootIk;
use super::golden::{real_legs, real_rest, real_sample};
use super::*;
use crate::sdk::animation::config::CharacterTuning;
use crate::sdk::physics::PhysicsPlugin;

/// The clip pose the stand-in "animation" writes every frame (as Bevy's animation would).
#[derive(Resource, Clone)]
struct ClipPose {
    root: (Entity, Vec3),
    rotations: Vec<(Entity, Quat)>,
}

fn write_clip_pose(pose: Res<ClipPose>, mut transforms: Query<&mut Transform>) {
    if let Ok(mut root) = transforms.get_mut(pose.root.0) {
        root.translation = pose.root.1;
    }
    for (entity, rotation) in &pose.rotations {
        if let Ok(mut transform) = transforms.get_mut(*entity) {
            transform.rotation = *rotation;
        }
    }
}

struct Scene {
    app: App,
    instance: Entity,
    entity_of: HashMap<String, Entity>,
}

/// A physics world with `ground` colliders and the real rig posed as `clip` sample `sample`, its feet plane at
/// `feet` (the player's origin), facing -Z like the game's model.
fn scene(ground: impl Bundle, feet: Vec3, clip: &str, sample: usize) -> Scene {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)))
        .add_plugins(PhysicsPlugin)
        .add_plugins((follow::plugin, foot_ik::plugin));
    app.world_mut().spawn(ground);
    let tuning = CharacterTuning::fallback();
    let player = app.world_mut().spawn(Transform::from_translation(feet)).id();
    let model = Transform::from_xyz(0.0, -tuning.model.sole_height_m, 0.0)
        .with_rotation(Quat::from_rotation_y(tuning.model.yaw_deg.to_radians()));
    let instance = app.world_mut().spawn((model, ChildOf(player))).id();

    let mut entity_of = HashMap::new();
    let mut nodes = NamedHierarchy::new();
    for (name, parent, rest) in real_rest() {
        let parent_entity = parent.as_ref().and_then(|p| entity_of.get(p).copied()).unwrap_or(instance);
        let entity = app.world_mut().spawn((Name::new(name.clone()), rest, ChildOf(parent_entity))).id();
        nodes.insert(name.clone(), RestNode { entity, rest, parent });
        entity_of.insert(name, entity);
    }
    let (left, right) = real_legs();
    let binding = bind_rig([&left, &right], &nodes).expect("the fixture has every rule bone");
    let (root, rotations) = real_sample(clip, sample).expect("clip sample");
    let pose = ClipPose {
        root: (binding.root.0, root),
        rotations: rotations.into_iter().filter_map(|(name, q)| Some((*entity_of.get(&name)?, q))).collect(),
    };
    app.world_mut().entity_mut(instance).insert((binding, FootIk::new(tuning.foot_ik, tuning.model.sole_height_m)));
    app.insert_resource(pose).add_systems(PostUpdate, write_clip_pose.before(RigFollowSet));
    Scene { app, instance, entity_of }
}

/// A ramp whose top face passes through the origin with this normal.
fn ramp(normal: Vec3) -> impl Bundle {
    let rotation = Quat::from_rotation_arc(Vec3::Y, normal);
    (
        Collider::cuboid(20.0, 0.5, 20.0),
        Transform::from_translation(rotation * Vec3::NEG_Y * 0.5).with_rotation(rotation),
    )
}

/// Height of the plane through the origin with this normal at (x, z).
fn plane_y(normal: Vec3, x: f32, z: f32) -> f32 {
    -(normal.x * x + normal.z * z) / normal.y
}

struct FootCheck {
    /// Ankle height above the ground under it, minus the clip's own ankle height above its flat ground
    /// (scaled by 1 / n.y: the sole lies on the slope) (m).
    gap: f32,
    /// Angle between the sole normal and the clip's sole normal turned onto the ground (deg).
    tilt_error_deg: f32,
    planted: f32,
}

/// Every ankle's world transform after `frames` updates, and the foot IK's state.
fn ankles(scene: &mut Scene, frames: usize) -> (Vec<(Transform, Vec3)>, FootIk) {
    for _ in 0..frames {
        scene.app.update();
    }
    let world = scene.app.world();
    let ik = world.get::<FootIk>(scene.instance).expect("foot ik").clone();
    let binding = world.get::<RigBinding>(scene.instance).expect("binding").clone();
    let out = binding
        .legs
        .iter()
        .map(|leg| {
            let chain = leg.ik.expect("real legs have an IK chain");
            let entity = leg.joints[chain.joints[5]].entity;
            let ankle = world.get::<GlobalTransform>(entity).expect("ankle").compute_transform();
            (ankle, ankle.rotation * chain.foot_up_local)
        })
        .collect();
    let _ = &scene.entity_of;
    (out, ik)
}

/// The clip's own ankles: the same pose on flat ground at y = 0 with the IK off.
fn reference(clip: &str, sample: usize) -> Vec<(Transform, Vec3)> {
    let mut flat = scene(ramp(Vec3::Y), Vec3::ZERO, clip, sample);
    flat.app.world_mut().get_mut::<FootIk>(flat.instance).expect("ik").tuning.enabled = false;
    ankles(&mut flat, 3).0
}

fn check_feet(scene: &mut Scene, normal: Vec3, frames: usize, reference: &[(Transform, Vec3)]) -> Vec<FootCheck> {
    let (feet, ik) = ankles(scene, frames);
    let tilt = Quat::from_rotation_arc(Vec3::Y, normal);
    feet.iter()
        .zip(reference)
        .enumerate()
        .map(|(side, ((ankle, up), (clip_ankle, clip_up)))| {
            assert!(ik.report.ankle_error_m[side] < 5e-3, "solver residual {} m", ik.report.ankle_error_m[side]);
            let ground = plane_y(normal, ankle.translation.x, ankle.translation.z);
            FootCheck {
                gap: ankle.translation.y - ground - clip_ankle.translation.y / normal.y,
                tilt_error_deg: up.angle_between(tilt * *clip_up).to_degrees(),
                planted: ik.report.planted[side],
            }
        })
        .collect()
}

#[test]
fn standing_on_flat_ground_changes_nothing_measurable() {
    let clip = reference("Leg_Cycle_Idle", 0);
    let mut scene = scene(ramp(Vec3::Y), Vec3::ZERO, "Leg_Cycle_Idle", 0);
    for foot in check_feet(&mut scene, Vec3::Y, 30, &clip) {
        assert!(foot.gap.abs() < 0.003, "idle sole on flat ground: gap {} m", foot.gap);
        assert!(foot.tilt_error_deg < 0.5, "unchanged: {} deg", foot.tilt_error_deg);
    }
    let ik = scene.app.world().get::<FootIk>(scene.instance).expect("ik");
    assert!(ik.report.pelvis_drop.abs() < 0.01, "{:?}", ik.report);
}

/// One idle stance on a side slope (the ground rises toward +X, the model's right: it faces -Z), the feet plane
/// where Tnua's disc would hold it, 0.1 m above the ground under the centre.
fn side_slope(slope_deg: f32) -> (Vec<FootCheck>, FootIk) {
    let normal = (Quat::from_rotation_z(slope_deg.to_radians()) * Vec3::Y).normalize();
    let clip = reference("Leg_Cycle_Idle", 0);
    let mut scene = scene(ramp(normal), Vec3::Y * 0.1, "Leg_Cycle_Idle", 0);
    let feet = check_feet(&mut scene, normal, 60, &clip);
    let ik = scene.app.world().get::<FootIk>(scene.instance).expect("ik").clone();
    for foot in &feet {
        println!("side slope {slope_deg}: gap {:.4} m tilt error {:.2} deg", foot.gap, foot.tilt_error_deg);
    }
    (feet, ik)
}

#[test]
fn feet_stand_on_a_12_degree_side_slope_with_the_soles_along_it() {
    let (feet, ik) = side_slope(12.0);
    assert!(ik.report.pelvis_drop < -0.02, "the pelvis drops for the downhill foot: {:?}", ik.report);
    for foot in &feet {
        assert!(foot.planted > 0.9, "idle feet are planted");
        assert!(foot.gap.abs() < 0.01, "sole on the slope: gap {} m ({:?})", foot.gap, ik.report);
        assert!(foot.tilt_error_deg < 3.0, "sole along the slope: {} deg", foot.tilt_error_deg);
    }
}

/// 25 degrees across: the feet stand on it (pelvis down, knees bent); the soles roll only as far as the ankle
/// inversion joint allows (its axis is the oblique subtalar axis, so a sideways roll is limited, as in people):
/// measured 11-13 degrees left of the 25.
#[test]
fn feet_stand_on_a_25_degree_side_slope() {
    let (feet, ik) = side_slope(25.0);
    assert!(ik.report.pelvis_drop < -0.1, "the pelvis drops for the downhill foot: {:?}", ik.report);
    for foot in &feet {
        assert!(foot.planted > 0.9, "idle feet are planted");
        assert!(foot.gap.abs() < 0.015, "sole on the slope: gap {} m ({:?})", foot.gap, ik.report);
        assert!(foot.tilt_error_deg < 15.0, "the sole rolls toward the slope: {} deg left", foot.tilt_error_deg);
    }
}

#[test]
fn walking_up_a_25_degree_slope_keeps_planted_feet_on_it() {
    // Uphill straight ahead (-Z): the ground's normal leans toward +Z.
    let normal = (Quat::from_rotation_x(25f32.to_radians()) * Vec3::Y).normalize();
    let mut checked = 0;
    for sample in 0..12 {
        let clip = reference("Leg_Cycle_Walk", sample);
        let mut scene = scene(ramp(normal), Vec3::Y * 0.1, "Leg_Cycle_Walk", sample);
        for foot in check_feet(&mut scene, normal, 45, &clip) {
            println!("walk {sample}: gap {:.4} tilt {:.2} planted {:.2}", foot.gap, foot.tilt_error_deg, foot.planted);
            if foot.planted > 0.95 {
                assert!(foot.gap.abs() < 0.02, "walk sample {sample}: planted sole gap {} m", foot.gap);
                // The ankle dorsiflexes at most 20 degrees (the leg JSON's human range) and the clip already uses
                // part of it at heel strike, so on a 25 degree climb the sole turns only part of the way (measured
                // 15-22 deg left); it never turns the wrong way.
                assert!(foot.tilt_error_deg < 24.0, "walk sample {sample}: tilt {} deg", foot.tilt_error_deg);
                checked += 1;
            } else {
                // A swinging foot follows the ground under its ankle; its toes may touch the uphill slope.
                assert!(foot.gap > -0.04, "walk sample {sample}: swing foot {} m into the slope", foot.gap);
            }
        }
    }
    assert!(checked >= 8, "planted feet checked: {checked}");
}

#[test]
fn no_weight_in_the_air_leaves_the_clip_pose() {
    let normal = (Quat::from_rotation_z(25f32.to_radians()) * Vec3::Y).normalize();
    let mut scene = scene(ramp(normal), Vec3::Y * 0.1, "Leg_Cycle_Idle", 0);
    for _ in 0..60 {
        scene.app.update();
    }
    assert!(scene.app.world().get::<FootIk>(scene.instance).expect("ik").report.pelvis_drop < -0.1);
    scene.app.world_mut().get_mut::<FootIk>(scene.instance).expect("ik").weight = 0.0;
    for _ in 0..120 {
        scene.app.update();
    }
    let ik = scene.app.world().get::<FootIk>(scene.instance).expect("ik");
    assert!(ik.report.pelvis_drop.abs() < 1e-3 && ik.report.offsets.iter().all(|o| o.abs() < 1e-3), "{:?}", ik.report);
}
