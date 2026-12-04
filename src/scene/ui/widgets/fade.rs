//! Fading a whole UI subtree.
//!
//! Bevy UI has no opacity for a subtree, so [`UiFade`] on a root scales the alpha of every colour
//! below it (text, background, border, box shadow, background gradient stops). The colours seen
//! the first time a node is faded are kept as its base ([`FadeBase`]); at alpha 1.0 the bases are
//! written back and forgotten, so other systems (button styling, ...) own the colours again.
//! A node with [`FadeKeepsShadow`] keeps its `BoxShadow` (another system animates it).

use bevy::prelude::*;

/// Opacity of this node and everything below it (0.0..=1.0).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct UiFade {
    pub alpha: f32,
}

impl Default for UiFade {
    fn default() -> Self {
        Self { alpha: 1.0 }
    }
}

/// The fade leaves this node's `BoxShadow` alone.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct FadeKeepsShadow;

/// Runs [`apply_ui_fades`] (`PostUpdate`, after everything that sets colours in `Update`).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UiFadeSystems;

/// The colours of a node before it was first faded.
#[derive(Component, Debug, Clone, PartialEq)]
struct FadeBase {
    text: Option<Color>,
    background: Option<Color>,
    border: Option<BorderColor>,
    shadow: Option<BoxShadow>,
    gradient: Option<BackgroundGradient>,
}

/// The alpha last written to a subtree.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct FadeApplied(f32);

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, apply_ui_fades.in_set(UiFadeSystems));
}

type FadeTargets<'a> = (
    Option<&'a mut TextColor>,
    Option<&'a mut BackgroundColor>,
    Option<&'a mut BorderColor>,
    Option<&'a mut BoxShadow>,
    Option<&'a mut BackgroundGradient>,
    Option<&'a FadeBase>,
    Has<FadeKeepsShadow>,
);

/// Pure: `color` with its alpha multiplied by `alpha`.
pub fn faded(color: Color, alpha: f32) -> Color {
    color.with_alpha(color.alpha() * alpha.clamp(0.0, 1.0))
}

fn faded_border(border: BorderColor, alpha: f32) -> BorderColor {
    BorderColor {
        top: faded(border.top, alpha),
        right: faded(border.right, alpha),
        bottom: faded(border.bottom, alpha),
        left: faded(border.left, alpha),
    }
}

fn faded_shadow(shadow: &BoxShadow, alpha: f32) -> BoxShadow {
    BoxShadow(
        shadow
            .0
            .iter()
            .map(|style| ShadowStyle { color: faded(style.color, alpha), ..*style })
            .collect(),
    )
}

fn faded_gradient(gradient: &BackgroundGradient, alpha: f32) -> BackgroundGradient {
    let fade_stops = |stops: &[ColorStop]| -> Vec<ColorStop> {
        stops.iter().map(|stop| ColorStop { color: faded(stop.color, alpha), ..*stop }).collect()
    };
    BackgroundGradient(
        gradient
            .0
            .iter()
            .map(|gradient| match gradient {
                Gradient::Linear(linear) => Gradient::Linear(LinearGradient { stops: fade_stops(&linear.stops), ..linear.clone() }),
                Gradient::Radial(radial) => Gradient::Radial(RadialGradient { stops: fade_stops(&radial.stops), ..radial.clone() }),
                Gradient::Conic(conic) => Gradient::Conic(ConicGradient {
                    stops: conic
                        .stops
                        .iter()
                        .map(|stop| AngularColorStop { color: faded(stop.color, alpha), ..*stop })
                        .collect(),
                    ..conic.clone()
                }),
            })
            .collect(),
    )
}

/// Writes every faded subtree whose alpha is below 1 (new nodes included) and restores a
/// subtree once when it reaches 1.
fn apply_ui_fades(
    mut commands: Commands,
    mut roots: Query<(Entity, &UiFade, Option<&FadeApplied>)>,
    children: Query<&Children>,
    mut nodes: Query<FadeTargets>,
) {
    for (root, fade, applied) in &mut roots {
        let alpha = fade.alpha.clamp(0.0, 1.0);
        let opaque = alpha >= 1.0;
        let was_opaque = applied.is_none_or(|applied| applied.0 >= 1.0);
        if opaque && was_opaque {
            continue;
        }
        for entity in std::iter::once(root).chain(children.iter_descendants(root)) {
            let Ok((text, background, border, shadow, gradient, base, keeps_shadow)) = nodes.get_mut(entity) else {
                continue;
            };
            let base = if let Some(base) = base {
                base.clone()
            } else {
                let captured = FadeBase {
                    text: text.as_deref().map(|text| text.0),
                    background: background.as_deref().map(|background| background.0),
                    border: border.as_deref().copied(),
                    shadow: if keeps_shadow { None } else { shadow.as_deref().cloned() },
                    gradient: gradient.as_deref().cloned(),
                };
                if !opaque {
                    commands.entity(entity).insert(captured.clone());
                }
                captured
            };
            if let (Some(mut text), Some(color)) = (text, base.text) {
                text.set_if_neq(TextColor(faded(color, alpha)));
            }
            if let (Some(mut background), Some(color)) = (background, base.background) {
                background.set_if_neq(BackgroundColor(faded(color, alpha)));
            }
            if let (Some(mut border), Some(color)) = (border, base.border) {
                border.set_if_neq(faded_border(color, alpha));
            }
            if let (Some(mut shadow), Some(color)) = (shadow, base.shadow.as_ref()) {
                shadow.set_if_neq(faded_shadow(color, alpha));
            }
            if let (Some(mut gradient), Some(color)) = (gradient, base.gradient.as_ref()) {
                gradient.set_if_neq(faded_gradient(color, alpha));
            }
            if opaque {
                commands.entity(entity).remove::<FadeBase>();
            }
        }
        commands.entity(root).insert(FadeApplied(alpha));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn faded_scales_alpha_only() {
        let color = Color::srgba(0.2, 0.4, 0.6, 0.8);
        let half = faded(color, 0.5);
        assert!((half.alpha() - 0.4).abs() < 1e-6);
        assert_eq!(half.with_alpha(0.8), color);
        assert_exact_eq!(faded(color, 7.0).alpha(), color.alpha(), "clamped to 1");
        assert_exact_eq!(faded(color, -1.0).alpha(), 0.0, "clamped to 0");
    }

    #[test]
    fn subtree_fades_and_restores() {
        let mut app = App::new();
        app.add_plugins(plugin);
        let root = app
            .world_mut()
            .spawn((UiFade { alpha: 0.5 }, BackgroundColor(Color::srgba(1.0, 0.0, 0.0, 1.0))))
            .id();
        let child = app
            .world_mut()
            .spawn((TextColor(Color::srgba(0.0, 1.0, 0.0, 0.6)), ChildOf(root)))
            .id();
        app.update();
        let alpha_of = |app: &App, entity: Entity| {
            app.world().get::<TextColor>(entity).map_or_else(
                || app.world().get::<BackgroundColor>(entity).map_or(-1.0, |background| background.0.alpha()),
                |text| text.0.alpha(),
            )
        };
        assert!((alpha_of(&app, root) - 0.5).abs() < 1e-6);
        assert!((alpha_of(&app, child) - 0.3).abs() < 1e-6);

        // A node added under a faded root is faded too.
        let late = app.world_mut().spawn((TextColor(Color::WHITE), ChildOf(child))).id();
        app.world_mut().get_mut::<UiFade>(root).expect("fade").alpha = 0.0;
        app.update();
        assert_exact_eq!(alpha_of(&app, late), 0.0);
        assert_exact_eq!(alpha_of(&app, child), 0.0);

        // Back to 1: the base colours return and are forgotten.
        app.world_mut().get_mut::<UiFade>(root).expect("fade").alpha = 1.0;
        app.update();
        assert!((alpha_of(&app, child) - 0.6).abs() < 1e-6);
        assert_exact_eq!(alpha_of(&app, late), 1.0);
        assert!(app.world().get::<FadeBase>(child).is_none());
        // Others may change the colour again without the fade undoing it.
        app.world_mut().get_mut::<TextColor>(child).expect("text").0 = Color::BLACK;
        app.update();
        assert_eq!(app.world().get::<TextColor>(child).map(|text| text.0), Some(Color::BLACK));
    }
}
