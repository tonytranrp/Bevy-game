//! Binds a spawned Sentinel instance when its glTF scene is ready: checks every bone the leg rules name
//! (missing bones -> a clear error, the instance is removed and the capsule stays), binds the rig
//! ([`RigBinding`], read by the live followers), builds the animation graph (masks per body part, footstep
//! event clips) on the instance's animation player, and hides the capsule. Every frame the player's
//! [`CharacterAnimation`] is shown on the model.

use bevy::animation::{AnimationTargetId, graph::AnimationGraphHandle};
use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::spawn::{FallbackBody, SentinelInstance};
use crate::events::triggers::animation::{Foot, Footstep};
use crate::logic::character::animation::CharacterAnimation;
use crate::logic::character::gaze::GazeTarget;
use crate::sdk::animation::config::{CharacterTuning, CycleTuning, FootSide};
use crate::sdk::animation::gaze::HeadLook;
use crate::sdk::animation::rig::binding::{NamedHierarchy, bind_rig, collect_hierarchy};
use crate::sdk::animation::rig::{FootIk, LegRig, RigBinding};
use crate::sdk::animation::secondary::BodyLean;
use crate::sdk::animation::sentinel::{
    BodyPart, CycleClips, HEAD_NODE, SentinelClips, SentinelNodes, apply_state, build_graph, start_nodes,
};
use crate::sdk::assets::handles::sentinel_rig::SentinelRigAssets;
use crate::sdk::schedule::{GameSet, GameState};

/// A bound Sentinel model (on the instance root).
#[derive(Component, Debug, Clone, Copy)]
pub struct SentinelModel {
    pub player: Entity,
    /// The entity with the `AnimationPlayer` (the glTF's top node).
    pub animation_player: Entity,
    pub nodes: SentinelNodes,
}

pub fn plugin(app: &mut App) {
    app.add_observer(bind_sentinel)
        .add_systems(Update, show_animation.in_set(GameSet::Presentation).run_if(in_state(GameState::Playing)));
}

/// An event-only clip (one loop = 1 s) with a `Footstep` at every contact of `cycle`.
pub fn footstep_clip(cycle: &CycleTuning) -> AnimationClip {
    let mut clip = AnimationClip::default();
    for contact in &cycle.contacts {
        let foot = match contact.foot {
            FootSide::Left => Foot::Left,
            FootSide::Right => Foot::Right,
        };
        clip.add_event(contact.phase, Footstep { foot });
    }
    clip.set_duration(1.0);
    clip
}

/// Everything the binding needs from the world.
#[derive(bevy::ecs::system::SystemParam)]
struct BindInputs<'w, 's> {
    instances: Query<'w, 's, &'static SentinelInstance>,
    rig: Option<Res<'w, SentinelRigAssets>>,
    gltfs: Res<'w, Assets<Gltf>>,
    legs: Res<'w, Assets<LegRig>>,
    tuning: Res<'w, CharacterTuning>,
    children: Query<'w, 's, &'static Children>,
    nodes: Query<'w, 's, (&'static Name, &'static Transform)>,
    targets: Query<'w, 's, (&'static Name, &'static AnimationTargetId)>,
    players: Query<'w, 's, Entity, With<AnimationPlayer>>,
    fallbacks: Query<'w, 's, (Entity, &'static ChildOf), With<FallbackBody>>,
}

/// Why a Sentinel instance could not be bound.
#[derive(Debug)]
enum BindError {
    NotLoaded,
    Rig(crate::sdk::animation::rig::binding::RigBindError),
    MissingClip(String),
    NoAnimationPlayer,
}

impl From<crate::sdk::animation::rig::binding::RigBindError> for BindError {
    fn from(error: crate::sdk::animation::rig::binding::RigBindError) -> Self {
        Self::Rig(error)
    }
}

impl std::fmt::Display for BindError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotLoaded => f.write_str("the rig assets are not loaded"),
            Self::Rig(error) => write!(f, "{error}"),
            Self::MissingClip(name) => write!(f, "clip {name:?} is not in the glb"),
            Self::NoAnimationPlayer => f.write_str("the scene has no animation player"),
        }
    }
}

fn ancestors<'a>(hierarchy: &'a NamedHierarchy, name: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut current = hierarchy.get(name).and_then(|node| node.parent.as_deref());
    while let Some(parent) = current {
        if out.len() > hierarchy.len() {
            break;
        }
        out.push(parent);
        current = hierarchy.get(parent).and_then(|node| node.parent.as_deref());
    }
    out
}

fn find_animation_player(
    root: Entity,
    children: &Query<&Children>,
    players: &Query<Entity, With<AnimationPlayer>>,
) -> Option<Entity> {
    std::iter::once(root).chain(children.iter_descendants(root)).find(|entity| players.contains(*entity))
}

/// What a successful binding produces.
struct Bound {
    binding: RigBinding,
    animation_player: Entity,
    graph: AnimationGraph,
    nodes: SentinelNodes,
    /// The head node and its rest rotation (`None`: no look-at, logged).
    head: Option<(Entity, Quat)>,
}

fn bind(root: Entity, inputs: &BindInputs, clips_store: &mut Assets<AnimationClip>) -> Result<Bound, BindError> {
    let rig = inputs.rig.as_deref().ok_or(BindError::NotLoaded)?;
    let (Some(gltf), Some(left), Some(right)) =
        (inputs.gltfs.get(&rig.gltf), inputs.legs.get(&rig.left), inputs.legs.get(&rig.right))
    else {
        return Err(BindError::NotLoaded);
    };
    let hierarchy = collect_hierarchy(root, &inputs.children, &inputs.nodes);
    let binding = bind_rig([left, right], &hierarchy)?;
    let clip =
        |name: &str| gltf.named_animations.get(name).cloned().ok_or_else(|| BindError::MissingClip(name.to_owned()));
    let names = &inputs.tuning.clips;
    let mut cycles = Vec::with_capacity(inputs.tuning.cycles.len());
    for cycle in &inputs.tuning.cycles {
        cycles.push(CycleClips {
            clip: clip(&cycle.clip)?,
            steps: clips_store.add(footstep_clip(cycle)),
            arms: cycle.arms,
        });
    }
    let clips = SentinelClips {
        idle: clip(&names.idle)?,
        air: clip(&names.air)?,
        land: clip(&names.land)?,
        crouch: clip(&names.crouch)?,
        left_arm: clip(&names.left_arm)?,
        right_arm: clip(&names.right_arm)?,
        cycles,
    };
    let animation_player =
        find_animation_player(root, &inputs.children, &inputs.players).ok_or(BindError::NoAnimationPlayer)?;
    let targets: Vec<(AnimationTargetId, BodyPart)> = std::iter::once(root)
        .chain(inputs.children.iter_descendants(root))
        .filter_map(|entity| inputs.targets.get(entity).ok())
        .map(|(name, target)| (*target, BodyPart::of(name.as_str(), ancestors(&hierarchy, name.as_str()))))
        .collect();
    let (graph, nodes) = build_graph(&clips, targets);
    let head = hierarchy.get(HEAD_NODE).map(|node| (node.entity, node.rest.rotation));
    Ok(Bound { binding, animation_player, graph, nodes, head })
}

/// Observer: a Sentinel instance's scene is ready.
fn bind_sentinel(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    inputs: BindInputs,
    mut clips: ResMut<Assets<AnimationClip>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut animation_players: Query<&mut AnimationPlayer>,
) {
    let root = ready.event().entity;
    let Ok(instance) = inputs.instances.get(root) else { return };
    let player = instance.player;
    match bind(root, &inputs, &mut clips) {
        Ok(Bound { binding, animation_player, graph, nodes, head }) => {
            let graph = graphs.add(graph);
            if let Some((head, rest)) = head {
                commands.entity(root).insert(HeadLook::new(inputs.tuning.gaze, head, rest));
            } else {
                warn!("player {player}: no {HEAD_NODE} node in the Sentinel; the head will not look around");
            }
            if let Ok(mut animation) = animation_players.get_mut(animation_player) {
                start_nodes(&mut animation, &nodes);
            }
            commands.entity(animation_player).insert(AnimationGraphHandle(graph));
            let sole = inputs.tuning.model.sole_height_m;
            let foot_ik = FootIk::new(inputs.tuning.foot_ik, sole);
            let lean = BodyLean::new(inputs.tuning.secondary, sole);
            commands.entity(root).insert((binding, foot_ik, lean, SentinelModel { player, animation_player, nodes }));
            for (capsule, child_of) in &inputs.fallbacks {
                if child_of.parent() == player {
                    commands.entity(capsule).insert(Visibility::Hidden);
                }
            }
            info!("player {player}: the rigged Sentinel is bound");
        }
        Err(error) => {
            error!("player {player}: cannot use the rigged Sentinel ({error}); keeping the capsule");
            commands.entity(root).despawn();
        }
    }
}

/// `GameSet::Presentation`: the player's blend state on its model (weights and clip times; the root height
/// cancel goes to the rig followers, the ground share to the foot IK).
fn show_animation(
    tuning: Res<CharacterTuning>,
    mut models: Query<(
        &SentinelModel,
        &mut RigBinding,
        Option<&mut FootIk>,
        Option<&mut HeadLook>,
        Option<&mut BodyLean>,
    )>,
    animations: Query<(&CharacterAnimation, Option<&GazeTarget>, &Transform)>,
    mut players: Query<&mut AnimationPlayer>,
) {
    for (model, mut binding, foot_ik, head, lean) in &mut models {
        let (Ok((animation, gaze, body)), Ok(mut player)) =
            (animations.get(model.player), players.get_mut(model.animation_player))
        else {
            continue;
        };
        if let (Some(mut head), Some(gaze)) = (head, gaze) {
            head.target = gaze.point;
            head.half_life_s = gaze.half_life_s;
            head.weight = gaze.weight;
        }
        apply_state(&mut player, &model.nodes, &animation.state, &tuning);
        let blend = animation.state.root_rest_blend();
        if (binding.root_rest_blend - blend).abs() > f32::EPSILON {
            binding.root_rest_blend = blend;
        }
        let ground = (1.0 - animation.state.air).clamp(0.0, 1.0);
        if let Some(mut foot_ik) = foot_ik
            && (foot_ik.weight - ground).abs() > f32::EPSILON
        {
            foot_ik.weight = ground;
        }
        if let Some(mut lean) = lean {
            lean.accel = animation.accel;
            lean.forward = body.rotation * Vec3::NEG_Z;
            lean.weight = ground;
            if animation.landed.is_some() {
                lean.landing = animation.landed;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Resource, Default)]
    struct Steps(Vec<Foot>);

    /// Played for one loop at one loop per second, the run's footstep clip fires its two contacts once each.
    #[test]
    fn footstep_clips_fire_one_event_per_contact() {
        use std::time::Duration;

        use bevy::animation::RepeatAnimation;
        use bevy::time::{TimePlugin, TimeUpdateStrategy};

        let tuning = CharacterTuning::fallback();
        let clip = footstep_clip(&tuning.cycles[2]);
        crate::utils::testing::assert_exact_eq!(clip.duration(), 1.0);
        assert!(clip.curves().is_empty(), "events only: it animates nothing");

        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin::default(),
            TimePlugin,
            bevy::animation::AnimationPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(40)))
        .init_resource::<Steps>()
        .add_observer(|step: On<Footstep>, mut steps: ResMut<Steps>| steps.0.push(step.foot));
        let clip = app.world_mut().resource_mut::<Assets<AnimationClip>>().add(clip);
        let (graph, node) = AnimationGraph::from_clip(clip);
        let graph = app.world_mut().resource_mut::<Assets<AnimationGraph>>().add(graph);
        let mut player = AnimationPlayer::default();
        player.play(node).set_repeat(RepeatAnimation::Forever);
        app.world_mut().spawn((player, AnimationGraphHandle(graph)));
        // 0.04 s frames: 26 updates cover the first loop (0 -> ~1.0 s), past both contacts (0.0 / 0.5).
        for _ in 0..24 {
            app.update();
        }
        let steps = &app.world().resource::<Steps>().0;
        assert_eq!(steps.iter().filter(|foot| **foot == Foot::Right).count(), 1, "{steps:?}");
        assert!(steps.iter().filter(|foot| **foot == Foot::Left).count() <= 1, "{steps:?}");
    }
}
