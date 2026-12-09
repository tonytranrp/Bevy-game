//! The Sentinel's animation graph and how a [`LocomotionState`] is shown on it.
//!
//! One blend root with: the body clips (idle, air, land, crouch and one per locomotion cycle), masked off the
//! arms; for the cycles with an arm swing a second node of the same clip masked to the arms; the two relaxed
//! arm poses, each masked to its own arm, weighted by what the swings leave (every clip keys all 100 bones, so
//! masks decide which clip owns which bone); and one event-only clip per cycle (footsteps, duration 1 = one
//! loop) that plays at the cycle rate, only the step source's one unpaused, so each contact fires one `Footstep`.
//!
//! Mask groups: 0 = left arm (`Shoulder_Yaw.L` and below), 1 = right arm, 2 = everything else. A set bit
//! in a node's mask excludes that group (Bevy's polarity).
//!
//! Every pose clip is driven by seeking (speed 0): the shared cycle phase picks the walk / run key, the crouch
//! progress the crouch key, the tuck the air key, the landing timer the land key.

use bevy::animation::graph::{AnimationGraph, AnimationNodeIndex};
use bevy::animation::{AnimationTargetId, RepeatAnimation};
use bevy::prelude::*;

use super::config::{CharacterTuning, MAX_CYCLES};
use super::locomotion::{LocomotionState, key_between, landing_key};

/// The left arm's top bone (mask group 0 is it and everything below it).
pub const LEFT_ARM_ROOT: &str = "Shoulder_Yaw.L";
/// The right arm's top bone (mask group 1).
pub const RIGHT_ARM_ROOT: &str = "Shoulder_Yaw.R";
/// The rigid head node (under `Root`, its origin on the neck): what the head look-at turns.
pub const HEAD_NODE: &str = "Body_Head";

/// Which mask group a bone is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyPart {
    LeftArm,
    RightArm,
    Body,
}

impl BodyPart {
    /// The mask group index.
    pub fn group(self) -> u32 {
        match self {
            Self::LeftArm => 0,
            Self::RightArm => 1,
            Self::Body => 2,
        }
    }

    /// The part of a bone, from its name and its ancestors' names (nearest first).
    pub fn of<'a>(name: &'a str, ancestors: impl IntoIterator<Item = &'a str>) -> Self {
        for bone in std::iter::once(name).chain(ancestors) {
            if bone == LEFT_ARM_ROOT {
                return Self::LeftArm;
            }
            if bone == RIGHT_ARM_ROOT {
                return Self::RightArm;
            }
        }
        Self::Body
    }
}

const fn bit(part: BodyPart) -> u64 {
    match part {
        BodyPart::LeftArm => 1,
        BodyPart::RightArm => 1 << 1,
        BodyPart::Body => 1 << 2,
    }
}

/// Mask of a body clip: not the arms.
pub const BODY_MASK: u64 = bit(BodyPart::LeftArm) | bit(BodyPart::RightArm);
/// Mask of the left arm pose: only the left arm.
pub const LEFT_ARM_MASK: u64 = bit(BodyPart::RightArm) | bit(BodyPart::Body);
/// Mask of the right arm pose: only the right arm.
pub const RIGHT_ARM_MASK: u64 = bit(BodyPart::LeftArm) | bit(BodyPart::Body);
/// Mask of an arm swing: both arms, not the body.
pub const ARMS_MASK: u64 = bit(BodyPart::Body);

/// One locomotion cycle's clips.
#[derive(Debug, Clone)]
pub struct CycleClips {
    pub clip: Handle<AnimationClip>,
    /// Event-only clip (duration 1.0 = one loop) firing the cycle's contacts.
    pub steps: Handle<AnimationClip>,
    /// Its arm channels show (arm swing).
    pub arms: bool,
}

/// The clips the graph plays.
#[derive(Debug, Clone)]
pub struct SentinelClips {
    pub idle: Handle<AnimationClip>,
    pub air: Handle<AnimationClip>,
    pub land: Handle<AnimationClip>,
    pub crouch: Handle<AnimationClip>,
    pub left_arm: Handle<AnimationClip>,
    pub right_arm: Handle<AnimationClip>,
    /// In `character.ron` `cycles` order (at most [`MAX_CYCLES`]).
    pub cycles: Vec<CycleClips>,
}

/// The graph nodes of one cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CycleNodes {
    pub body: AnimationNodeIndex,
    pub arms: Option<AnimationNodeIndex>,
    pub steps: AnimationNodeIndex,
}

/// The graph's node of each clip.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SentinelNodes {
    pub idle: AnimationNodeIndex,
    pub air: AnimationNodeIndex,
    pub land: AnimationNodeIndex,
    pub crouch: AnimationNodeIndex,
    pub left_arm: AnimationNodeIndex,
    pub right_arm: AnimationNodeIndex,
    pub cycles: [Option<CycleNodes>; MAX_CYCLES],
}

impl SentinelNodes {
    /// The nodes whose clip time is driven by seeking.
    pub fn posed(&self) -> Vec<AnimationNodeIndex> {
        let mut out = vec![self.idle, self.air, self.land, self.crouch, self.left_arm, self.right_arm];
        for cycle in self.cycles.iter().flatten() {
            out.push(cycle.body);
            out.extend(cycle.arms);
        }
        out
    }

    /// The footstep event nodes.
    pub fn steps(&self) -> impl Iterator<Item = AnimationNodeIndex> + '_ {
        self.cycles.iter().flatten().map(|cycle| cycle.steps)
    }
}

/// Builds the graph; `targets` assigns every animated bone to its mask group.
pub fn build_graph(
    clips: &SentinelClips,
    targets: impl IntoIterator<Item = (AnimationTargetId, BodyPart)>,
) -> (AnimationGraph, SentinelNodes) {
    let mut graph = AnimationGraph::new();
    let root = graph.root;
    for (target, part) in targets {
        graph.add_target_to_mask_group(target, part.group());
    }
    let mut body = |clip: &Handle<AnimationClip>| graph.add_clip_with_mask(clip.clone(), BODY_MASK, 1.0, root);
    let (idle, air, land, crouch) = (body(&clips.idle), body(&clips.air), body(&clips.land), body(&clips.crouch));
    let left_arm = graph.add_clip_with_mask(clips.left_arm.clone(), LEFT_ARM_MASK, 1.0, root);
    let right_arm = graph.add_clip_with_mask(clips.right_arm.clone(), RIGHT_ARM_MASK, 1.0, root);
    let mut cycles = [None; MAX_CYCLES];
    for (slot, cycle) in cycles.iter_mut().zip(&clips.cycles) {
        let body = graph.add_clip_with_mask(cycle.clip.clone(), BODY_MASK, 1.0, root);
        let arms = cycle.arms.then(|| graph.add_clip_with_mask(cycle.clip.clone(), ARMS_MASK, 1.0, root));
        // Event-only clips have no curves: they animate nothing whatever their weight.
        let steps = graph.add_clip(cycle.steps.clone(), 1.0, root);
        *slot = Some(CycleNodes { body, arms, steps });
    }
    (graph, SentinelNodes { idle, air, land, crouch, left_arm, right_arm, cycles })
}

/// Starts every node: posed clips frozen (speed 0, driven by seeks), footstep clips looping.
pub fn start_nodes(player: &mut AnimationPlayer, nodes: &SentinelNodes) {
    for node in nodes.posed() {
        player.start(node).set_speed(0.0).set_weight(0.0).set_repeat(RepeatAnimation::Forever);
    }
    for node in nodes.steps() {
        player.start(node).set_speed(0.0).set_weight(1.0).set_repeat(RepeatAnimation::Forever).pause();
    }
}

fn pose(player: &mut AnimationPlayer, node: AnimationNodeIndex, weight: f32, time: f32) {
    if let Some(active) = player.animation_mut(node) {
        active.set_weight(weight);
        if (active.seek_time() - time).abs() > f32::EPSILON {
            active.seek_to(time);
        }
    }
}

/// Largest drift (loop fraction) between the footstep clip and the cycle phase before it is re-synced.
const STEP_RESYNC: f32 = 0.02;

/// Shows `state` on `player`: weights, seek times, and the footstep clip of the step source.
pub fn apply_state(
    player: &mut AnimationPlayer,
    nodes: &SentinelNodes,
    state: &LocomotionState,
    tuning: &CharacterTuning,
) {
    let w = &state.weights;
    let p = &tuning.poses;
    pose(player, nodes.idle, w.idle, tuning.key_time(state.idle_key(tuning)));
    pose(player, nodes.air, w.air, tuning.key_time(key_between(p.air_keys, state.air_tuck)));
    pose(
        player,
        nodes.land,
        w.land,
        tuning.key_time(state.landing.map_or(0.0, |landing| landing_key(landing, tuning))),
    );
    pose(player, nodes.crouch, w.crouch, tuning.key_time(key_between(p.crouch_keys, state.crouch)));
    let mut swing = 0.0;
    let mut moving = 0.0;
    for (index, (cycle, weight)) in nodes.cycles.iter().zip(w.cycles).enumerate() {
        let Some(cycle) = cycle else { continue };
        let time = tuning.key_time(state.cycle_key(tuning, index));
        pose(player, cycle.body, weight, time);
        if let Some(arms) = cycle.arms {
            pose(player, arms, weight, time);
            swing += weight;
        }
        moving += weight;
    }
    let relaxed = (1.0 - swing).clamp(0.0, 1.0);
    pose(player, nodes.left_arm, relaxed, tuning.key_time(0.0));
    pose(player, nodes.right_arm, relaxed, tuning.key_time(0.0));
    let stepping = state.phase_rate > 0.0 && moving > 0.5;
    for (index, cycle) in nodes.cycles.iter().enumerate() {
        let Some(cycle) = cycle else { continue };
        let Some(active) = player.animation_mut(cycle.steps) else { continue };
        if stepping && state.step_source == index {
            active.set_speed(state.phase_rate);
            if active.is_paused() {
                active.resume();
            }
            let drift = (active.seek_time() - state.phase).abs();
            if drift.min(1.0 - drift) > STEP_RESYNC {
                active.seek_to(state.phase);
            }
        } else if !active.is_paused() {
            active.pause();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::animation::locomotion::LocomotionInput;

    fn clips() -> SentinelClips {
        let h = || Handle::<AnimationClip>::default();
        let tuning = CharacterTuning::fallback();
        SentinelClips {
            idle: h(),
            air: h(),
            land: h(),
            crouch: h(),
            left_arm: h(),
            right_arm: h(),
            cycles: tuning.cycles.iter().map(|c| CycleClips { clip: h(), steps: h(), arms: c.arms }).collect(),
        }
    }

    #[test]
    fn body_parts_by_ancestry() {
        assert_eq!(BodyPart::of("Index_01.L", ["Wrist_Dev.L", "Elbow.L", "Shoulder_Yaw.L", "Root"]), BodyPart::LeftArm);
        assert_eq!(BodyPart::of("Shoulder_Yaw.R", ["Root"]), BodyPart::RightArm);
        assert_eq!(BodyPart::of("Knee.L", ["Hip_Rot.L", "Pelvis", "Root"]), BodyPart::Body);
        assert_eq!(BodyPart::of("Root", []), BodyPart::Body);
    }

    #[test]
    fn masks_give_each_bone_exactly_one_owner_kind() {
        // A body node animates the body group only; each arm node its arm only.
        for (mask, owned) in
            [(BODY_MASK, BodyPart::Body), (LEFT_ARM_MASK, BodyPart::LeftArm), (RIGHT_ARM_MASK, BodyPart::RightArm)]
        {
            for part in [BodyPart::LeftArm, BodyPart::RightArm, BodyPart::Body] {
                let excluded = mask & (1 << part.group()) != 0;
                assert_eq!(!excluded, part == owned, "{mask:#b} {part:?}");
            }
        }
    }

    #[test]
    fn graph_has_every_node_with_its_mask() {
        let knee = AnimationTargetId::from_name(&Name::new("Knee.L"));
        let finger = AnimationTargetId::from_name(&Name::new("Index_01.R"));
        let (graph, nodes) = build_graph(&clips(), [(knee, BodyPart::Body), (finger, BodyPart::RightArm)]);
        assert_eq!(graph.mask_groups.get(&knee).copied(), Some(1 << 2));
        assert_eq!(graph.mask_groups.get(&finger).copied(), Some(1 << 1));
        let run = nodes.cycles[3].expect("run cycle");
        let jog = nodes.cycles[2].expect("jog cycle");
        assert_eq!(jog.arms, None, "the jog has no arm swing");
        for (node, mask) in [
            (run.body, BODY_MASK),
            (run.arms.expect("the run swings its arms"), ARMS_MASK),
            (nodes.crouch, BODY_MASK),
            (nodes.left_arm, LEFT_ARM_MASK),
            (nodes.right_arm, RIGHT_ARM_MASK),
            (run.steps, 0),
        ] {
            assert_eq!(graph.get(node).map(|n| n.mask), Some(mask));
        }
        assert!(nodes.cycles[5].is_none(), "five cycles");
    }

    #[test]
    fn applying_a_state_sets_weights_and_clip_times() {
        let tuning = CharacterTuning::fallback();
        let (_, nodes) = build_graph(&clips(), []);
        let mut player = AnimationPlayer::default();
        start_nodes(&mut player, &nodes);
        let mut state = LocomotionState::default();
        for _ in 0..90 {
            state.step(&LocomotionInput { speed: 4.0, grounded: true, ..Default::default() }, &tuning, 1.0 / 60.0);
        }
        apply_state(&mut player, &nodes, &state, &tuning);
        let weight = |node| player.animation(node).map_or(-1.0, bevy::animation::ActiveAnimation::weight);
        let time = |node| player.animation(node).map_or(-1.0, bevy::animation::ActiveAnimation::seek_time);
        let (run, walk) = (nodes.cycles[3].expect("run"), nodes.cycles[1].expect("walk"));
        assert!((weight(run.body) - 1.0).abs() < 1e-4 && weight(walk.body) < 1e-4);
        assert!((weight(run.arms.expect("arms")) - 1.0).abs() < 1e-4, "the run swings the arms");
        assert!(weight(nodes.left_arm) < 1e-4, "the relaxed pose gives way to the swing");
        // Run key = phase of keys 0..17, at (key + 1) / 24 s.
        let expected = (state.phase * 17.0 + 1.0) / 24.0;
        assert!((time(run.body) - expected).abs() < 1e-5, "{} vs {expected}", time(run.body));
        assert!(time(run.body) >= 1.0 / 24.0, "never in the hold before the first key");
        // Only the run footsteps play, at the cycle rate.
        let steps = |node| player.animation(node).map(|a| (a.is_paused(), a.speed()));
        assert_eq!(steps(run.steps), Some((false, state.phase_rate)));
        assert_eq!(steps(walk.steps).map(|s| s.0), Some(true));
    }
}
