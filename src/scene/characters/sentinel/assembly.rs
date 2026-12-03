//! Boot screen character build-up: the Sentinel assembles in real 3D, feet first.
//!
//! A part is spawned once its glTF (with textures) has loaded AND its pivot is below
//! a rising "reveal height" (eased toward the parts progress), so the character grows
//! from the feet up even when files finish out of order. A glowing UI line follows the reveal
//! height and a moss ring marks the feet. Spawning the real parts here also uploads
//! their meshes and textures and compiles their pipelines before the main menu.
//!
//! If the armour-parts stage was skipped (no `CharacterParts`), nothing is shown.
//! Everything here is scoped to `AppState::Boot`.

use bevy::prelude::*;

use crate::logic::loading::{LoadingPhase, LoadingProgress};
use crate::scene::ui::theme::{FOREST, GROWTH_GLOW, LEAF_LIGHT, MOSS_RING};
use crate::sdk::assets::handles::character::{CharacterPart, CharacterParts};
use crate::sdk::assets::plan::LoadingPlan;
use crate::sdk::schedule::{AppState, GameSet};
use crate::sdk::settings::AccessibilitySettings;

// The camera and lights match `scene/world/levels/hub.rs` (camera components, light
// types and shadow settings), so the pipelines compiled here are the menu's.
/// Ambient light on the preview camera (same as the hub camera).
const AMBIENT_BRIGHTNESS: f32 = 120.0;
/// Key light (same as the hub key light).
const KEY_ILLUMINANCE: f32 = 6_000.0;
const KEY_POSITION: Vec3 = Vec3::new(-2.0, 4.0, 3.0);
const KEY_TARGET: Vec3 = Vec3::new(0.0, 1.0, 0.0);
/// Rim light (same as the hub rim light).
const RIM_COLOR: Color = Color::srgb(1.0, 0.25, 0.2);
const RIM_INTENSITY: f32 = 400_000.0;
const RIM_RANGE: f32 = 12.0;
const RIM_POSITION: Vec3 = Vec3::new(1.2, 2.4, -1.8);

/// Growth line size (px, Design 1280x720).
const LINE_WIDTH: f32 = 460.0;
const LINE_HEIGHT: f32 = 2.0;
const LINE_GLOW_BLUR: f32 = 18.0;
/// Moss ring size (px).
const RING_WIDTH: f32 = 280.0;
const RING_HEIGHT: f32 = 28.0;

/// The 3D preview camera of the boot screen.
#[derive(Component, Debug)]
pub struct AssemblyCamera;

/// Parent of the revealed parts, lifted by the plan's feet offset.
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
    app.add_systems(OnEnter(AppState::Boot), spawn_assembly_stage).add_systems(
        Update,
        (advance_reveal, reveal_loaded_parts, place_growth_line)
            .chain()
            .in_set(GameSet::Presentation)
            .run_if(in_state(AppState::Boot).and_then(resource_exists::<LoadingProgress>)),
    );
}

/// Preview camera (order 0, clears to forest), hub-like lights, the assembly root and
/// the growth line + moss ring UI nodes (hidden until placed).
fn spawn_assembly_stage(mut commands: Commands, plan: Option<Res<LoadingPlan>>) {
    let scoped = DespawnOnExit(AppState::Boot);
    let presentation = plan.as_ref().map(|plan| &plan.presentation);
    let camera_transform = presentation.map_or_else(Transform::default, |tuning| {
        Transform::from_translation(Vec3::from_array(tuning.preview_camera_position))
            .looking_at(Vec3::from_array(tuning.preview_camera_target), Vec3::Y)
    });

    // Always spawned: it clears the window behind the boot UI.
    commands.spawn((
        Name::new("Assembly camera"),
        AssemblyCamera,
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(FOREST),
            ..default()
        },
        AmbientLight {
            brightness: AMBIENT_BRIGHTNESS,
            ..default()
        },
        camera_transform,
        scoped.clone(),
    ));
    commands.spawn((
        Name::new("Assembly key light"),
        DirectionalLight {
            illuminance: KEY_ILLUMINANCE,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_translation(KEY_POSITION).looking_at(KEY_TARGET, Vec3::Y),
        scoped.clone(),
    ));
    commands.spawn((
        Name::new("Assembly rim light"),
        PointLight {
            color: RIM_COLOR,
            intensity: RIM_INTENSITY,
            range: RIM_RANGE,
            ..default()
        },
        Transform::from_translation(RIM_POSITION),
        scoped.clone(),
    ));

    // Without a plan nothing loads (the error panel explains): no character.
    let Some(tuning) = presentation else { return };
    commands.spawn((
        Name::new("Assembly"),
        AssemblyRoot,
        AssemblyReveal { y: f32::NEG_INFINITY },
        AssembledParts::default(),
        Transform::from_xyz(0.0, tuning.character_feet_offset_m, 0.0),
        Visibility::default(),
        scoped.clone(),
    ));
    commands.spawn((
        Name::new("Growth line"),
        GrowthLine,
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
        Visibility::Hidden,
        Pickable::IGNORE,
        scoped.clone(),
    ));
    commands.spawn((
        Name::new("Moss ring"),
        MossRing,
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
        Some(counts) if counts.total > 0 => counts.done as f32 / counts.total as f32,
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
                commands.spawn((
                    Name::new(part.object_name.clone()),
                    WorldAssetRoot(part.scene.clone()),
                    ChildOf(root),
                ));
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

#[allow(clippy::type_complexity, reason = "the line and the ring are separate UI nodes")]
fn place_growth_line(
    cameras: Query<(&Camera, &GlobalTransform), With<AssemblyCamera>>,
    roots: Query<(&AssemblyReveal, &GlobalTransform), With<AssemblyRoot>>,
    progress: Res<LoadingProgress>,
    mut lines: Query<(&mut Node, &mut Visibility), (With<GrowthLine>, Without<MossRing>)>,
    mut rings: Query<(&mut Node, &mut Visibility), (With<MossRing>, Without<GrowthLine>)>,
) {
    let to_viewport = |world: Vec3| -> Option<Vec2> {
        let (camera, camera_transform) = cameras.iter().next()?;
        camera.world_to_viewport(camera_transform, world).ok()
    };
    // Only once the parts are known (the reveal height is finite).
    let root = roots.iter().next().filter(|(reveal, _)| reveal.y.is_finite());
    let growing = progress.phase == LoadingPhase::Loading && parts_fraction(&progress) < 1.0;

    let line_at = root
        .filter(|_| growing)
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

    #[test]
    fn reveal_rises_feet_first_and_never_drops() {
        assert!((reveal_target(-0.9, 0.7, 0.0) - -0.9).abs() < 1e-6);
        assert!((reveal_target(-0.9, 0.7, 1.0) - 0.7).abs() < 1e-6);
        let next = rise_toward(-0.9, 0.7, 4.0, 0.1, false);
        assert!(next > -0.9 && next < 0.7);
        assert_eq!(rise_toward(0.5, 0.0, 4.0, 0.1, false), 0.5);
        assert_eq!(rise_toward(-0.9, 0.7, 4.0, 0.1, true), 0.7);
    }
}
