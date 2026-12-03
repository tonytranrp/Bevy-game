//! Text in the display font (Horizon: letters and spaces only). Spawned hidden in the
//! default font; shown in the display font as soon as `UiFonts` exists (this also
//! covers the boot screen, where the font is still loading).

use bevy::prelude::*;
use bevy::ui::UiSystems;

use crate::sdk::assets::handles::ui::UiFonts;

/// Display-font text of `px` pixels. The text must be letters and spaces only
/// (see [`display_safe`]); other text is shown in the default font instead.
///
/// Spawn it with [`display_text`], which starts it hidden. (A `#[require]` cannot do
/// that: `Text` already requires a visible `Visibility` through `Node`.)
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct DisplayText {
    pub px: f32,
}

/// Applies the display font. Runs before UI layout, so new display text is measured in its
/// real font on its first frame (no one-frame reflow).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DisplayTextSystems;

pub fn plugin(app: &mut App) {
    app.configure_sets(PostUpdate, DisplayTextSystems.before(UiSystems::Prepare))
        .add_systems(
            PostUpdate,
            apply_display_font
                .in_set(DisplayTextSystems)
                .run_if(resource_exists::<UiFonts>),
        );
}

/// Hidden display-font text; it appears in the display font once `UiFonts` exists.
pub fn display_text(text: &'static str, px: f32, color: Color) -> impl Bundle {
    (Text::new(text), DisplayText { px }, TextColor(color), Visibility::Hidden)
}

/// `TextFont` in Bevy's built-in default font (printable ASCII only) at `px` pixels.
/// Available on the very first frame, before any font asset has loaded.
pub fn default_font(px: f32) -> TextFont {
    TextFont {
        font_size: FontSize::Px(px),
        ..default()
    }
}

/// True for letters and spaces: the only glyphs the display font has.
pub fn display_safe(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_alphabetic() || c == ' ')
}

/// New display texts get the font at once; all of them are refreshed when `UiFonts`
/// is inserted or replaced (for example by the skip fallback).
fn apply_display_font(
    fonts: Res<UiFonts>,
    mut texts: Query<(Ref<DisplayText>, Ref<Text>, &mut TextFont, &mut Visibility)>,
) {
    let refresh_all = fonts.is_changed();
    for (display, text, mut font, mut visibility) in &mut texts {
        if !(refresh_all || display.is_changed() || text.is_changed()) {
            continue;
        }
        let wanted = if display_safe(&text.0) {
            fonts.display(display.px)
        } else {
            warn!("display text {:?} has glyphs the display font lacks; using the default font", text.0);
            default_font(display.px)
        };
        font.set_if_neq(wanted);
        visibility.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_text_starts_hidden() {
        let mut world = World::new();
        let entity = world.spawn(display_text("SENTINEL", 56.0, Color::WHITE)).id();
        assert_eq!(world.get::<Visibility>(entity), Some(&Visibility::Hidden));
    }

    #[test]
    fn display_safe_accepts_letters_and_spaces_only() {
        assert!(display_safe("SENTINEL"));
        assert!(display_safe("C R I M S O N   S H A D O W"));
        assert!(!display_safe("v0.1"));
        assert!(!display_safe("62%"));
    }
}
