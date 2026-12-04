//! Boot screen character build-up: the Sentinel assembles in real 3D, feet first.
//!
//! A part is spawned once its glTF (with textures) has loaded AND its pivot is below
//! a rising "reveal height" (eased toward the parts progress), so the character grows
//! from the feet up even when files finish out of order. A glowing UI line follows the reveal
//! height and a moss ring marks the feet. Spawning the real parts here also uploads
//! their meshes and textures and compiles their pipelines before the main menu.
//!
//! The root is the shared front-end character (`frontend.rs`, it carries into the lobby); this
//! module only fills it while `AppState::Boot` and finishes it when Boot is left. The growth line
//! and moss ring are loading-only UI (they fade at the title moment; the line flashes with the
//! completion glow pulse). If the armour-parts stage was skipped (no `CharacterParts`), nothing
//! is shown.

use bevy::prelude::*;

use crate::logic::loading::{LoadingPhase, LoadingProgress};
use crate::scene::ui::frontend::drivers::GlowDriver;
use crate::scene::ui::frontend::{GlowTarget, fade_group};
use crate::scene::ui::theme::{GROWTH_GLOW, LEAF_LIGHT, MOSS_RING};
use crate::scene::world::frontend::camera::FrontEndCamera;
use crate::sdk::assets::frontend::{FrontEndTuning, Group};
use crate::sdk::assets::handles::character::{CharacterPart, CharacterParts};
use crate::sdk::assets::plan::LoadingPlan;
use crate::sdk::schedule::{AppState, GameSet};
use crate::sdk::settings::AccessibilitySettings;
use crate::utils::math::cast::u32_to_f32;

use super::frontend::spawn_part;

/// Growth line size (px, Design 1280x720).
const LINE_WIDTH: f32 = 460.0;
const LINE_HEIGHT: f32 = 2.0;
const LINE_GLOW_BLUR: f32 = 18.0;
/// Moss ring size (px).
const RING_WIDTH: f32 = 280.0;
const RING_HEIGHT: f32 = 28.0;
/// The growth line shows for the glow pulse above this pulse value.
const PULSE_VISIBLE: f32 = 1e-3;

/// The character root while it assembles (added by `frontend.rs` in `Boot`).
#[derive(Component, Debug)]
pub struct AssemblyRoot;

/// Current (eased) reveal height in the root's local space (glTF metres, y up).
/// Not finite until the parts are known.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct AssemblyReveal {
    pub y: f32,
}

/// Which `CharacterParts::parts` indices are spawned.
#[derive(Component, Debug, Default, Clone)]
pub struct AssembledParts(pub Vec<bool>);

/// The glowing UI line at the reveal height.
#[derive(Component, Debug)]
pub struct GrowthLine;

/// The UI ring under the character's feet.
#[derive(Component, Debug)]
pub struct MossRing;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::Boot), spawn_assembly_ui)
        .add_systems(OnExit(AppState::Boot), finish_assembly)
        .add_systems(
            Update,
            (advance_reveal, reveal_loaded_parts, place_growth_line)
                .chain()
                .in_set(GameSet::Presentation)
                .run_if(in_state(AppState::Boot).and_then(resource_exists::<LoadingProgress>)),
        );
}

/// The components that make the front-end character root assemble (nothing revealed yet).
pub fn assembly_bundle() -> impl Bundle {
    (AssemblyRoot, AssemblyReveal { y: f32::NEG_INFINITY }, AssembledParts::default())
}

/// The growth line + moss ring UI nodes (hidden until placed), loading-only.
fn spawn_assembly_ui(mut commands: Commands, plan: Option<Res<LoadingPlan>>) {
    // Without a plan nothing loads (the error panel explains): no character, no line.
    if plan.is_none() {
        return;
    }
    let scoped = DespawnOnExit(AppState::Boot);
    commands.spawn((
        Name::new("Growth line"),
        GrowthLine,
        fade_group(Group::LoadingOnly),
        Node {
            position_type: PositionType::Absolute,
            width: px(LINE_WIDTH),
            height: px(LINE_HEIGHT),
            ..default()
        },
        BackgroundGradient::from(LinearGradient::to_right(vec![
            LEAF_LIGHT.with_alpha(0.0).into(),
            LEAF_LIGHT.into(),
            LEAF_LIGHT.with_alpha(0.0).into(),
        ])),
        BoxShadow::new(GROWTH_GLOW, px(0), px(0), px(0), px(LINE_GLOW_BLUR)),
        GlowTarget::default(),
        Visibility::Hidden,
        Pickable::IGNORE,
        scoped.clone(),
    ));
    commands.spawn((
        Name::new("Moss ring"),
        MossRing,
        fade_group(Group::LoadingOnly),
        Node {
            position_type: PositionType::Absolute,
            width: px(RING_WIDTH),
            height: px(RING_HEIGHT),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BorderColor::all(MOSS_RING),
        Visibility::Hidden,
        Pickable::IGNORE,
        scoped,
    ));
}

/// `OnExit(Boot)`: the character carries into the lobby whole: spawn every loaded part the
/// reveal has not reached yet, and stop assembling.
fn finish_assembly(
    mut commands: Commands,
    server: Res<AssetServer>,
    parts: Option<Res<CharacterParts>>,
    tuning: Res<FrontEndTuning>,
    mut roots: Query<(Entity, &mut AssembledParts), With<AssemblyRoot>>,
) {
    for (root, mut spawned) in &mut roots {
        if let Some(parts) = parts.as_deref() {
            if spawned.0.len() != parts.parts.len() {
                spawned.0.resize(parts.parts.len(), false);
            }
            for (part, done) in parts.parts.iter().zip(spawned.0.iter_mut()) {
                if !*done && part_ready(&server, part) {
                    spawn_part(&mut commands, root, part, &tuning.character.visor_part);
                    *done = true;
                }
            }
        }
        commands.entity(root).remove::<(AssemblyRoot, AssemblyReveal, AssembledParts)>();
    }
}

/// Pure: the reveal height for a parts fraction (0.0..=1.0) between the lowest and
/// highest pivot.
fn reveal_target(min_y: f32, max_y: f32, fraction: f32) -> f32 {
    min_y + (max_y - min_y) * fraction.clamp(0.0, 1.0)
}

/// Pure: rises from `current` toward `target` at `rate_per_sec`, never goes down,
/// jumps straight there with `snap` (reduced motion).
fn rise_toward(current: f32, target: f32, rate_per_sec: f32, dt_secs: f32, snap: bool) -> f32 {
    let target = target.max(current);
    if snap {
        return target;
    }
    current + (target - current) * (1.0 - (-rate_per_sec.max(0.0) * dt_secs.max(0.0)).exp())
}

/// Parts done / total of the loading screen (1.0 when there is nothing to count).
fn parts_fraction(progress: &LoadingProgress) -> f32 {
    match progress.item_counts {
        Some(counts) if counts.total > 0 => u32_to_f32(counts.done) / u32_to_f32(counts.total),
        Some(_) => 1.0,
        None => 0.0,
    }
}

fn advance_reveal(
    time: Res<Time<Real>>,
    progress: Res<LoadingProgress>,
    parts: Option<Res<CharacterParts>>,
    plan: Option<Res<LoadingPlan>>,
    a11y: Res<AccessibilitySettings>,
    mut reveals: Query<&mut AssemblyReveal>,
) {
    let (Some(parts), Some(plan)) = (parts, plan) else { return };
    let target = reveal_target(parts.min_pivot_y, parts.max_pivot_y, parts_fraction(&progress));
    for mut reveal in &mut reveals {
        let current = if reveal.y.is_finite() { reveal.y } else { parts.min_pivot_y };
        let next = rise_toward(
            current,
            target,
            plan.presentation.reveal_ease_per_sec,
            time.delta_secs(),
            a11y.reduced_motion,
        );
        reveal.set_if_neq(AssemblyReveal { y: next });
    }
}

/// Spawns every loaded part whose pivot is below the reveal height (plus margin).
fn reveal_loaded_parts(
    mut commands: Commands,
    server: Res<AssetServer>,
    parts: Option<Res<CharacterParts>>,
    plan: Option<Res<LoadingPlan>>,
    tuning: Res<FrontEndTuning>,
    mut roots: Query<(Entity, &AssemblyReveal, &mut AssembledParts), With<AssemblyRoot>>,
) {
    let (Some(parts), Some(plan)) = (parts, plan) else { return };
    let margin = plan.presentation.reveal_margin_m;
    for (root, reveal, mut spawned) in &mut roots {
        if !reveal.y.is_finite() {
            continue;
        }
        if spawned.0.len() != parts.parts.len() {
            spawned.0.resize(parts.parts.len(), false);
        }
        for (part, done) in parts.parts.iter().zip(spawned.0.iter_mut()) {
            if *done {
                continue;
            }
            // Sorted feet first: everything after this one is higher still.
            if part.pivot_y > reveal.y + margin {
                break;
            }
            if part_ready(&server, part) {
                spawn_part(&mut commands, root, part, &tuning.character.visor_part);
                *done = true;
            }
        }
    }
}

/// A part is ready when its whole glTF (meshes AND textures) has loaded. The
/// `#Scene0` sub-asset alone reports loaded before its textures, so check the root
/// file the parts stage tracks; fall back to the scene if that handle is gone.
fn part_ready(server: &AssetServer, part: &CharacterPart) -> bool {
    let root = format!("{}/{}", part.region, part.file);
    match server.get_handle_untyped(root) {
        Some(handle) => server.is_loaded_with_dependencies(handle.id()),
        None => server.is_loaded_with_dependencies(part.scene.id()),
    }
}

/// The line follows the reveal height while the character grows and stays at its last height
/// through the completion glow pulse; the ring marks the feet.
fn place_growth_line(
    cameras: Query<(&Camera, &GlobalTransform), With<FrontEndCamera>>,
    roots: Query<(&AssemblyReveal, &GlobalTransform), With<AssemblyRoot>>,
    progress: Res<LoadingProgress>,
    glow: Query<&GlowDriver>,
    mut lines: Query<(&mut Node, &mut Visibility), (With<GrowthLine>, Without<MossRing>)>,
    mut rings: Query<(&mut Node, &mut Visibility), (With<MossRing>, Without<GrowthLine>)>,
) {
    let to_viewport = |world: Vec3| -> Option<Vec2> {
        let (camera, camera_transform) = cameras.iter().next()?;
        camera.world_to_viewport(camera_transform, world).ok()
    };
    // Only once the parts are known (the reveal height is finite).
    let root = roots.iter().next().filter(|(reveal, _)| reveal.y.is_finite());
    // Shown from the first part until the title moment (then only for its glow pulse, and it
    // fades with the loading-only UI): never hidden and shown again in between.
    let growing = matches!(progress.phase, LoadingPhase::Loading | LoadingPhase::Holding);
    let pulsing = glow.iter().next().is_some_and(|glow| glow.pulse > PULSE_VISIBLE);

    let line_at = root
        .filter(|_| growing || pulsing)
        .and_then(|(reveal, transform)| to_viewport(transform.transform_point(Vec3::new(0.0, reveal.y, 0.0))));
    for (mut node, mut visibility) in &mut lines {
        place(&mut node, &mut visibility, line_at, LINE_WIDTH, LINE_HEIGHT);
    }
    // The root is lifted by the feet offset, so the floor under it is world y = 0.
    let ring_at = root.and_then(|(_, transform)| to_viewport(transform.translation().with_y(0.0)));
    for (mut node, mut visibility) in &mut rings {
        place(&mut node, &mut visibility, ring_at, RING_WIDTH, RING_HEIGHT);
    }
}

/// Centres a UI node of `width` x `height` on a viewport point, or hides it.
fn place(node: &mut Mut<Node>, visibility: &mut Mut<Visibility>, at: Option<Vec2>, width: f32, height: f32) {
    let Some(point) = at else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    let left = px((point.x - width / 2.0).round());
    let top = px((point.y - height / 2.0).round());
    if node.left != left {
        node.left = left;
    }
    if node.top != top {
        node.top = top;
    }
    visibility.set_if_neq(Visibility::Inherited);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn reveal_rises_feet_first_and_never_drops() {
        assert!((reveal_target(-0.9, 0.7, 0.0) - -0.9).abs() < 1e-6);
        assert!((reveal_target(-0.9, 0.7, 1.0) - 0.7).abs() < 1e-6);
        let next = rise_toward(-0.9, 0.7, 4.0, 0.1, false);
        assert!(next > -0.9 && next < 0.7);
        assert_exact_eq!(rise_toward(0.5, 0.0, 4.0, 0.1, false), 0.5);
        assert_exact_eq!(rise_toward(-0.9, 0.7, 4.0, 0.1, true), 0.7);
    }
}
