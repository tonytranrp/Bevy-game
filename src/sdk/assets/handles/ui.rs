//! UI fonts (loaded during `AppState::Boot`).

use bevy::prelude::*;
use bevy_asset_loader::prelude::*;

#[derive(AssetCollection, Resource)]
pub struct UiFonts {
    /// "horizon" by JoannaVu (assets/fonts/Horizon-LICENSE.txt). Letters A-Z, a-z
    /// and space only: use it for titles and labels, not for numbers or punctuation.
    #[asset(path = "fonts/Horizon.ttf")]
    pub display_font: Handle<Font>,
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
}
