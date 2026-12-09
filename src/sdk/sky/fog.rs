//! Distance fog on sky cameras: clear / haze / fog presets from `sky.ron`, mixed by
//! [`FogBlend`] (the input future weather will drive).
//!
//! Mixing is done on the fog *coefficients* (extinction and in-scattering per channel),
//! which is how two media combine physically; colours mix linearly. The fog colour is in
//! exposed units, so it is scaled by daylight (dark at night).

use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;

use super::config::{FogPreset, FogTuning};

/// How much haze and fog to show: clear -> haze by `haze`, then -> fog by `fog`
/// (both 0..1, clamped). Default: clear.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct FogBlend {
    pub haze: f32,
    pub fog: f32,
}

/// Fog as coefficients (what is actually blended).
#[derive(Debug, Clone, Copy, PartialEq)]
struct FogMix {
    extinction: Vec3,
    inscattering: Vec3,
    color: Vec3,
    glow: Vec3,
    glow_strength: f32,
    glow_exponent: f32,
}

fn linear(color: [f32; 3]) -> Vec3 {
    let linear = LinearRgba::from(Color::srgb(color[0], color[1], color[2]));
    Vec3::new(linear.red, linear.green, linear.blue)
}

impl FogMix {
    fn from_preset(preset: &FogPreset) -> Self {
        let falloff = FogFalloff::from_visibility_colors(
            preset.visibility_m,
            Color::srgb(preset.extinction[0], preset.extinction[1], preset.extinction[2]),
            Color::srgb(preset.inscattering[0], preset.inscattering[1], preset.inscattering[2]),
        );
        let (extinction, inscattering) = match falloff {
            FogFalloff::Atmospheric { extinction, inscattering } => (extinction, inscattering),
            _ => (Vec3::ZERO, Vec3::ZERO),
        };
        Self {
            extinction,
            inscattering,
            color: linear(preset.color),
            glow: linear(preset.sun_glow),
            glow_strength: preset.sun_glow_strength,
            glow_exponent: preset.sun_glow_exponent,
        }
    }

    fn lerp(self, other: Self, t: f32) -> Self {
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
        Self {
            extinction: self.extinction.lerp(other.extinction, t),
            inscattering: self.inscattering.lerp(other.inscattering, t),
            color: self.color.lerp(other.color, t),
            glow: self.glow.lerp(other.glow, t),
            glow_strength: self.glow_strength + (other.glow_strength - self.glow_strength) * t,
            glow_exponent: self.glow_exponent + (other.glow_exponent - self.glow_exponent) * t,
        }
    }
}

/// Pure: the `DistanceFog` for `blend` at `daylight` (0 = night, 1 = day).
pub fn fog_settings(tuning: &FogTuning, blend: FogBlend, daylight: f32) -> DistanceFog {
    let mix = FogMix::from_preset(&tuning.clear)
        .lerp(FogMix::from_preset(&tuning.haze), blend.haze)
        .lerp(FogMix::from_preset(&tuning.fog), blend.fog);
    let daylight = if daylight.is_finite() { daylight.clamp(0.0, 1.0) } else { 1.0 };
    let brightness = tuning.night_brightness + (1.0 - tuning.night_brightness) * daylight;
    let color = mix.color * brightness;
    DistanceFog {
        color: Color::linear_rgba(color.x, color.y, color.z, 1.0),
        directional_light_color: Color::linear_rgba(mix.glow.x, mix.glow.y, mix.glow.z, mix.glow_strength),
        directional_light_exponent: mix.glow_exponent,
        falloff: FogFalloff::Atmospheric { extinction: mix.extinction, inscattering: mix.inscattering },
    }
}

/// Distance (m) at which `fog` keeps `contrast` of the original colour (green channel).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "sky toolkit API (CLAUDE.md, Terrain and sky): for the weather driver")
)]
pub fn visibility_of(fog: &DistanceFog, contrast: f32) -> f32 {
    match fog.falloff {
        FogFalloff::Atmospheric { extinction, .. } if extinction.y > 0.0 => {
            -contrast.clamp(1e-6, 1.0).ln() / extinction.y
        }
        _ => f32::INFINITY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::sky::config::SkyTuning;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn blending_moves_between_presets() {
        let tuning = SkyTuning::parse(SkyTuning::embedded_text()).expect("valid").fog;
        let clear = fog_settings(&tuning, FogBlend::default(), 1.0);
        let haze = fog_settings(&tuning, FogBlend { haze: 1.0, fog: 0.0 }, 1.0);
        let thick = fog_settings(&tuning, FogBlend { haze: 1.0, fog: 1.0 }, 1.0);
        let half = fog_settings(&tuning, FogBlend { haze: 0.5, fog: 0.0 }, 1.0);
        let (vc, vh, vf, vhalf) = (
            visibility_of(&clear, 0.05),
            visibility_of(&haze, 0.05),
            visibility_of(&thick, 0.05),
            visibility_of(&half, 0.05),
        );
        assert!(vc > vhalf && vhalf > vh && vh > vf, "{vc} > {vhalf} > {vh} > {vf}");
        // Thick fog really is thick (the extinction tint stretches the nominal visibility).
        assert!(vf.is_finite() && vf < 2000.0, "{vf}");
        // Clamped weights (`DistanceFog` has no PartialEq: compare the debug text).
        let same = |a: &DistanceFog, b: &DistanceFog| format!("{a:?}") == format!("{b:?}");
        assert!(same(&fog_settings(&tuning, FogBlend { haze: 5.0, fog: -1.0 }, 1.0), &haze));
        assert!(same(&fog_settings(&tuning, FogBlend { haze: f32::NAN, fog: 0.0 }, 1.0), &clear));
    }

    #[test]
    fn night_darkens_the_fog_colour() {
        let tuning = SkyTuning::parse(SkyTuning::embedded_text()).expect("valid").fog;
        let day = fog_settings(&tuning, FogBlend::default(), 1.0).color.to_linear();
        let night = fog_settings(&tuning, FogBlend::default(), 0.0).color.to_linear();
        assert!((night.green - day.green * tuning.night_brightness).abs() < 1e-5);
        assert_exact_eq!(night.alpha, 1.0);
    }
}
