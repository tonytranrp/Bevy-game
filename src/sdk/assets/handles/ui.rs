//! UI fonts (loaded by the boot "fonts" stage).

use bevy::prelude::*;
use bevy_asset_loader::prelude::*;

#[derive(AssetCollection, Resource)]
pub struct UiFonts {
    /// "horizon" by `JoannaVu` (assets/fonts/Horizon-LICENSE.txt). Letters A-Z, a-z
    /// and space only: use it for titles and labels, not for numbers or punctuation.
    #[asset(path = "fonts/Horizon.ttf")]
    pub display_font: Handle<Font>,
}

impl crate::sdk::assets::handles::CollectionHandles for UiFonts {
    fn handles(&self) -> Vec<UntypedHandle> {
        vec![self.display_font.clone().untyped()]
    }
}

impl UiFonts {
    /// `TextFont` in the display font at `px` pixels.
    pub fn display(&self, px: f32) -> TextFont {
        TextFont {
            font: self.display_font.clone().into(),
            font_size: FontSize::Px(px),
            ..default()
        }
    }

    /// Used when the font stage is skipped: Bevy's built-in default font
    /// (`Handle::default()`, with the `default_font` feature), so menus that need
    /// `Res<UiFonts>` still work.
    pub fn fallback() -> Self {
        Self { display_font: Handle::default() }
    }
}
