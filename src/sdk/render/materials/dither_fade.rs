//! Dithered (screen-door) fade material: `ExtendedMaterial<StandardMaterial, DitherFadeExt>` with the WESL
//! shaders `assets/shaders/character/dither_fade.wesl` (colour) and `dither_fade_prepass.wesl` (depth
//! prepass). A fragment survives when the fade alpha is above its 4 x 4 Bayer threshold, so the depth
//! prepass and the colour pass cut the same holes and nothing behind the body is hidden by stale depth.
//!
//! Used only while a body fades (swapped in and out by `scene/characters/player/fade.rs`): the discard
//! costs early-Z, so opaque bodies keep their plain `StandardMaterial`. The base is a copy of the original
//! material with `AlphaMode::Mask`, which makes Bevy run the prepass fragment shader (`MAY_DISCARD`).

use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

/// Colour-pass shader.
pub const DITHER_FADE_SHADER: &str = "shaders/character/dither_fade.wesl";
/// Prepass shader.
pub const DITHER_FADE_PREPASS_SHADER: &str = "shaders/character/dither_fade_prepass.wesl";

/// The fading material.
pub type DitherFadeMaterial = ExtendedMaterial<StandardMaterial, DitherFadeExt>;

/// The extension: `params.x` = alpha (1 opaque .. 0 gone), `params.y` = pattern offset (0..15).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct DitherFadeExt {
    #[uniform(100)]
    pub params: Vec4,
}

impl MaterialExtension for DitherFadeExt {
    fn fragment_shader() -> ShaderRef {
        DITHER_FADE_SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        DITHER_FADE_PREPASS_SHADER.into()
    }
}

/// Pure: the fading twin of `base` at `alpha` (clamped to 0..1).
pub fn dither_twin(base: &StandardMaterial, alpha: f32) -> DitherFadeMaterial {
    let mut base = base.clone();
    // Keep the texture alpha test the source had; otherwise a mask at 0 discards nothing extra.
    if !matches!(base.alpha_mode, AlphaMode::Mask(_)) {
        base.alpha_mode = AlphaMode::Mask(0.0);
    }
    ExtendedMaterial { base, extension: DitherFadeExt { params: Vec4::new(alpha.clamp(0.0, 1.0), 0.0, 0.0, 0.0) } }
}

/// Registers the material (with the renderer only; headless apps get just the asset type, so swaps
/// still work in tests).
pub fn plugin(app: &mut App) {
    if app.get_sub_app(bevy::render::RenderApp).is_none() {
        if app.is_plugin_added::<AssetPlugin>() {
            app.init_asset::<DitherFadeMaterial>();
        }
        return;
    }
    if !app.is_plugin_added::<MaterialPlugin<DitherFadeMaterial>>() {
        app.add_plugins(MaterialPlugin::<DitherFadeMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twin_keeps_the_look_and_masks_for_the_prepass() {
        let base = StandardMaterial { base_color: Color::srgb(0.2, 0.3, 0.4), perceptual_roughness: 0.7, ..default() };
        let twin = dither_twin(&base, 1.4);
        assert_eq!(twin.base.base_color, base.base_color);
        assert!((twin.base.perceptual_roughness - 0.7).abs() < f32::EPSILON);
        assert!(matches!(twin.base.alpha_mode, AlphaMode::Mask(_)));
        assert!((twin.extension.params.x - 1.0).abs() < f32::EPSILON, "clamped");
        let masked = StandardMaterial { alpha_mode: AlphaMode::Mask(0.3), ..default() };
        assert!(matches!(dither_twin(&masked, 0.5).base.alpha_mode, AlphaMode::Mask(cut) if (cut - 0.3).abs() < 1e-6));
    }
}
