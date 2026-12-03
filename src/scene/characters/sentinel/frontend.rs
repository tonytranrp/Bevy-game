//! The shared 3D character of the front end: built up at boot (`assembly.rs`), carried into the
//! lobby (FrontEnd-scoped), turned to its 3/4 lobby pose by `TurnDriver`, its visor powered by
//! `GlowDriver`. On the return trip it is spawned whole, already in the lobby pose.
//!
//! Visor glow: the glTF materials are shared assets, so the materials under the visor part are
//! *cloned* for this character (the clones die with it); the clone's emissive texture is its base
//! colour texture, so only the bright red visor lines glow. At power 0 the emissive is black.

use bevy::prelude::*;

use crate::events::messages::frontend::{HeroDocked, HeroId};
use crate::scene::ui::frontend::FrontEndSystems;
use crate::scene::ui::frontend::drivers::{GlowDriver, TurnDriver};
use crate::sdk::assets::frontend::{Channel, FrontEndTuning};
use crate::sdk::assets::handles::character::{CharacterPart, CharacterParts};
use crate::sdk::assets::plan::LoadingPlan;
use crate::sdk::schedule::{AppState, FrontEnd, GameSet};

use super::assembly;

/// Used only when the loading plan is missing (its `character_feet_offset_m` is the real
/// value): the parts are modelled with the feet at y = -0.951.
const FALLBACK_FEET_OFFSET: f32 = 0.9514;

/// Root of the front-end character (its parts are children).
#[derive(Component, Debug)]
pub struct FrontEndHero;

/// The part whose materials glow (named by `frontend.ron` `character.visor_part`).
#[derive(Component, Debug)]
pub struct VisorPart;

/// A mesh under the visor part that uses this character's own material clone.
#[derive(Component, Debug)]
struct VisorMaterial;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(FrontEnd), spawn_hero)
        .add_systems(PostUpdate, (turn_hero, glow_visor).in_set(FrontEndSystems))
        .add_systems(
            Update,
            (
                clone_visor_materials,
                slide_into_environment.run_if(on_message::<HeroDocked>),
            )
                .in_set(GameSet::Presentation)
                .run_if(in_state(FrontEnd)),
        );
}

/// Pure: the root rotation for a turn value (0 = facing the camera, 1 = lobby 3/4 pose).
pub fn hero_rotation(tuning: &FrontEndTuning, turn: f32) -> Quat {
    Quat::from_rotation_y(turn.clamp(0.0, 1.0) * tuning.character.lobby_yaw_degrees.to_radians())
}

/// Pure: the visor emissive at `power` (0..1).
pub fn visor_emissive(tuning: &FrontEndTuning, power: f32) -> LinearRgba {
    let [red, green, blue] = tuning.character.visor_color;
    let strength = tuning.character.visor_peak_nits * power.clamp(0.0, 1.0);
    LinearRgba::new(red * strength, green * strength, blue * strength, 1.0)
}

/// Spawns one part under `root` (tagging the visor part).
pub fn spawn_part(commands: &mut Commands, root: Entity, part: &CharacterPart, visor_part: &str) {
    let mut entity = commands.spawn((
        Name::new(part.object_name.clone()),
        WorldAssetRoot(part.scene.clone()),
        ChildOf(root),
    ));
    if part.object_name == visor_part {
        entity.insert(VisorPart);
    }
}

/// `OnEnter(FrontEnd)`: in `Boot` an empty root that the assembly fills feet first; on the
/// return trip every part at once, already turned to the lobby pose.
fn spawn_hero(
    mut commands: Commands,
    plan: Option<Res<LoadingPlan>>,
    parts: Option<Res<CharacterParts>>,
    tuning: Res<FrontEndTuning>,
    state: Res<State<AppState>>,
) {
    let feet_offset = plan.map_or(FALLBACK_FEET_OFFSET, |plan| plan.presentation.character_feet_offset_m);
    let in_boot = *state.get() == AppState::Boot;
    let turn = if in_boot { Channel::HeroTurn.boot_rest() } else { Channel::HeroTurn.lobby_rest() };
    let root = commands
        .spawn((
            Name::new("Sentinel"),
            FrontEndHero,
            Transform::from_xyz(0.0, feet_offset, 0.0).with_rotation(hero_rotation(&tuning, turn)),
            Visibility::default(),
            DespawnOnExit(FrontEnd),
        ))
        .id();
    if in_boot {
        commands.entity(root).insert(assembly::assembly_bundle());
        return;
    }
    let Some(parts) = parts else {
        warn!("armour parts were not loaded (stage skipped?): the lobby shows no character");
        return;
    };
    for part in &parts.parts {
        spawn_part(&mut commands, root, part, &tuning.character.visor_part);
    }
}

fn turn_hero(
    tuning: Res<FrontEndTuning>,
    turns: Query<&TurnDriver>,
    mut roots: Query<&mut Transform, With<FrontEndHero>>,
) {
    let Some(turn) = turns.iter().next() else { return };
    let rotation = hero_rotation(&tuning, turn.turn);
    for mut transform in &mut roots {
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
    }
}

/// Gives every mesh under the visor part its own material clone (once), with the visor's
/// emissive texture and the current power.
fn clone_visor_materials(
    mut commands: Commands,
    tuning: Res<FrontEndTuning>,
    glow: Query<&GlowDriver>,
    visor_parts: Query<Entity, With<VisorPart>>,
    children: Query<&Children>,
    meshes: Query<&MeshMaterial3d<StandardMaterial>, Without<VisorMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let power = glow.iter().next().map_or(0.0, |glow| glow.visor);
    for part in &visor_parts {
        for entity in children.iter_descendants(part) {
            let Ok(handle) = meshes.get(entity) else { continue };
            let Some(source) = materials.get(&handle.0) else { continue };
            let mut clone = source.clone();
            clone.emissive_texture = clone.base_color_texture.clone();
            clone.emissive = visor_emissive(&tuning, power);
            let clone = materials.add(clone);
            commands.entity(entity).insert((MeshMaterial3d(clone), VisorMaterial));
        }
    }
}

fn glow_visor(
    tuning: Res<FrontEndTuning>,
    glow: Query<&GlowDriver, Changed<GlowDriver>>,
    visor: Query<&MeshMaterial3d<StandardMaterial>, With<VisorMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(glow) = glow.iter().next() else { return };
    let emissive = visor_emissive(&tuning, glow.visor);
    for handle in &visor {
        if let Some(mut material) = materials.get_mut(&handle.0)
            && material.emissive != emissive
        {
            material.emissive = emissive;
        }
    }
}

/// STUB hook: once the lobby environment (valley) exists, the character slides into it from
/// its 3/4 pose here, when the cinematic reports it docked.
fn slide_into_environment(mut docked: MessageReader<HeroDocked>) {
    if docked.read().any(|docked| docked.hero == HeroId::Character) {
        debug!("STUB: the character would slide into the lobby environment now");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_and_visor_follow_the_tuning() {
        let mut tuning = FrontEndTuning::fallback();
        tuning.character.lobby_yaw_degrees = -32.0;
        tuning.character.visor_peak_nits = 1000.0;
        assert_eq!(hero_rotation(&tuning, 0.0), Quat::IDENTITY);
        let (axis, angle) = hero_rotation(&tuning, 1.0).to_axis_angle();
        assert!((angle - 32.0_f32.to_radians()).abs() < 1e-4 && (axis.y.abs() - 1.0).abs() < 1e-4);
        assert_eq!(visor_emissive(&tuning, 0.0), LinearRgba::new(0.0, 0.0, 0.0, 1.0), "off while loading");
        let full = visor_emissive(&tuning, 1.0);
        assert!((full.red - 1000.0).abs() < 1e-3);
    }
}
