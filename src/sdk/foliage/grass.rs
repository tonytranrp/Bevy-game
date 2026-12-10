//! Grass on a terrain, on `bevy_grass` 0.20.6 (GPU-built blades: no blade is stored, compute shaders build
//! the ones near each camera every frame; distance fade and LOD tiers inside the crate). Put
//! [`GrassCover`] on an entity at the terrain's origin (region-local, centred like the terrain): once the
//! heightmap is loaded, a `GrassField` covering the terrain is spawned as its child, grounded on a
//! normalised R16 copy of the heights and masked by the region's density map (`grass_density.png` from
//! `terrain_bake generate-verdant`: R = density, G = blade height). Look and quality tier in
//! `assets/config/foliage.ron` ([`FoliageTuning`]).

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy_grass::prelude::{GrassField, GrassGround, GrassSettings, GrassStyle};
use serde::Deserialize;

use crate::sdk::terrain::Heightmap;
use crate::utils::math::cast::f32_to_u32_saturating;

/// Grass over a terrain heightmap.
#[derive(Component, Debug, Clone)]
#[require(Transform, Visibility)]
pub struct GrassCover {
    pub heightmap: Handle<Heightmap>,
    /// RGBA mask over the whole terrain (row 0 = the -Z edge), R density, G height.
    pub density: Handle<Image>,
}

/// Added once the field is spawned.
#[derive(Component, Debug, Clone, Copy)]
pub struct GrassCoverBuilt;

/// A quality tier of `bevy_grass` (`GrassSettings` presets).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum GrassTier {
    Competitive,
    Low,
    Medium,
    High,
    Ultra,
}

impl GrassTier {
    pub fn settings(self) -> GrassSettings {
        match self {
            Self::Competitive => GrassSettings::COMPETITIVE,
            Self::Low => GrassSettings::LOW,
            Self::Medium => GrassSettings::MEDIUM,
            Self::High => GrassSettings::HIGH,
            Self::Ultra => GrassSettings::ULTRA,
        }
    }
}

/// `assets/config/foliage.ron`.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct FoliageTuning {
    pub version: u32,
    /// A `bevy_grass` preset name (`GrassStyle::preset`), e.g. `WILDFLOWER_MEADOW`.
    pub grass_preset: String,
    pub tier: GrassTier,
    /// Blade colours over the preset's (sRGB 0..1), to match the terrain's grass layer. `None` = the preset's.
    #[serde(default)]
    pub blade: Option<BladeColors>,
}

/// Blade colour overrides.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct BladeColors {
    pub root: [f32; 3],
    pub tip: [f32; 3],
    /// How much darker the roots are (0 none .. 1 black).
    pub root_occlusion: f32,
}

impl BladeColors {
    /// Pure: `style` with these colours.
    pub fn apply(self, style: &mut GrassStyle) {
        style.blade.root_color = Color::srgb(self.root[0], self.root[1], self.root[2]);
        style.blade.tip_color = Color::srgb(self.tip[0], self.tip[1], self.tip[2]);
        style.blade.root_occlusion = self.root_occlusion;
    }
}

impl FoliageTuning {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!("version {} (expected 1)", self.version));
        }
        if GrassStyle::preset(&self.grass_preset).is_none() {
            return Err(format!("grass_preset {:?} is not a bevy_grass preset", self.grass_preset));
        }
        if let Some(blade) = self.blade {
            let unit = |value: f32| (0.0..=1.0).contains(&value);
            if !(blade.root.iter().chain(&blade.tip).all(|c| unit(*c)) && unit(blade.root_occlusion)) {
                return Err("blade colours and root_occlusion must be 0..=1".to_owned());
            }
        }
        Ok(())
    }
}

/// Pure: the heights as a normalised R16 image (`0` = lowest, `65535` = highest) and `(lowest, range)`.
pub fn height_image(samples: u32, heights: &[f32]) -> (Image, f32, f32) {
    let (low, high) = heights.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), v| (l.min(*v), h.max(*v)));
    let (low, range) = if low.is_finite() && high > low { (low, high - low) } else { (0.0, 1.0) };
    let data: Vec<u8> = heights
        .iter()
        .flat_map(|h| {
            let unit = ((h - low) / range).clamp(0.0, 1.0);
            // Clamped to 0..=1 first: the product always fits a u16.
            let value = u16::try_from(f32_to_u32_saturating((unit * 65535.0).round())).unwrap_or(u16::MAX);
            value.to_le_bytes()
        })
        .collect();
    let image = Image::new(
        Extent3d { width: samples, height: samples, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::R16Unorm,
        RenderAssetUsages::default(),
    );
    (image, low, range)
}

/// Spawns the field of every `GrassCover` whose heightmap is loaded.
pub fn build_grass(
    mut commands: Commands,
    pending: Query<(Entity, &GrassCover), Without<GrassCoverBuilt>>,
    maps: Res<Assets<Heightmap>>,
    tuning: Option<Res<FoliageTuning>>,
    mut images: ResMut<Assets<Image>>,
    mut styles: ResMut<Assets<GrassStyle>>,
) {
    let Some(tuning) = tuning else { return };
    for (root, cover) in &pending {
        let Some(map) = maps.get(&cover.heightmap) else { continue };
        let Some(mut style) = GrassStyle::preset(&tuning.grass_preset) else { continue };
        if let Some(blade) = tuning.blade {
            blade.apply(&mut style);
        }
        let (image, low, range) = height_image(map.samples(), map.heights());
        commands.spawn((
            Name::new("Grass"),
            GrassField {
                size: Vec2::splat(map.size_m()),
                style: styles.add(style),
                ground: GrassGround::Heightmap { image: images.add(image), height_scale: range },
                density_map: Some(cover.density.clone()),
            },
            Transform::from_xyz(0.0, low, 0.0),
            ChildOf(root),
        ));
        commands.entity(root).insert(GrassCoverBuilt);
        info!("grass {root}: {} m field, preset {}", map.size_m(), tuning.grass_preset);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_normalise_to_the_full_u16_range() {
        let (image, low, range) = height_image(2, &[10.0, 20.0, 15.0, 10.0]);
        assert!((low - 10.0).abs() < 1e-6 && (range - 10.0).abs() < 1e-6);
        let data = image.data.unwrap_or_default();
        assert_eq!(&data[0..2], &0u16.to_le_bytes());
        assert_eq!(&data[2..4], &65535u16.to_le_bytes());
        assert_eq!(u16::from_le_bytes([data[4], data[5]]), 32768);
    }
}
