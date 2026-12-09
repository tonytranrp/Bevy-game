//! Rig golden test against the baked clips, without the Git LFS glb: `tests/rig_golden/leg_cycles.ron` holds
//! samples of every `Leg_Cycle_*` clip (written by `tests/rig_golden/extract.py`, see its doc). It checks
//! the runtime maths (`maths`, `binding`, `follow`) on the real rule files:
//!
//! - every main joint is a single-axis rotation within [`TOLERANCE_DEG`] (the read-back is the whole story);
//! - the helper rule reproduces the clips' helper bones within [`TOLERANCE_DEG`] (keyframes and between);
//! - the knee link table reproduces the clips' link within [`TOLERANCE_DEG`] at keyframe times;
//! - between keyframes the clips' linearly interpolated link is measured against the live follower: it is
//!   several degrees off (the reason the live follower exists); the test pins that it is above
//!   [`MIN_BETWEEN_ERROR_DEG`] and prints the worst case;
//! - the Root bone never moves horizontally (no root motion to fight the controller).

use std::collections::HashMap;

use bevy::prelude::*;
use serde::Deserialize;

use super::binding::{NamedHierarchy, RestNode, bind_rig};
use super::data::parse_leg_rig;
use super::follow::follower_rotations;
use super::maths::{joint_rotation, read_back};

/// Agreement required with the baked clips (degrees).
const TOLERANCE_DEG: f32 = 0.05;
/// The between-keyframe link error must at least reach this (degrees): proof the live follower matters.
const MIN_BETWEEN_ERROR_DEG: f32 = 3.0;

#[derive(Debug, Deserialize)]
struct Fixture {
    version: u32,
    rest: Vec<RestEntry>,
    bones: Vec<String>,
    clips: Vec<ClipEntry>,
}

#[derive(Debug, Deserialize)]
struct RestEntry {
    name: String,
    parent: Option<String>,
    rotation: (f32, f32, f32, f32),
}

#[derive(Debug, Deserialize)]
struct ClipEntry {
    name: String,
    samples: Vec<Sample>,
}

#[derive(Debug, Deserialize)]
struct Sample {
    time: f32,
    keyframe: bool,
    root: (f32, f32, f32),
    delta: Vec<(f32, f32, f32)>,
}

fn read(path: &str) -> String {
    std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn fixture() -> Fixture {
    ron::from_str(&read("tests/rig_golden/leg_cycles.ron")).expect("fixture parses")
}

fn quat((x, y, z, w): (f32, f32, f32, f32)) -> Quat {
    Quat::from_xyzw(x, y, z, w).normalize()
}

/// A stored delta (w >= 0 implied).
fn delta((x, y, z): (f32, f32, f32)) -> Quat {
    let w = (1.0 - x * x - y * y - z * z).max(0.0).sqrt();
    Quat::from_xyzw(x, y, z, w).normalize()
}

fn angle_deg(a: Quat, b: Quat) -> f32 {
    super::maths::rotation_angle(a, b).to_degrees()
}

#[test]
fn rig_maths_reproduce_the_baked_leg_cycles() {
    let fixture = fixture();
    assert_eq!(fixture.version, 1);
    let left = parse_leg_rig(&read("assets/Rig/leg_left_joints.json")).expect("left");
    let right = parse_leg_rig(&read("assets/Rig/leg_right_joints.json")).expect("right");

    // A stand-in hierarchy: one fake entity per rest node.
    let entity_of: HashMap<&str, Entity> = fixture
        .rest
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            (
                entry.name.as_str(),
                Entity::from_raw_u32(u32::try_from(index).unwrap_or(0) + 1).unwrap_or(Entity::PLACEHOLDER),
            )
        })
        .collect();
    let nodes: NamedHierarchy = fixture
        .rest
        .iter()
        .map(|entry| {
            let entity = entity_of.get(entry.name.as_str()).copied().unwrap_or(Entity::PLACEHOLDER);
            (
                entry.name.clone(),
                RestNode { entity, rest: Transform::from_rotation(quat(entry.rotation)), parent: entry.parent.clone() },
            )
        })
        .collect();
    let binding = bind_rig([&left, &right], &nodes).expect("every rule bone is in the fixture");
    let rest_of = |name: &str| nodes.get(name).map(|node| node.rest.rotation).expect("rest");

    let mut worst_axis = 0.0_f32;
    let mut worst_helper = 0.0_f32;
    let mut worst_link_key = 0.0_f32;
    let mut worst_link_between = (0.0_f32, String::new());
    let mut checked = 0;
    for clip in &fixture.clips {
        for sample in &clip.samples {
            assert_eq!(sample.delta.len(), fixture.bones.len(), "{}", clip.name);
            let rotation_by_entity: HashMap<Entity, Quat> = fixture
                .bones
                .iter()
                .zip(&sample.delta)
                .map(|(bone, d)| (entity_of[bone.as_str()], rest_of(bone) * delta(*d)))
                .collect();
            let where_ = format!("{} t={:.4}", clip.name, sample.time);
            crate::utils::testing::assert_exact_eq!(
                (sample.root.0, sample.root.2),
                (0.0, 0.0),
                "{where_}: no horizontal root motion"
            );

            for (rig, leg) in [&left, &right].into_iter().zip(&binding.legs) {
                for (joint, bound) in rig.joints.iter().zip(&leg.joints) {
                    let q = rotation_by_entity[&bound.entity];
                    let pose = read_back(bound.rest_local, bound.axis_local, q);
                    let off = angle_deg(q, joint_rotation(bound.rest_local, bound.axis_local, pose));
                    assert!(off <= TOLERANCE_DEG, "{where_} {}: {off} deg off its axis", joint.bone);
                    worst_axis = worst_axis.max(off);
                }
                for (entity, wanted) in follower_rotations(leg, |entity| rotation_by_entity.get(&entity).copied()) {
                    let baked = rotation_by_entity[&entity];
                    let error = angle_deg(baked, wanted);
                    if entity == leg.link.bone.entity {
                        if sample.keyframe {
                            assert!(error <= TOLERANCE_DEG, "{where_} {}: link {error} deg", rig.link.bone);
                            worst_link_key = worst_link_key.max(error);
                        } else if error > worst_link_between.0 {
                            worst_link_between = (error, format!("{where_} {}", rig.link.bone));
                        }
                    } else {
                        assert!(error <= TOLERANCE_DEG, "{where_} helper: {error} deg");
                        worst_helper = worst_helper.max(error);
                    }
                }
            }
            checked += 1;
        }
    }
    println!(
        "rig golden: {checked} samples; main joints off-axis max {worst_axis:.4} deg, helpers {worst_helper:.4} deg, \
         link at keyframes {worst_link_key:.4} deg, baked link between keyframes up to {:.2} deg ({})",
        worst_link_between.0, worst_link_between.1
    );
    assert_eq!(fixture.clips.len(), 9, "every Leg_Cycle_* clip");
    assert!(checked >= 9 * 12);
    assert!(
        worst_link_between.0 >= MIN_BETWEEN_ERROR_DEG,
        "the baked link between keyframes was expected to be several degrees off the live follower, got {}",
        worst_link_between.0
    );
}
