//! The stage checklist: one row per stage with an icon and its label.
//!
//! Icons are nodes, not glyphs (the default font has no check or circle), and each
//! state has its own shape so colour is never the only cue:
//! completed = filled disc with a dot, skipped = ring with a dash, running = turning
//! open ring, pending = thin ring, blocked = rounded square.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::logic::loading::{ActiveLoading, LoadingStageState, StageStatus, ascii_only};
use crate::scene::ui::theme::{
    ACTIVE, ACTIVE_TEXT, DONE_TEXT, ERROR_ACCENT, FOREST_DEEP, LEAF, MUTED, PENDING_RING,
};
use crate::scene::ui::widgets::display_text::default_font;
use crate::sdk::assets::plan::LoadingPlan;
use crate::sdk::schedule::GameSet;
use crate::sdk::settings::AccessibilitySettings;

use super::in_loading_screen;

/// Icon edge length (px).
const ICON_SIZE: f32 = 16.0;
/// Ring thickness (px).
const RING_WIDTH: f32 = 2.0;
/// Corner radius of the blocked (square) icon (px).
const BLOCKED_RADIUS: f32 = 3.0;
/// Gap between icon and label (px).
const ROW_GAP: f32 = 10.0;
/// Label size (px).
const LABEL_PX: f32 = 14.0;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            spawn_stage_rows.run_if(resource_added::<ActiveLoading>),
            update_stage_rows,
            spin_active_icons,
        )
            .chain()
            .in_set(GameSet::Presentation)
            .run_if(in_loading_screen.and_then(resource_exists::<ActiveLoading>)),
    );
}

/// Container the rows are added to (spawned by a screen layout).
#[derive(Component, Debug)]
pub(super) struct StageChecklist;

/// One checklist row, for the stage entity `stage`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct StageRow {
    pub stage: Entity,
}

/// The state icon of a row.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct StageIcon {
    pub stage: Entity,
}

/// The dot or dash inside a [`StageIcon`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct IconInner {
    stage: Entity,
}

/// The label text of a row.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct StageLabel {
    stage: Entity,
}

/// Marks the icon of a running stage; turned by [`spin_active_icons`].
#[derive(Component, Debug)]
pub(super) struct SpinningIcon;

/// How a row looks for one stage status.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RowLook {
    /// Disc/ring (true) or rounded square (false).
    round: bool,
    border_px: f32,
    fill: Color,
    border: BorderColor,
    /// Inner mark: width, height, colour.
    inner: Option<(f32, f32, Color)>,
    spinning: bool,
    text: Color,
}

/// Pure: the look of a row for `status`. With reduced motion the running ring is a
/// closed, still ring with a centre dot.
fn row_look(status: StageStatus, reduced_motion: bool) -> RowLook {
    let ring = |color: Color| RowLook {
        round: true,
        border_px: RING_WIDTH,
        fill: Color::NONE,
        border: BorderColor::all(color),
        inner: None,
        spinning: false,
        text: MUTED,
    };
    match status {
        StageStatus::Completed => RowLook {
            round: true,
            border_px: 0.0,
            fill: LEAF,
            border: BorderColor::DEFAULT,
            inner: Some((6.0, 6.0, FOREST_DEEP)),
            spinning: false,
            text: DONE_TEXT,
        },
        StageStatus::Skipped => RowLook {
            inner: Some((8.0, 2.0, MUTED)),
            ..ring(MUTED)
        },
        StageStatus::Running | StageStatus::RetryWaiting { .. } => RowLook {
            border: if reduced_motion {
                BorderColor::all(ACTIVE)
            } else {
                BorderColor {
                    top: ACTIVE,
                    right: ACTIVE,
                    bottom: Color::NONE,
                    left: ACTIVE,
                }
            },
            // Still ring: a centre dot keeps it distinct from a pending ring.
            inner: reduced_motion.then_some((4.0, 4.0, ACTIVE)),
            spinning: !reduced_motion,
            text: ACTIVE_TEXT,
            ..ring(ACTIVE)
        },
        StageStatus::Pending => ring(PENDING_RING),
        StageStatus::Blocked(_) => RowLook {
            round: false,
            border_px: 0.0,
            fill: ERROR_ACCENT,
            border: BorderColor::DEFAULT,
            inner: None,
            spinning: false,
            text: ACTIVE_TEXT,
        },
    }
}

fn icon_node(look: &RowLook) -> Node {
    Node {
        width: px(ICON_SIZE),
        height: px(ICON_SIZE),
        flex_shrink: 0.0,
        border: UiRect::all(px(look.border_px)),
        border_radius: if look.round {
            BorderRadius::MAX
        } else {
            BorderRadius::all(px(BLOCKED_RADIUS))
        },
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

fn inner_node(look: &RowLook) -> (Node, Color, Visibility) {
    let (width, height, color) = look.inner.unwrap_or((0.0, 0.0, Color::NONE));
    let node = Node {
        width: px(width),
        height: px(height),
        border_radius: BorderRadius::MAX,
        ..default()
    };
    let visibility = if look.inner.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    (node, color, visibility)
}

/// Adds one row per checklist stage, in plan order, to every [`StageChecklist`].
fn spawn_stage_rows(
    mut commands: Commands,
    a11y: Res<AccessibilitySettings>,
    stages: Query<(Entity, &LoadingStageState)>,
    lists: Query<Entity, With<StageChecklist>>,
) {
    let mut shown: Vec<(Entity, &LoadingStageState)> =
        stages.iter().filter(|(_, stage)| stage.show_in_checklist).collect();
    shown.sort_by_key(|(_, stage)| stage.order);

    for list in &lists {
        for &(stage, state) in &shown {
            let look = row_look(state.status, a11y.reduced_motion);
            let (inner, inner_color, inner_visibility) = inner_node(&look);
            let row = commands
                .spawn((
                    Name::new(format!("Stage row {}", state.id)),
                    StageRow { stage },
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: px(ROW_GAP),
                        ..default()
                    },
                    ChildOf(list),
                ))
                .id();
            let icon = commands
                .spawn((
                    Name::new("Stage icon"),
                    StageIcon { stage },
                    icon_node(&look),
                    BackgroundColor(look.fill),
                    look.border,
                    ChildOf(row),
                ))
                .id();
            if look.spinning {
                commands.entity(icon).insert(SpinningIcon);
            }
            commands.spawn((
                Name::new("Stage icon mark"),
                IconInner { stage },
                inner,
                BackgroundColor(inner_color),
                inner_visibility,
                ChildOf(icon),
            ));
            commands.spawn((
                Name::new("Stage label"),
                StageLabel { stage },
                Text::new(ascii_only(&state.label)),
                default_font(LABEL_PX),
                TextColor(look.text),
                ChildOf(row),
            ));
        }
    }
}

#[allow(clippy::type_complexity, reason = "icon, mark and label are separate entities")]
fn update_stage_rows(
    mut commands: Commands,
    a11y: Res<AccessibilitySettings>,
    stages: Query<(Entity, Ref<LoadingStageState>)>,
    mut icons: Query<
        (Entity, &StageIcon, &mut Node, &mut BackgroundColor, &mut BorderColor, &mut UiTransform, Has<SpinningIcon>),
        Without<IconInner>,
    >,
    mut inners: Query<(&IconInner, &mut Node, &mut BackgroundColor, &mut Visibility), Without<StageIcon>>,
    mut labels: Query<(&StageLabel, &mut TextColor)>,
) {
    let refresh_all = a11y.is_changed();
    let looks: Vec<(Entity, RowLook)> = stages
        .iter()
        .filter(|(_, stage)| refresh_all || stage.is_changed())
        .map(|(entity, stage)| (entity, row_look(stage.status, a11y.reduced_motion)))
        .collect();
    if looks.is_empty() {
        return;
    }
    let look_of = |stage: Entity| looks.iter().find(|(entity, _)| *entity == stage).map(|(_, look)| *look);

    for (entity, icon, mut node, mut fill, mut border, mut transform, spinning) in &mut icons {
        let Some(look) = look_of(icon.stage) else { continue };
        node.set_if_neq(icon_node(&look));
        fill.set_if_neq(BackgroundColor(look.fill));
        border.set_if_neq(look.border);
        match (look.spinning, spinning) {
            (true, false) => {
                commands.entity(entity).insert(SpinningIcon);
            }
            (false, true) => {
                commands.entity(entity).remove::<SpinningIcon>();
                transform.set_if_neq(UiTransform::IDENTITY);
            }
            _ => {}
        }
    }
    for (inner, mut node, mut fill, mut visibility) in &mut inners {
        let Some(look) = look_of(inner.stage) else { continue };
        let (wanted, color, shown) = inner_node(&look);
        node.set_if_neq(wanted);
        fill.set_if_neq(BackgroundColor(color));
        visibility.set_if_neq(shown);
    }
    for (label, mut color) in &mut labels {
        let Some(look) = look_of(label.stage) else { continue };
        color.set_if_neq(TextColor(look.text));
    }
}

/// Turns running-stage icons at `spinner_turns_per_sec`; still with reduced motion.
fn spin_active_icons(
    time: Res<Time<Real>>,
    plan: Option<Res<LoadingPlan>>,
    a11y: Res<AccessibilitySettings>,
    mut icons: Query<&mut UiTransform, With<SpinningIcon>>,
) {
    let turns = plan.as_ref().map(|plan| plan.presentation.spinner_turns_per_sec);
    let rotation = match turns {
        Some(turns) if !a11y.reduced_motion => Rot2::radians((time.elapsed_secs() * turns).fract() * TAU),
        _ => Rot2::IDENTITY,
    };
    for mut transform in &mut icons {
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::messages::loading::StageFailure;

    #[test]
    fn every_status_has_its_own_shape() {
        for reduced_motion in [false, true] {
            assert_distinct_shapes(reduced_motion);
        }
    }

    fn assert_distinct_shapes(reduced_motion: bool) {
        let statuses = [
            StageStatus::Pending,
            StageStatus::Running,
            StageStatus::Completed,
            StageStatus::Skipped,
            StageStatus::Blocked(StageFailure::MissingInput),
        ];
        let shapes: Vec<_> = statuses
            .iter()
            .map(|status| {
                let look = row_look(*status, reduced_motion);
                (look.round, look.border_px, look.inner.map(|(w, h, _)| (w, h)), look.spinning)
            })
            .collect();
        for (i, a) in shapes.iter().enumerate() {
            for b in shapes.iter().skip(i + 1) {
                assert_ne!(a, b, "two statuses share a shape (reduced motion {reduced_motion})");
            }
        }
    }

    #[test]
    fn reduced_motion_stops_the_spinner() {
        let look = row_look(StageStatus::Running, true);
        assert!(!look.spinning);
        assert_eq!(look.border, BorderColor::all(ACTIVE));
    }
}
