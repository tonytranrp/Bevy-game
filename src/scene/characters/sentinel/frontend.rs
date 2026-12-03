//! The shared 3D character of the front end: built up at boot (`assembly.rs`), carried into the
//! lobby (FrontEnd-scoped), turned to its 3/4 lobby pose by `TurnDriver`, its visor powered by
//! `GlowDriver`. On the return trip it is spawned whole, already in the lobby pose.
//!
//! Visor glow: the glTF materials are shared assets, so the materials under the visor part are
//! *cloned* for this character (the clones die with it). Only the materials whose base colour texture
//! has a glow mask (`sdk::assets::handles::visor`: the face's original atlas) are cloned; the clone's
//! emissive texture is that mask (1 on the red eye slits and stripes, 0 elsewhere), so only those
//! texels glow and the rest of the face stays plain armour. Emissive =
//! `visor_color * visor_peak_nits * power`: black at power 0 (loading). Without a loaded mask (stage
//! skipped / failed) nothing is cloned and nothing glows (one warning). The in-game character never
//! gets a clone.

use bevy::prelude::*;

use crate::events::messages::frontend::{HeroDocked, HeroId};
use crate::scene::ui::frontend::FrontEndSystems;
use crate::scene::ui::frontend::drivers::{GlowDriver, TurnDriver};
use crate::sdk::assets::frontend::{Channel, FrontEndTuning};
use crate::sdk::assets::handles::character::{CharacterPart, CharacterParts};
use crate::sdk::assets::handles::visor::VisorMask;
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

/// A mesh under the visor part that uses this character's own (masked, glowing) material clone.
#[derive(Component, Debug)]
#[require(VisorChecked)]
struct VisorMaterial;

/// A mesh under the visor part that `clone_visor_materials` has dealt with (cloned or left as is).
#[derive(Component, Debug, Default)]
struct VisorChecked;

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

/// Gives every mesh under the visor part whose base colour texture has a glow mask its own material
/// clone (once), with the mask as emissive texture and the current power. Other meshes keep their
/// shared material. Waits while a material (or the mask) is still loading.
#[allow(clippy::too_many_arguments, reason = "one pass over the visor meshes needs all of these")]
fn clone_visor_materials(
    mut commands: Commands,
    tuning: Res<FrontEndTuning>,
    server: Res<AssetServer>,
    mask: Option<Res<VisorMask>>,
    glow: Query<&GlowDriver>,
    visor_parts: Query<Entity, With<VisorPart>>,
    children: Query<&Children>,
    meshes: Query<&MeshMaterial3d<StandardMaterial>, Without<VisorChecked>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut warned: Local<bool>,
) {
    let power = glow.iter().next().map_or(0.0, |glow| glow.visor);
    let Some(mask) = mask.filter(|mask| server.is_loaded_with_dependencies(&mask.texture)) else {
        if power > 0.0 && !*warned {
            warn!("visor glow mask is not loaded (stage skipped or failed): the visor does not glow");
            *warned = true;
        }
        return;
    };
    for part in &visor_parts {
        for entity in children.iter_descendants(part) {
            let Ok(handle) = meshes.get(entity) else { continue };
            let Some(source) = materials.get(&handle.0) else { continue };
            let mask_texture = source
                .base_color_texture
                .as_ref()
                .and_then(|texture| server.get_path(texture.id()))
                .and_then(|path| mask.texture_for(&path));
            let Some(mask_texture) = mask_texture else {
                commands.entity(entity).insert(VisorChecked);
                continue;
            };
            let mut clone = source.clone();
            clone.emissive_texture = Some(mask_texture);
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
    use std::time::Duration;

    use bevy::image::{CompressedImageFormats, ImageLoader};
    use bevy::time::{TimePlugin, TimeUpdateStrategy};

    use super::*;
    use crate::sdk::assets::handles::visor::SOURCE_PATH;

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

    /// Head with two meshes like `Body_Head`: the face (base colour = the masked atlas) and the helmet.
    struct Head {
        face: Entity,
        helmet: Entity,
        face_material: Handle<StandardMaterial>,
        helmet_material: Handle<StandardMaterial>,
    }

    fn visor_app() -> (App, Head) {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin { file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")), ..default() },
            TimePlugin,
            bevy::image::ImagePlugin::default(),
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
        .init_asset::<StandardMaterial>()
        .insert_resource(FrontEndTuning::fallback())
        .add_systems(Update, (clone_visor_materials, glow_visor).chain());
        app.register_asset_loader(ImageLoader::new(CompressedImageFormats::NONE));
        app.finish();
        app.cleanup();
        app.world_mut().resource_mut::<FrontEndTuning>().character.visor_peak_nits = 10.0;

        let server = app.world().resource::<AssetServer>().clone();
        let mut material = |path: &'static str| {
            let base_color_texture = Some(server.load::<Image>(path));
            app.world_mut()
                .resource_mut::<Assets<StandardMaterial>>()
                .add(StandardMaterial { base_color_texture, ..default() })
        };
        let face_material = material(SOURCE_PATH);
        let helmet_material = material("Body/textures/Body_Armour_Head_basecolor.jpg");
        let world = app.world_mut();
        world.spawn(GlowDriver { visor: 0.0, pulse: 0.0 });
        let part = world.spawn(VisorPart).id();
        let face = world.spawn((MeshMaterial3d(face_material.clone()), ChildOf(part))).id();
        let helmet = world.spawn((MeshMaterial3d(helmet_material.clone()), ChildOf(part))).id();
        (app, Head { face, helmet, face_material, helmet_material })
    }

    fn material_of(app: &App, entity: Entity) -> Handle<StandardMaterial> {
        app.world().get::<MeshMaterial3d<StandardMaterial>>(entity).expect("mesh material").0.clone()
    }

    fn set_power(app: &mut App, power: f32) {
        let mut drivers = app.world_mut().query::<&mut GlowDriver>();
        for mut driver in drivers.iter_mut(app.world_mut()) {
            driver.visor = power;
        }
    }

    /// Only the face (masked atlas) gets a glowing clone, with the mask as emissive texture; black at power
    /// 0, `visor_color * peak` at power 1; the helmet and the shared materials are never touched.
    #[test]
    fn only_the_masked_material_glows() {
        let (mut app, head) = visor_app();
        let mask = VisorMask::load_linear(app.world().resource::<AssetServer>());
        app.world_mut().insert_resource(mask.clone());
        for _ in 0..100_000 {
            app.update();
            if app.world().get::<VisorMaterial>(head.face).is_some() {
                break;
            }
            std::thread::yield_now();
        }
        let clone = material_of(&app, head.face);
        assert_ne!(clone, head.face_material, "the face uses its own clone");
        assert_eq!(material_of(&app, head.helmet), head.helmet_material, "the helmet keeps its shared material");
        assert!(app.world().get::<VisorChecked>(head.helmet).is_some());
        assert!(app.world().get::<VisorMaterial>(head.helmet).is_none());

        let materials = app.world().resource::<Assets<StandardMaterial>>();
        let glowing = materials.get(&clone).expect("clone");
        assert_eq!(glowing.emissive_texture, Some(mask.texture.clone()), "emissive texture = the mask");
        assert_eq!(glowing.emissive, LinearRgba::new(0.0, 0.0, 0.0, 1.0), "no glow during loading");
        for shared in [&head.face_material, &head.helmet_material] {
            let shared = materials.get(shared).expect("shared");
            assert!(shared.emissive_texture.is_none() && shared.emissive == LinearRgba::BLACK);
        }

        set_power(&mut app, 1.0);
        app.update();
        let materials = app.world().resource::<Assets<StandardMaterial>>();
        let tuning = app.world().resource::<FrontEndTuning>();
        assert_eq!(materials.get(&clone).expect("clone").emissive, visor_emissive(tuning, 1.0));
        assert_eq!(materials.get(&head.face_material).expect("shared").emissive, LinearRgba::BLACK);
    }

    /// No mask resource (stage skipped), or a mask file that never loads: nothing is cloned, nothing glows,
    /// no panic, even at full power.
    #[test]
    fn missing_mask_means_no_glow() {
        for broken in [false, true] {
            let (mut app, head) = visor_app();
            if broken {
                let texture = app.world().resource::<AssetServer>().load("Body/textures/no_such_mask.png");
                app.world_mut().insert_resource(VisorMask { texture });
            }
            set_power(&mut app, 1.0);
            for _ in 0..50 {
                app.update();
            }
            assert_eq!(material_of(&app, head.face), head.face_material);
            assert_eq!(material_of(&app, head.helmet), head.helmet_material);
            assert!(app.world().get::<VisorMaterial>(head.face).is_none());
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            assert!(materials.iter().all(|(_, material)| material.emissive == LinearRgba::BLACK));
        }
    }
}
