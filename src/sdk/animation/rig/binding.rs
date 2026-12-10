//! Binds the leg rules ([`LegRig`]) to the bone entities of a spawned character: finds every named bone,
//! records its rest local rotation and works out each unlocked axis in the bone's local frame (from the rest
//! rotation of its chain relative to the rig root, as `localAxis` in `leg_rig.html`). A missing bone is an
//! error listing every missing name; the caller keeps its fallback body.

use std::collections::HashMap;

use bevy::prelude::*;

use super::data::LegRig;
use super::maths::{LinkTable, chain_rotation, local_axis};

/// The bone that carries the clips' feet-on-ground height offsets (`root_height_offset_v6`).
pub const ROOT_BONE: &str = "Root";

/// A spawned node, by name: its entity, rest local transform and parent's name (`None` = a top node of the
/// character, directly under the spawned scene root).
#[derive(Debug, Clone, PartialEq)]
pub struct RestNode {
    pub entity: Entity,
    pub rest: Transform,
    pub parent: Option<String>,
}

/// Every named node of one character instance.
pub type NamedHierarchy = HashMap<String, RestNode>;

/// One bound single-axis bone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundBone {
    pub entity: Entity,
    pub rest_local: Quat,
    /// The unlocked axis in the bone's local frame, unit length.
    pub axis_local: Vec3,
}

/// A bound helper bone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundHelper {
    pub bone: BoundBone,
    /// Index of the source in [`BoundLeg::joints`].
    pub source: usize,
    pub k: f32,
}

/// A bound knee link.
#[derive(Debug, Clone, PartialEq)]
pub struct BoundLink {
    pub bone: BoundBone,
    /// Index of the knee in [`BoundLeg::joints`].
    pub knee: usize,
    pub table: LinkTable,
}

/// The foot IK chain of a leg: indices into [`BoundLeg::joints`] in chain order (hip flexion, abduction,
/// rotation, knee, ankle flexion, ankle inversion; each the child of the one before), plus the foot's rest
/// facts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundIkChain {
    pub joints: [usize; 6],
    /// The sole's normal (rig up at rest) in the last chain bone's local frame.
    pub foot_up_local: Vec3,
    /// Rest height of the last chain bone's origin (the ankle) in the rig's top frame (m).
    pub ankle_rest_y: f32,
}

/// The main joint keys of the IK chain, root first.
pub const IK_CHAIN_KEYS: [&str; 6] = ["Hip_Flex", "Hip_Abd", "Hip_Rot", "Knee", "Ankle_Flex", "Ankle_Inv"];

/// One leg bound to its entities (same order as the [`LegRig`] it came from).
#[derive(Debug, Clone, PartialEq)]
pub struct BoundLeg {
    pub joints: Vec<BoundBone>,
    /// Pose limits (radians) of each main joint, same order as `joints`.
    pub limits: Vec<(f32, f32)>,
    pub helpers: Vec<BoundHelper>,
    pub link: BoundLink,
    /// `None` when the rules lack a chain joint (only in reduced test rigs: the real rules require all).
    pub ik: Option<BoundIkChain>,
}

/// Why a character could not be bound to its rig.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RigBindError {
    #[error("bones missing from the spawned character: {}", .0.join(", "))]
    MissingBones(Vec<String>),
    #[error("bone {0}: its axis is degenerate in the bone's frame")]
    DegenerateAxis(String),
    #[error("bone {0}: its parent chain loops")]
    ParentLoop(String),
}

/// The rest rotation of `name` relative to the character's top node (product of the chain's rest local
/// rotations). `Err` if a node of the chain is missing or the chain loops.
pub fn rest_world_rotation(nodes: &NamedHierarchy, name: &str) -> Result<Quat, RigBindError> {
    let mut chain = Vec::new();
    let mut current = Some(name);
    while let Some(bone) = current {
        if chain.len() > nodes.len() {
            return Err(RigBindError::ParentLoop(name.to_owned()));
        }
        let Some(node) = nodes.get(bone) else {
            return Err(RigBindError::MissingBones(vec![bone.to_owned()]));
        };
        chain.push(node.rest.rotation);
        current = node.parent.as_deref();
    }
    chain.reverse();
    Ok(chain_rotation(chain))
}

/// The rest transform of `name` relative to the character's top node (product of the chain's rest local
/// transforms). `Err` if a node of the chain is missing or the chain loops.
pub fn rest_world_transform(nodes: &NamedHierarchy, name: &str) -> Result<Transform, RigBindError> {
    let mut chain = Vec::new();
    let mut current = Some(name);
    while let Some(bone) = current {
        if chain.len() > nodes.len() {
            return Err(RigBindError::ParentLoop(name.to_owned()));
        }
        let Some(node) = nodes.get(bone) else {
            return Err(RigBindError::MissingBones(vec![bone.to_owned()]));
        };
        chain.push(node.rest);
        current = node.parent.as_deref();
    }
    Ok(chain.into_iter().rev().fold(Transform::IDENTITY, |acc, local| acc.mul_transform(local)))
}

/// Every bone `rigs` name that `nodes` lacks (sorted, no duplicates), plus the root bone.
pub fn missing_bones<'a>(rigs: impl IntoIterator<Item = &'a LegRig>, nodes: &NamedHierarchy) -> Vec<String> {
    let mut missing: Vec<String> = rigs
        .into_iter()
        .flat_map(LegRig::bone_names)
        .chain(std::iter::once(ROOT_BONE))
        .filter(|name| !nodes.contains_key(*name))
        .map(str::to_owned)
        .collect();
    missing.sort();
    missing.dedup();
    missing
}

fn bind_bone(nodes: &NamedHierarchy, name: &str, axis_world: Vec3) -> Result<BoundBone, RigBindError> {
    let node = nodes.get(name).ok_or_else(|| RigBindError::MissingBones(vec![name.to_owned()]))?;
    let world = rest_world_rotation(nodes, name)?;
    let axis_local = local_axis(world, axis_world).ok_or_else(|| RigBindError::DegenerateAxis(name.to_owned()))?;
    Ok(BoundBone { entity: node.entity, rest_local: node.rest.rotation, axis_local })
}

/// Binds one leg. Check [`missing_bones`] first to report every missing name at once.
pub fn bind_leg(rig: &LegRig, nodes: &NamedHierarchy) -> Result<BoundLeg, RigBindError> {
    let joints = rig
        .joints
        .iter()
        .map(|joint| bind_bone(nodes, &joint.bone, joint.axis_world))
        .collect::<Result<Vec<_>, _>>()?;
    let helpers = rig
        .helpers
        .iter()
        .map(|helper| {
            Ok(BoundHelper {
                bone: bind_bone(nodes, &helper.bone, helper.axis_world)?,
                source: helper.source,
                k: helper.k,
            })
        })
        .collect::<Result<Vec<_>, RigBindError>>()?;
    let link = BoundLink {
        bone: bind_bone(nodes, &rig.link.bone, rig.link.axis_world)?,
        knee: rig.link.knee,
        table: rig.link.table.clone(),
    };
    let limits = rig.joints.iter().map(|joint| joint.limits_rad).collect();
    Ok(BoundLeg { joints, limits, helpers, link, ik: bind_ik_chain(rig, nodes)? })
}

fn bind_ik_chain(rig: &LegRig, nodes: &NamedHierarchy) -> Result<Option<BoundIkChain>, RigBindError> {
    let index = |key: &str| rig.joints.iter().position(|joint| joint.key == key);
    let mut joints = [0; 6];
    for (slot, key) in joints.iter_mut().zip(IK_CHAIN_KEYS) {
        let Some(found) = index(key) else { return Ok(None) };
        *slot = found;
    }
    let Some(ankle) = rig.joints.get(joints[5]) else { return Ok(None) };
    let rest = rest_world_transform(nodes, &ankle.bone)?;
    let foot_up_local = (rest.rotation.inverse() * Vec3::Y)
        .try_normalize()
        .ok_or_else(|| RigBindError::DegenerateAxis(ankle.bone.clone()))?;
    Ok(Some(BoundIkChain { joints, foot_up_local, ankle_rest_y: rest.translation.y }))
}

/// A character's bound rig: both legs plus the root bone. Lives on the spawned scene root.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct RigBinding {
    pub legs: Vec<BoundLeg>,
    /// The root bone and its rest translation.
    pub root: (Entity, Vec3),
    /// 0..1: how much of the clips' root height offset to cancel (1 = the root stays at rest height, e.g.
    /// in the air, where the feet-on-ground offsets would sink the whole body). Written by the character's
    /// animation rules.
    pub root_rest_blend: f32,
}

/// Binds both legs and the root; every missing bone is listed in one error.
pub fn bind_rig<'a>(
    rigs: impl IntoIterator<Item = &'a LegRig> + Clone,
    nodes: &NamedHierarchy,
) -> Result<RigBinding, RigBindError> {
    let missing = missing_bones(rigs.clone(), nodes);
    if !missing.is_empty() {
        return Err(RigBindError::MissingBones(missing));
    }
    let legs = rigs.into_iter().map(|rig| bind_leg(rig, nodes)).collect::<Result<Vec<_>, _>>()?;
    let root = nodes.get(ROOT_BONE).ok_or_else(|| RigBindError::MissingBones(vec![ROOT_BONE.to_owned()]))?;
    Ok(RigBinding { legs, root: (root.entity, root.rest.translation), root_rest_blend: 0.0 })
}

/// Collects the named nodes under `scene_root` (its children are the character's top nodes; the root's own
/// transform, e.g. a model offset, is not part of the rig). Unnamed nodes are skipped; with duplicate names
/// the first found wins.
pub fn collect_hierarchy(
    scene_root: Entity,
    children: &Query<&Children>,
    nodes: &Query<(&Name, &Transform)>,
) -> NamedHierarchy {
    let mut out = NamedHierarchy::new();
    let mut stack: Vec<(Entity, Option<String>)> =
        children.get(scene_root).map(|kids| kids.iter().map(|kid| (kid, None)).collect()).unwrap_or_default();
    while let Some((entity, parent)) = stack.pop() {
        let name = nodes.get(entity).ok().map(|(name, transform)| {
            let name = name.as_str().to_owned();
            out.entry(name.clone()).or_insert(RestNode { entity, rest: *transform, parent: parent.clone() });
            name
        });
        if let Ok(kids) = children.get(entity) {
            let parent = name.or(parent);
            stack.extend(kids.iter().map(|kid| (kid, parent.clone())));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::animation::rig::data::{HelperBone, KneeLink, LegSide, MainJoint};

    fn node(entity: u32, rotation: Quat, parent: Option<&str>) -> RestNode {
        RestNode {
            entity: Entity::from_raw_u32(entity).unwrap_or(Entity::PLACEHOLDER),
            rest: Transform::from_rotation(rotation),
            parent: parent.map(str::to_owned),
        }
    }

    fn tiny_rig() -> LegRig {
        LegRig {
            side: LegSide::Left,
            joints: vec![MainJoint {
                bone: "Knee.L".into(),
                key: "Knee".into(),
                axis_world: Vec3::X,
                anat_sign: 1.0,
                limits_rad: crate::sdk::animation::rig::data::FULL_RANGE,
            }],
            helpers: vec![HelperBone { bone: "Pad.L".into(), source: 0, k: 0.5, axis_world: Vec3::X }],
            link: KneeLink {
                bone: "Link.L".into(),
                knee: 0,
                axis_world: Vec3::X,
                table: LinkTable::new(vec![(0.0, 0.0), (90.0, 45.0)]).expect("table"),
            },
        }
    }

    fn tiny_hierarchy() -> NamedHierarchy {
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        NamedHierarchy::from([
            ("Root".to_owned(), node(1, Quat::IDENTITY, None)),
            ("Hip.L".to_owned(), node(2, turn, Some("Root"))),
            ("Knee.L".to_owned(), node(3, Quat::IDENTITY, Some("Hip.L"))),
            ("Pad.L".to_owned(), node(4, Quat::IDENTITY, Some("Knee.L"))),
            ("Link.L".to_owned(), node(5, Quat::IDENTITY, Some("Hip.L"))),
        ])
    }

    #[test]
    fn axes_are_expressed_in_the_bone_frame() {
        let binding = bind_rig([&tiny_rig()], &tiny_hierarchy()).expect("bound");
        let knee = binding.legs[0].joints[0];
        // The hip turns the knee's chain 90 degrees about Y, so the knee's local axis is R^-1 * world X.
        let expected = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2).inverse() * Vec3::X;
        assert!((knee.axis_local - expected).length() < 1e-6, "{}", knee.axis_local);
        assert_eq!(binding.root.0, Entity::from_raw_u32(1).unwrap_or(Entity::PLACEHOLDER));
        assert_eq!(binding.legs[0].ik, None, "the tiny rig has no hip / ankle chain");
        assert_eq!(binding.legs[0].limits, vec![crate::sdk::animation::rig::data::FULL_RANGE]);
        crate::utils::testing::assert_exact_eq!(binding.root_rest_blend, 0.0);
    }

    #[test]
    fn every_missing_bone_is_reported() {
        let mut nodes = tiny_hierarchy();
        nodes.remove("Pad.L");
        nodes.remove("Root");
        assert_eq!(
            bind_rig([&tiny_rig()], &nodes),
            Err(RigBindError::MissingBones(vec!["Pad.L".into(), "Root".into()]))
        );
    }

    #[test]
    fn chain_errors() {
        let mut nodes = tiny_hierarchy();
        nodes.insert("Root".into(), node(1, Quat::IDENTITY, Some("Knee.L")));
        assert_eq!(rest_world_rotation(&nodes, "Knee.L"), Err(RigBindError::ParentLoop("Knee.L".into())));
        let mut nodes = tiny_hierarchy();
        nodes.remove("Hip.L");
        assert_eq!(rest_world_rotation(&nodes, "Knee.L"), Err(RigBindError::MissingBones(vec!["Hip.L".into()])));
    }

    #[test]
    fn collect_hierarchy_walks_names_below_the_scene_root() {
        let mut world = World::new();
        let scene_root = world.spawn((Name::new("Instance"), Transform::from_xyz(0.0, -0.95, 0.0))).id();
        let armature = world.spawn((Name::new("Sentinel_Rig"), Transform::IDENTITY, ChildOf(scene_root))).id();
        let root = world.spawn((Name::new("Root"), Transform::IDENTITY, ChildOf(armature))).id();
        let unnamed = world.spawn((Transform::IDENTITY, ChildOf(root))).id();
        let knee = world
            .spawn((Name::new("Knee.L"), Transform::from_rotation(Quat::from_rotation_x(0.3)), ChildOf(unnamed)))
            .id();
        let hierarchy = world
            .run_system_once(move |children: Query<&Children>, nodes: Query<(&Name, &Transform)>| {
                collect_hierarchy(scene_root, &children, &nodes)
            })
            .expect("system");
        assert!(!hierarchy.contains_key("Instance"), "the scene root is not part of the rig");
        assert_eq!(hierarchy.get("Sentinel_Rig").map(|n| n.parent.clone()), Some(None));
        assert_eq!(
            hierarchy.get("Root").map(|n| (n.entity, n.parent.clone())),
            Some((root, Some("Sentinel_Rig".into())))
        );
        assert_eq!(
            hierarchy.get("Knee.L").map(|n| (n.entity, n.parent.clone())),
            Some((knee, Some("Root".into()))),
            "unnamed nodes are skipped"
        );
    }

    use bevy::ecs::system::RunSystemOnce;
}
