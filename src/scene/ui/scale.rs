//! The accessibility text scale (`AccessibilitySettings::ui_scale`) for the toasts, the HUD and the pause menu.
//!
//! Put [`UiScaleRoot`] on the root node of a UI that follows the scale: every `TextFont` below it (buttons
//! included) is drawn at its designed pixel size (remembered in [`BaseFontPx`] the first time it is seen) times
//! the scale. Other UIs (front end, loading screens) keep their designed layout.

use bevy::prelude::*;

use crate::sdk::schedule::GameSet;
use crate::sdk::settings::AccessibilitySettings;

/// The root of a UI whose text follows the accessibility text scale.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct UiScaleRoot;

/// A scaled text's designed size (pixels).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct BaseFontPx(pub f32);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, apply_ui_scale.in_set(GameSet::Presentation));
}

/// Scales every text below a [`UiScaleRoot`] (see the module doc).
pub fn apply_ui_scale(
    mut commands: Commands,
    settings: Option<Res<AccessibilitySettings>>,
    roots: Query<Entity, With<UiScaleRoot>>,
    children: Query<&Children>,
    mut fonts: Query<(&mut TextFont, Option<&BaseFontPx>)>,
) {
    let scale = settings.map_or(1.0, |settings| settings.text_scale());
    for root in &roots {
        for entity in std::iter::once(root).chain(children.iter_descendants(root)) {
            let Ok((mut font, base)) = fonts.get_mut(entity) else { continue };
            let base_px = match (base, font.font_size) {
                (Some(base), _) => base.0,
                (None, FontSize::Px(px)) => {
                    commands.entity(entity).insert(BaseFontPx(px));
                    px
                }
                // Sizes not in pixels (Rem, viewport units) already follow other scales.
                (None, _) => continue,
            };
            let wanted = FontSize::Px(base_px * scale);
            if font.font_size != wanted {
                font.font_size = wanted;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(app: &App, entity: Entity) -> Option<f32> {
        match app.world().get::<TextFont>(entity).map(|font| font.font_size) {
            Some(FontSize::Px(px)) => Some(px),
            _ => None,
        }
    }

    #[test]
    fn text_below_a_root_follows_the_scale() {
        let mut app = App::new();
        app.init_resource::<AccessibilitySettings>().add_systems(Update, apply_ui_scale);
        let scaled =
            app.world_mut().spawn((Text::new("toast"), TextFont { font_size: FontSize::Px(16.0), ..default() })).id();
        let root = app.world_mut().spawn(UiScaleRoot).add_child(scaled).id();
        let other =
            app.world_mut().spawn((Text::new("hub"), TextFont { font_size: FontSize::Px(16.0), ..default() })).id();
        app.update();
        assert_eq!(px(&app, scaled), Some(16.0));
        app.world_mut().resource_mut::<AccessibilitySettings>().ui_scale = 1.5;
        app.update();
        assert_eq!(px(&app, scaled), Some(24.0));
        assert_eq!(px(&app, other), Some(16.0), "only UIs under a root scale");
        app.world_mut().resource_mut::<AccessibilitySettings>().ui_scale = 1.0;
        app.update();
        assert_eq!(px(&app, scaled), Some(16.0), "back to the designed size, never compounded");
        assert!(app.world().get::<UiScaleRoot>(root).is_some());
    }
}
