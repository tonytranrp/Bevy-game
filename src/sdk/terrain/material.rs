//! Terrain splat material: `ExtendedMaterial<StandardMaterial, TerrainSplatExt>` with the WESL
//! fragment shader `assets/shaders/terrain/terrain_splat.wesl`.
//!
//! - Up to 8 layers. With splat maps, weights come from `splat_0.rgba` (layers 0..3) and
//!   `splat_1.rgba` (layers 4..7), sampled with the mesh UVs (0..1 over the whole terrain).
//!   Without splat maps, weights are procedural: each layer's height and slope band
//!   ([`LayerTuning`]), jittered by noise, then height-blended.
//! - With texture arrays (one array layer per terrain layer): albedo (alpha = height for
//!   height blending), tangent-space normal (RG) and ORM (R occlusion, G roughness,
//!   B metallic). Projection is top-down (world XZ / `tile_m`) on gentle slopes and blends to
//!   triplanar on steep ones. Without arrays, layer colours and roughness from the tuning are
//!   used with large- and small-scale brightness noise.
//! - The arrays must use a repeating sampler (`ImageAddressMode::Repeat`).
//! - Forward rendering only (the base material forces `OpaqueRendererMethod::Forward`); no
//!   vertex shader (meshes carry real heights) and the standard prepass, so the
//!   `prepass_vertex_shader` / deferred hooks of `MaterialExtension` keep their defaults.
//! - The meshes need no tangents: the normal-array path builds its frame from world axes.

use bevy::material::OpaqueRendererMethod;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use super::config::{LayerTuning, MAX_LAYERS, MaterialTuning};
use crate::utils::math::cast::usize_to_f32;

/// Asset path of the fragment shader.
pub const TERRAIN_SHADER: &str = "shaders/terrain/terrain_splat.wesl";

/// The terrain material.
pub type TerrainMaterial = ExtendedMaterial<StandardMaterial, TerrainSplatExt>;

/// Flag bits in [`TerrainSplatUniform::flags`] (mirrored in the shader).
pub mod flags {
    /// Splat maps are bound (else procedural weights).
    pub const SPLAT: u32 = 1;
    /// Albedo array is bound (else layer colours).
    pub const ALBEDO: u32 = 2;
    /// Normal array is bound.
    pub const NORMAL: u32 = 4;
    /// ORM array is bound.
    pub const ORM: u32 = 8;
}

/// Per-terrain shader constants (binding 100).
#[derive(Clone, Debug, Default, PartialEq, ShaderType, Reflect)]
pub struct TerrainSplatUniform {
    /// Linear RGB colour, A = perceptual roughness.
    pub layer_color: [Vec4; MAX_LAYERS],
    /// X/Y = height band (m, terrain-local), Z = band fade (m), W = 1 / tile size (1/m).
    pub layer_height: [Vec4; MAX_LAYERS],
    /// X/Y = slope band (degrees), Z = band fade (degrees), W unused.
    pub layer_slope: [Vec4; MAX_LAYERS],
    /// XYZ = terrain root world position (height reference), W = size (m).
    pub terrain: Vec4,
    /// X/Y = triplanar slope range (degrees), Z = height-blend depth, W = macro variation.
    pub blend: Vec4,
    /// X = 1 / macro scale, Y = 1 / micro scale, Z = layer count, W unused.
    pub noise: Vec4,
    /// [`flags`] bits.
    pub flags: u32,
}

/// The material extension: constants, optional splat maps and optional texture arrays.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct TerrainSplatExt {
    #[uniform(100)]
    pub settings: TerrainSplatUniform,
    /// Weights of layers 0..3.
    #[texture(101)]
    #[sampler(102)]
    pub splat_0: Option<Handle<Image>>,
    /// Weights of layers 4..7 (sampled with `splat_0`'s sampler).
    #[texture(103)]
    pub splat_1: Option<Handle<Image>>,
    /// Albedo (RGB, sRGB) + height (A) per layer.
    #[texture(104, dimension = "2d_array")]
    #[sampler(105)]
    pub albedo: Option<Handle<Image>>,
    /// Tangent-space normal (RG) per layer, linear.
    #[texture(106, dimension = "2d_array")]
    pub normal: Option<Handle<Image>>,
    /// Occlusion / roughness / metallic per layer, linear.
    #[texture(107, dimension = "2d_array")]
    pub orm: Option<Handle<Image>>,
}

impl MaterialExtension for TerrainSplatExt {
    fn fragment_shader() -> ShaderRef {
        TERRAIN_SHADER.into()
    }
}

/// Optional textures of a terrain material.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TerrainTextures {
    /// RGBA weights of layers 0..3 and 4..7 (linear, mesh UV space).
    pub splat_maps: [Option<Handle<Image>>; 2],
    /// Texture arrays, one array layer per terrain layer.
    pub albedo: Option<Handle<Image>>,
    pub normal: Option<Handle<Image>>,
    pub orm: Option<Handle<Image>>,
}

/// Pure: the shader constants for `layers` (1..=8, validated by the tuning) and the terrain
/// placement. Extra layers beyond 8 are ignored.
pub fn splat_uniform(
    material: &MaterialTuning,
    layers: &[LayerTuning],
    textures: &TerrainTextures,
    origin: Vec3,
    size_m: f32,
) -> TerrainSplatUniform {
    let mut uniform = TerrainSplatUniform::default();
    let count = layers.len().min(MAX_LAYERS);
    // Zipping with the uniform's slots drops layers beyond MAX_LAYERS.
    let slots = uniform.layer_color.iter_mut().zip(&mut uniform.layer_height).zip(&mut uniform.layer_slope);
    for (((color_slot, height_slot), slope_slot), layer) in slots.zip(layers) {
        let [red, green, blue] = layer.color;
        let color = LinearRgba::from(Color::srgb(red, green, blue));
        *color_slot = Vec4::new(color.red, color.green, color.blue, layer.roughness);
        *height_slot = Vec4::new(layer.height_m.0, layer.height_m.1, layer.height_soft_m, 1.0 / layer.tile_m);
        *slope_slot = Vec4::new(layer.slope_deg.0, layer.slope_deg.1, layer.slope_soft_deg, 0.0);
    }
    uniform.terrain = origin.extend(size_m);
    uniform.blend = Vec4::new(
        material.triplanar_slope_deg.0,
        material.triplanar_slope_deg.1,
        material.height_blend_depth,
        material.macro_variation,
    );
    uniform.noise = Vec4::new(1.0 / material.macro_scale_m, 1.0 / material.micro_scale_m, usize_to_f32(count), 0.0);
    let mut bits = 0;
    if textures.splat_maps[0].is_some() {
        bits |= flags::SPLAT;
    }
    if textures.albedo.is_some() {
        bits |= flags::ALBEDO;
    }
    if textures.normal.is_some() {
        bits |= flags::NORMAL;
    }
    if textures.orm.is_some() {
        bits |= flags::ORM;
    }
    uniform.flags = bits;
    uniform
}

/// The full material for one terrain.
pub fn terrain_material(
    material: &MaterialTuning,
    layers: &[LayerTuning],
    textures: &TerrainTextures,
    origin: Vec3,
    size_m: f32,
) -> TerrainMaterial {
    ExtendedMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.9,
            reflectance: 0.35,
            opaque_render_method: OpaqueRendererMethod::Forward,
            ..default()
        },
        extension: TerrainSplatExt {
            settings: splat_uniform(material, layers, textures, origin, size_m),
            splat_0: textures.splat_maps[0].clone(),
            splat_1: textures.splat_maps[1].clone(),
            albedo: textures.albedo.clone(),
            normal: textures.normal.clone(),
            orm: textures.orm.clone(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::terrain::config::TerrainTuning;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn uniform_packs_layers_and_flags() {
        let tuning = TerrainTuning::parse(TerrainTuning::embedded_text()).expect("valid");
        let layers = &tuning.material.layers;
        let plain =
            splat_uniform(&tuning.material, layers, &TerrainTextures::default(), Vec3::new(1.0, 2.0, 3.0), 1536.0);
        assert_eq!(plain.flags, 0);
        assert_exact_eq!(plain.noise.z, usize_to_f32(layers.len()));
        assert_eq!(plain.terrain, Vec4::new(1.0, 2.0, 3.0, 1536.0));
        assert_exact_eq!(plain.layer_height[0].w, 1.0 / layers[0].tile_m);
        assert_exact_eq!(plain.layer_color[3].w, layers[3].roughness);
        // sRGB -> linear: darker.
        assert!(plain.layer_color[0].x < layers[0].color[0]);

        let textures = TerrainTextures {
            splat_maps: [Some(Handle::default()), None],
            albedo: Some(Handle::default()),
            normal: None,
            orm: Some(Handle::default()),
        };
        let with_textures = splat_uniform(&tuning.material, &layers[..2], &textures, Vec3::ZERO, 10.0);
        assert_eq!(with_textures.flags, flags::SPLAT | flags::ALBEDO | flags::ORM);
        assert_exact_eq!(with_textures.noise.z, 2.0);
        assert_eq!(with_textures.layer_color[2], Vec4::ZERO, "unused layers stay zero");
        let material = terrain_material(&tuning.material, layers, &textures, Vec3::ZERO, 10.0);
        assert_eq!(material.base.opaque_render_method, OpaqueRendererMethod::Forward);
        assert!(material.extension.albedo.is_some() && material.extension.normal.is_none());
    }

    /// Regression (indexing removed): more layers than the uniform holds are dropped, not a panic.
    #[test]
    fn extra_layers_are_ignored() {
        let tuning = TerrainTuning::parse(TerrainTuning::embedded_text()).expect("valid");
        let first = tuning.material.layers[0].clone();
        let many = vec![first; MAX_LAYERS + 3];
        let uniform = splat_uniform(&tuning.material, &many, &TerrainTextures::default(), Vec3::ZERO, 10.0);
        assert_exact_eq!(uniform.noise.z, usize_to_f32(MAX_LAYERS));
        assert!(uniform.layer_color.iter().all(|color| *color == uniform.layer_color[0]), "every slot filled");
        let none = splat_uniform(&tuning.material, &[], &TerrainTextures::default(), Vec3::ZERO, 10.0);
        assert_exact_eq!(none.noise.z, 0.0);
        assert_eq!(none.layer_color, [Vec4::ZERO; MAX_LAYERS]);
    }
}
