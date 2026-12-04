//! The progress bar and the texts around it (percent, headline, "N / M parts - file").
//! The bar eases toward `LoadingProgress::overall` and never moves backwards.

use bevy::prelude::*;

use crate::logic::loading::{ItemCounts, LoadingProgress, ascii_only};
use crate::scene::ui::frontend::GlowTarget;
use crate::scene::ui::theme::{FILL_GLOW_BLUR, LEAF, LEAF_DARK, LEAF_GLOW, TRACK, TRACK_HEIGHT, TRACK_RADIUS};
use crate::sdk::assets::plan::LoadingPlan;
use crate::sdk::schedule::GameSet;
use crate::sdk::settings::AccessibilitySettings;
use crate::utils::math::cast::f32_to_u32_saturating;

use super::in_loading_screen;

/// Below this distance (in bar fractions) the eased bar snaps onto its target.
const SNAP_EPSILON: f32 = 0.001;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (ease_progress_bars, update_loading_texts)
            .chain()
            .in_set(GameSet::Presentation)
            .run_if(in_loading_screen.and_then(resource_exists::<LoadingProgress>)),
    );
}

/// Shown bar value (0.0..=1.0). Eases toward `LoadingProgress::overall`; never decreases.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub(super) struct DisplayedProgress(pub f32);

/// The filled part of a progress track.
#[derive(Component, Debug)]
pub(super) struct ProgressFill;

/// The empty track around a [`ProgressFill`]; carries the spoken progress label.
#[derive(Component, Debug)]
pub(super) struct ProgressTrack;

/// Which loading value a text shows.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LoadingText {
    /// "62%", from the shown (eased) bar value.
    Percent,
    /// The running stage's headline, e.g. "Loading armour parts".
    Headline,
    /// "87 / 137 parts - `Right_04_Forearm.gltf`" (empty when no stage counts items).
    ItemLine,
}

/// A track `width` pixels wide with its leaf-green fill (shared by every loading screen).
pub(super) fn progress_track(width: f32) -> impl Bundle {
    (
        Name::new("Progress track"),
        ProgressTrack,
        Node {
            width: px(width),
            height: px(TRACK_HEIGHT),
            border_radius: BorderRadius::all(px(TRACK_RADIUS)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(TRACK),
        AccessibleLabel(progress_label(0.0)),
        children![(
            Name::new("Progress fill"),
            ProgressFill,
            DisplayedProgress(0.0),
            Node {
                width: percent(0),
                height: percent(100),
                border_radius: BorderRadius::all(px(TRACK_RADIUS)),
                ..default()
            },
            BackgroundGradient::from(LinearGradient::to_right(vec![LEAF_DARK.into(), LEAF.into()])),
            BoxShadow::new(LEAF_GLOW, px(0), px(0), px(0), px(FILL_GLOW_BLUR)),
            // Flashes with the completion glow pulse (title moment).
            GlowTarget::default(),
        )],
    )
}

/// Whole percent of a 0.0..=1.0 value.
fn whole_percent(fraction: f32) -> u32 {
    // In 0..=100 after the clamp (NaN gives 0).
    f32_to_u32_saturating((fraction.clamp(0.0, 1.0) * 100.0).round())
}

/// "62%".
pub(super) fn percent_text(fraction: f32) -> String {
    format!("{}%", whole_percent(fraction))
}

/// Spoken label of a progress track.
fn progress_label(fraction: f32) -> String {
    format!("Loading progress {}", percent_text(fraction))
}

/// "87 / 137 parts - `Right_04_Forearm.gltf`", or "" when no stage counts items.
/// Printable ASCII only: the default font has no other glyphs.
pub(super) fn item_line(counts: Option<ItemCounts>, current_item: Option<&str>) -> String {
    let Some(counts) = counts else {
        return String::new();
    };
    match current_item {
        Some(file) if !file.is_empty() => {
            format!("{} / {} parts - {}", counts.done, counts.total, ascii_only(file))
        }
        _ => format!("{} / {} parts", counts.done, counts.total),
    }
}

/// Next shown value: eases toward `target` at `rate_per_sec`, never decreases, and
/// jumps straight to the target when `snap` is set (reduced motion).
pub(super) fn ease_toward(shown: f32, target: f32, rate_per_sec: f32, dt_secs: f32, snap: bool) -> f32 {
    let target = target.clamp(0.0, 1.0).max(shown);
    if snap {
        return target;
    }
    let next = shown + (target - shown) * (1.0 - (-rate_per_sec.max(0.0) * dt_secs.max(0.0)).exp());
    if target - next < SNAP_EPSILON { target } else { next }
}

fn ease_progress_bars(
    time: Res<Time<Real>>,
    progress: Res<LoadingProgress>,
    plan: Option<Res<LoadingPlan>>,
    a11y: Res<AccessibilitySettings>,
    mut bars: Query<(&mut DisplayedProgress, &mut Node), With<ProgressFill>>,
) {
    let rate = plan.as_ref().map(|plan| plan.presentation.bar_ease_per_sec);
    let snap = a11y.reduced_motion || rate.is_none();
    for (mut shown, mut node) in &mut bars {
        let next = ease_toward(shown.0, progress.overall, rate.unwrap_or(0.0), time.delta_secs(), snap);
        shown.set_if_neq(DisplayedProgress(next));
        let width = percent(next * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
}

fn update_loading_texts(
    mut commands: Commands,
    progress: Res<LoadingProgress>,
    bars: Query<Ref<DisplayedProgress>>,
    added: Query<(), Added<LoadingText>>,
    mut texts: Query<(&LoadingText, &mut Text)>,
    tracks: Query<(Entity, &AccessibleLabel), With<ProgressTrack>>,
) {
    let bar_changed = bars.iter().any(|bar| bar.is_changed());
    if !(progress.is_changed() || bar_changed || !added.is_empty()) {
        return;
    }
    let shown = bars.iter().map(|bar| bar.0).fold(0.0_f32, f32::max);
    let percent = percent_text(shown);
    let headline = ascii_only(&progress.headline);
    let items = item_line(progress.item_counts, progress.current_item.as_deref());

    for (kind, mut text) in &mut texts {
        let wanted = match kind {
            LoadingText::Percent => &percent,
            LoadingText::Headline => &headline,
            LoadingText::ItemLine => &items,
        };
        if text.0 != *wanted {
            text.0.clone_from(wanted);
        }
    }
    // `AccessibleLabel` is immutable: replace it when the spoken percent changes.
    let label = progress_label(shown);
    for (track, spoken) in &tracks {
        if spoken.0 != label {
            commands.entity(track).insert(AccessibleLabel(label.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::ui::widgets::display_text::display_safe;
    use crate::utils::testing::assert_exact_eq;

    fn printable_ascii(text: &str) -> bool {
        text.chars().all(|c| c.is_ascii_graphic() || c == ' ')
    }

    #[test]
    fn item_line_is_ascii() {
        let counts = Some(ItemCounts { done: 87, total: 137 });
        let line = item_line(counts, Some("Right_04_Forearm.gltf"));
        assert_eq!(line, "87 / 137 parts - Right_04_Forearm.gltf");
        assert!(printable_ascii(&line));

        let odd = item_line(counts, Some("Bras\u{b7}gauche\u{2026}.gltf"));
        assert!(printable_ascii(&odd), "{odd:?}");
        assert_eq!(item_line(counts, None), "87 / 137 parts");
        assert_eq!(item_line(None, Some("x.gltf")), "");

        for fraction in [-1.0, 0.0, 0.004, 0.62, 0.999, 1.0, 7.0] {
            let percent = percent_text(fraction);
            assert!(printable_ascii(&percent), "{percent:?}");
        }
        assert_eq!(percent_text(0.62), "62%");
        assert_eq!(percent_text(2.0), "100%");

        assert!(display_safe("SENTINEL"));
        assert!(!display_safe("v0.1"));
    }

    #[test]
    fn eased_bar_never_moves_backwards_and_snaps() {
        let eased = ease_toward(0.2, 0.8, 6.0, 0.1, false);
        assert!(eased > 0.2 && eased < 0.8);
        assert_exact_eq!(ease_toward(0.5, 0.3, 6.0, 0.1, false), 0.5);
        assert_exact_eq!(ease_toward(0.2, 0.8, 6.0, 0.1, true), 0.8);
        assert_exact_eq!(ease_toward(0.7999, 0.8, 6.0, 0.1, false), 0.8);
    }
}
