//! Self fade (`Design/GAME-Camera.md` s9): when the camera comes closer than ~0.6 m the inside of the armour
//! must never show. `scene/camera/fade.rs` computes the player's `FadeAlpha` (1 = opaque); below 1 every
//! visible mesh of the body (the LOD levels, else the base glb meshes, else the capsule) is drawn with its
//! dithered twin (`sdk::render::materials::dither_fade`, screen-door discard in the colour pass AND the
//! depth prepass), at 1 the plain material comes back (the discard costs early-Z, so opaque bodies never
//! pay for it). The shadow proxy keeps its material: the body's shadow stays while it fades.
//!
//! Dev (`--features dev`): `SENTINEL_FORCE_PLAYER_FADE=<0..1>` overrides the alpha (captures).

use std::collections::HashMap;

use bevy::prelude::*;

use super::lod::{ReplacedByLod, ShadowProxy};
use super::sentinel::SentinelModel;
use super::spawn::FallbackBody;
use crate::logic::player::Player;
use crate::scene::camera::fade::FadeAlpha;
use crate::sdk::render::materials::dither_fade::{DitherFadeMaterial, dither_twin};

/// Alphas at or above this draw the plain material (float noise around 1 must not toggle the swap).
const OPAQUE_ALPHA: f32 = 0.999;

/// The self fade's last alpha (on the player; 1 = opaque).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct SelfFaded(pub f32);

/// On a mesh entity drawn with its dither twin: the plain material to restore.
#[derive(Component, Debug, Clone)]
pub struct DitherSwapped(pub Handle<StandardMaterial>);

/// On a body root: the dither twin of each plain material (made once, reused).
#[derive(Component, Debug, Clone, Default)]
pub struct DitherTwins(pub HashMap<AssetId<StandardMaterial>, Handle<DitherFadeMaterial>>);

/// `PostUpdate`: after every `Update` system (so this frame's `FadeAlpha`, written by the camera's fade pass
/// through commands, is seen), before visibility propagation.
pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        apply_self_fade.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
    );
}

/// Pure: the alpha the body is drawn with (`None` = opaque: plain materials).
pub fn dither_alpha(alpha: f32) -> Option<f32> {
    (alpha.is_finite() && alpha < OPAQUE_ALPHA).then(|| alpha.max(0.0))
}

fn forced_alpha() -> Option<f32> {
    if !cfg!(feature = "dev") {
        return None;
    }
    std::env::var("SENTINEL_FORCE_PLAYER_FADE")
        .ok()
        .and_then(|text| text.trim().parse::<f32>().ok())
        .filter(|a| a.is_finite())
}

/// The body root of `player`: its bound Sentinel, else its capsule.
fn body_root(
    player: Entity,
    models: &Query<(Entity, &SentinelModel)>,
    capsules: &Query<(Entity, &ChildOf), With<FallbackBody>>,
) -> Option<Entity> {
    models
        .iter()
        .find(|(_, model)| model.player == player)
        .map(|(root, _)| root)
        .or_else(|| capsules.iter().find(|(_, child_of)| child_of.parent() == player).map(|(capsule, _)| capsule))
}

#[derive(bevy::ecs::system::SystemParam)]
struct Bodies<'w, 's> {
    models: Query<'w, 's, (Entity, &'static SentinelModel)>,
    capsules: Query<'w, 's, (Entity, &'static ChildOf), With<FallbackBody>>,
    children: Query<'w, 's, &'static Children>,
    plain: Query<'w, 's, &'static MeshMaterial3d<StandardMaterial>, (Without<ShadowProxy>, Without<ReplacedByLod>)>,
    swapped: Query<'w, 's, &'static DitherSwapped>,
    twins: Query<'w, 's, &'static mut DitherTwins>,
}

fn apply_self_fade(
    mut commands: Commands,
    players: Query<(Entity, &FadeAlpha, Option<&SelfFaded>), With<Player>>,
    mut bodies: Bodies,
    standard: Res<Assets<StandardMaterial>>,
    mut dithered: ResMut<Assets<DitherFadeMaterial>>,
) {
    let forced = forced_alpha();
    for (player, alpha, last) in &players {
        let alpha = forced.unwrap_or(alpha.0);
        // Applied every frame (cheap: a body has a handful of meshes), so meshes that appear later (a model
        // bound while faded, LOD levels spawned after the bind) get the current state at once.
        if last.is_none_or(|last| last.0.to_bits() != alpha.to_bits()) {
            commands.entity(player).insert(SelfFaded(alpha));
        }
        let Some(root) = body_root(player, &bodies.models, &bodies.capsules) else { continue };
        let meshes: Vec<Entity> = std::iter::once(root).chain(bodies.children.iter_descendants(root)).collect();
        match dither_alpha(alpha) {
            None => {
                for entity in meshes {
                    if let Ok(DitherSwapped(original)) = bodies.swapped.get(entity) {
                        commands
                            .entity(entity)
                            .remove::<(MeshMaterial3d<DitherFadeMaterial>, DitherSwapped)>()
                            .insert(MeshMaterial3d(original.clone()));
                    }
                }
            }
            Some(alpha) => {
                let mut twins = bodies.twins.get(root).map(|twins| twins.0.clone()).unwrap_or_default();
                for entity in meshes {
                    let Ok(MeshMaterial3d(plain)) = bodies.plain.get(entity) else { continue };
                    let twin = twins.entry(plain.id()).or_insert_with(|| {
                        let base = standard.get(plain).cloned().unwrap_or_default();
                        dithered.add(dither_twin(&base, alpha))
                    });
                    commands
                        .entity(entity)
                        .remove::<MeshMaterial3d<StandardMaterial>>()
                        .insert((MeshMaterial3d(twin.clone()), DitherSwapped(plain.clone())));
                }
                for twin in twins.values() {
                    if let Some(material) = dithered.get(twin)
                        && (material.extension.params.x - alpha).abs() > f32::EPSILON
                        && let Some(mut material) = dithered.get_mut(twin)
                    {
                        material.extension.params.x = alpha;
                    }
                }
                match bodies.twins.get_mut(root) {
                    Ok(mut stored) => stored.0 = twins,
                    Err(_) => {
                        commands.entity(root).insert(DitherTwins(twins));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opaque_at_one_dithered_below() {
        assert_eq!(dither_alpha(1.0), None);
        assert_eq!(dither_alpha(0.9995), None);
        assert_eq!(dither_alpha(f32::NAN), None);
        assert!(dither_alpha(0.5).is_some_and(|a| (a - 0.5).abs() < 1e-6));
        assert!(dither_alpha(-0.2).is_some_and(|a| a.abs() < 1e-6));
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<StandardMaterial>()
            .init_asset::<DitherFadeMaterial>()
            .add_systems(Update, apply_self_fade);
        app
    }

    /// The capsule (a body without a model) swaps to its twin below 1, back at 1, and reuses one twin.
    #[test]
    fn capsule_material_swaps_to_its_twin_and_back() {
        let mut app = app();
        let plain = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let player = app.world_mut().spawn((Player, FadeAlpha(1.0))).id();
        let capsule = app.world_mut().spawn((FallbackBody, MeshMaterial3d(plain.clone()), ChildOf(player))).id();
        app.update();
        assert!(app.world().get::<MeshMaterial3d<StandardMaterial>>(capsule).is_some(), "opaque: plain");

        app.world_mut().entity_mut(player).insert(FadeAlpha(0.4));
        app.update();
        let twin = app.world().get::<MeshMaterial3d<DitherFadeMaterial>>(capsule).expect("twin").0.clone();
        assert!(app.world().get::<MeshMaterial3d<StandardMaterial>>(capsule).is_none());
        let params = app.world().resource::<Assets<DitherFadeMaterial>>().get(&twin).expect("asset").extension.params;
        assert!((params.x - 0.4).abs() < 1e-6);

        app.world_mut().entity_mut(player).insert(FadeAlpha(0.1));
        app.update();
        let params = app.world().resource::<Assets<DitherFadeMaterial>>().get(&twin).expect("asset").extension.params;
        assert!((params.x - 0.1).abs() < 1e-6, "the same twin follows the alpha");
        assert_eq!(app.world().resource::<Assets<DitherFadeMaterial>>().len(), 1, "one twin per plain material");

        app.world_mut().entity_mut(player).insert(FadeAlpha(1.0));
        app.update();
        assert_eq!(app.world().get::<MeshMaterial3d<StandardMaterial>>(capsule).map(|m| m.0.id()), Some(plain.id()));
        assert!(app.world().get::<DitherSwapped>(capsule).is_none());
    }

    /// With a model, its meshes fade but the shadow proxy and the replaced base meshes are left alone.
    #[test]
    fn model_meshes_fade_but_the_shadow_proxy_keeps_its_material() {
        let mut app = app();
        let plain = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let player = app.world_mut().spawn((Player, FadeAlpha(0.5))).id();
        let node = AnimationNodeIndex::new(0);
        let nodes = crate::sdk::animation::sentinel::SentinelNodes {
            idle: node,
            walk: node,
            run: node,
            air: node,
            land: node,
            crouch: node,
            left_arm: node,
            right_arm: node,
            walk_steps: node,
            run_steps: node,
        };
        let root = app
            .world_mut()
            .spawn((SentinelModel { player, animation_player: Entity::PLACEHOLDER, nodes }, ChildOf(player)))
            .id();
        let level = app.world_mut().spawn((MeshMaterial3d(plain.clone()), ChildOf(root))).id();
        let proxy = app.world_mut().spawn((ShadowProxy, MeshMaterial3d(plain.clone()), ChildOf(root))).id();
        let base = app.world_mut().spawn((ReplacedByLod, MeshMaterial3d(plain.clone()), ChildOf(root))).id();
        app.update();
        assert!(app.world().get::<MeshMaterial3d<DitherFadeMaterial>>(level).is_some());
        assert!(app.world().get::<MeshMaterial3d<StandardMaterial>>(proxy).is_some(), "shadow stays");
        assert!(app.world().get::<MeshMaterial3d<StandardMaterial>>(base).is_some());
    }
}
