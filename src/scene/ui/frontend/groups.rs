//! UI that fades as a group (loading-only UI, the "PRESS ANY KEY" prompt, lobby-only UI) and the
//! completion glow pulse.
//!
//! Layouts mark nodes with [`fade_group`] (or a 3D entity with [`FadeGroup`]); the group drivers
//! set their `UiFade` opacity and `UiTransform` vertical offset (UI) or their scale (3D, e.g.
//! the lobby pedestal grows in; with reduced motion it appears at full size halfway through the
//! fade instead of growing). Nodes with [`GlowTarget`] get a brighter, wider `BoxShadow`
//! at the top of the glow pulse (UI is drawn after post-processing, so Bloom cannot reach it).

use bevy::prelude::*;

use crate::scene::ui::widgets::fade::{FadeKeepsShadow, UiFade};
use crate::sdk::assets::frontend::{FrontEndTuning, Group};
use crate::sdk::settings::AccessibilitySettings;

use super::drivers::{GlowDriver, GroupDriver};

/// Below this opacity a 3D group member is hidden (no zero-scale transform).
const HIDDEN_BELOW: f32 = 1e-3;
/// Reduced motion: a 3D member snaps in (full size) at this opacity.
const SNAP_AT: f32 = 0.5;

/// Member of a fade group.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadeGroup(pub Group);

/// Marks a UI node (and its subtree) as a member of `group`.
pub fn fade_group(group: Group) -> impl Bundle {
    (FadeGroup(group), UiFade::default())
}

/// A node whose glow (`BoxShadow`) flashes with the completion pulse. The base shadow is
/// captured the first time it is driven; the fade leaves the shadow to this system.
#[derive(Component, Debug, Default, Clone, PartialEq)]
#[require(FadeKeepsShadow)]
pub struct GlowTarget {
    base: Option<ShadowStyle>,
}

/// Group opacity/offset onto UI members, opacity onto the scale of 3D members.
#[allow(clippy::type_complexity, reason = "UI members and 3D members are separate queries")]
pub(super) fn apply_groups(
    a11y: Res<AccessibilitySettings>,
    drivers: Query<&GroupDriver>,
    mut ui: Query<(&FadeGroup, &mut UiFade, &mut UiTransform)>,
    mut stage: Query<(&FadeGroup, &mut Transform, &mut Visibility), Without<Node>>,
) {
    let driver_of = |group: Group| drivers.iter().find(|driver| driver.group == group);
    for (member, mut fade, mut transform) in &mut ui {
        let Some(driver) = driver_of(member.0) else { continue };
        fade.set_if_neq(UiFade { alpha: driver.opacity() });
        let translation = Val2::px(0.0, driver.offset);
        if transform.translation != translation {
            transform.translation = translation;
        }
    }
    for (member, mut transform, mut visibility) in &mut stage {
        let Some(driver) = driver_of(member.0) else { continue };
        let opacity = stage_opacity(driver.opacity(), a11y.reduced_motion);
        let scale = Vec3::splat(opacity.max(HIDDEN_BELOW));
        if transform.scale != scale {
            transform.scale = scale;
        }
        visibility.set_if_neq(if opacity < HIDDEN_BELOW { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// Pure: the size share of a 3D member: its group opacity, or 0/1 with reduced motion (no growth).
pub fn stage_opacity(opacity: f32, reduced_motion: bool) -> f32 {
    let opacity = opacity.clamp(0.0, 1.0);
    match (reduced_motion, opacity >= SNAP_AT) {
        (false, _) => opacity,
        (true, true) => 1.0,
        (true, false) => 0.0,
    }
}

/// Pure: the pulsed shadow: blur `+ pulse * extra_blur_px`, alpha `+ pulse * extra_alpha`
/// (capped at 1), then times the group `opacity`.
pub fn pulsed_shadow(base: ShadowStyle, pulse: f32, extra_blur_px: f32, extra_alpha: f32, opacity: f32) -> ShadowStyle {
    let pulse = pulse.clamp(0.0, 1.0);
    let blur_radius = match base.blur_radius {
        Val::Px(blur) => Val::Px(blur + pulse * extra_blur_px),
        other => other,
    };
    let alpha = ((base.color.alpha() + pulse * extra_alpha).min(1.0)) * opacity.clamp(0.0, 1.0);
    ShadowStyle { color: base.color.with_alpha(alpha), blur_radius, ..base }
}

/// Drives the glow of every [`GlowTarget`] (they all belong to the loading-only group).
pub(super) fn apply_glow(
    tuning: Res<FrontEndTuning>,
    glow: Query<&GlowDriver>,
    groups: Query<&GroupDriver>,
    mut targets: Query<(&mut GlowTarget, &mut BoxShadow)>,
) {
    let pulse = glow.iter().next().map_or(0.0, |glow| glow.pulse);
    let opacity = groups
        .iter()
        .find(|driver| driver.group == Group::LoadingOnly)
        .map_or(1.0, GroupDriver::opacity);
    for (mut target, mut shadow) in &mut targets {
        let base = match target.base {
            Some(base) => base,
            None => {
                let Some(first) = shadow.0.first().copied() else { continue };
                target.base = Some(first);
                first
            }
        };
        let style = pulsed_shadow(base, pulse, tuning.glow.extra_blur_px, tuning.glow.extra_alpha, opacity);
        shadow.set_if_neq(BoxShadow(vec![style]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_members_grow_or_snap() {
        assert_eq!(stage_opacity(0.3, false), 0.3);
        assert_eq!(stage_opacity(0.3, true), 0.0);
        assert_eq!(stage_opacity(0.7, true), 1.0);
        assert_eq!(stage_opacity(2.0, false), 1.0);
    }

    #[test]
    fn pulsed_shadow_widens_brightens_and_fades() {
        let base = ShadowStyle {
            color: Color::srgba(0.5, 0.8, 0.4, 0.7),
            blur_radius: Val::Px(12.0),
            ..default()
        };
        assert_eq!(pulsed_shadow(base, 0.0, 22.0, 0.3, 1.0), base, "no pulse: unchanged");
        let peak = pulsed_shadow(base, 1.0, 22.0, 0.3, 1.0);
        assert_eq!(peak.blur_radius, Val::Px(34.0));
        assert!((peak.color.alpha() - 1.0).abs() < 1e-6, "capped at 1");
        let faded = pulsed_shadow(base, 0.0, 22.0, 0.3, 0.5);
        assert!((faded.color.alpha() - 0.35).abs() < 1e-6);
    }
}
