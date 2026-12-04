//! The visor glow mask (loaded by the boot `visor_glow` stage).
//!
//! `assets/Body/textures/Image_0_visor_mask.png` marks the red eye-slit and stripe glows painted into the
//! original atlas `Body/textures/Image_0.jpg` (same size, same UV space; made by `tools/visor_mask`, see its
//! README). It is a linear weight 0..1 (loaded with `is_srgb = false`), used as the emissive texture of the
//! front-end character's head clones: `emissive * mask`, so only those texels glow.
//! A material only gets the mask when its base colour texture IS that atlas (the mask means nothing in another
//! texture's UV space). Consumers use `Option<Res<VisorMask>>`: the stage may be skipped (no glow then).

use bevy::asset::AssetPath;
use bevy::image::ImageLoaderSettings;
use bevy::prelude::*;
use bevy_asset_loader::asset_collection::AssetCollection;

/// The mask, relative to `assets/`.
pub const MASK_PATH: &str = "Body/textures/Image_0_visor_mask.png";
/// The base colour texture the mask was made from (and the only one it fits).
pub const SOURCE_PATH: &str = "Body/textures/Image_0.jpg";

/// The loaded visor mask. Inserted only once the image has loaded.
#[derive(Resource, Debug, Clone)]
pub struct VisorMask {
    /// Linear (`Rgba8Unorm`) greyscale weight.
    pub texture: Handle<Image>,
}

impl VisorMask {
    /// Starts loading the mask as linear data (the stage tracks the handle; same handle on every call).
    pub fn load_linear(server: &AssetServer) -> Self {
        let texture = server
            .load_builder()
            .with_settings(|settings: &mut ImageLoaderSettings| settings.is_srgb = false)
            .load(MASK_PATH);
        Self { texture }
    }

    /// The emissive mask for a material whose base colour texture has `base_color` as its path, if the mask
    /// was made for that texture.
    pub fn texture_for(&self, base_color: &AssetPath) -> Option<Handle<Image>> {
        (*base_color == AssetPath::from(SOURCE_PATH)).then(|| self.texture.clone())
    }
}

/// Written by hand: the derive's `image(..)` attribute cannot load a texture as linear.
impl AssetCollection for VisorMask {
    fn create(world: &mut World) -> Self {
        match world.get_resource::<AssetServer>() {
            Some(server) => Self::load_linear(server),
            // Unreachable in the game (stages check for the asset server first). The default handle is not
            // a loaded path asset, and the scene only uses a mask the asset server reports loaded: no glow.
            None => Self { texture: Handle::default() },
        }
    }

    fn load(world: &mut World) -> Vec<UntypedHandle> {
        vec![Self::create(world).texture.untyped()]
    }
}

impl crate::sdk::assets::handles::CollectionHandles for VisorMask {
    fn handles(&self) -> Vec<UntypedHandle> {
        vec![self.texture.clone().untyped()]
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::gltf::{Gltf, GltfMaterial};
    use bevy::image::CompressedImageFormats;
    use bevy::render::render_resource::TextureFormat;
    use bevy::time::{TimePlugin, TimeUpdateStrategy};

    use super::*;

    #[test]
    fn mask_only_fits_its_source_texture() {
        let mask = VisorMask { texture: Handle::default() };
        assert!(mask.texture_for(&AssetPath::from(SOURCE_PATH)).is_some());
        assert!(mask.texture_for(&AssetPath::from("Body/textures/Body_Armour_Head_basecolor.jpg")).is_none());
        assert!(mask.texture_for(&AssetPath::from("Arms/textures/Image_0.jpg")).is_none(), "other region's copy");
    }

    fn update_until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
        for _ in 0..100_000 {
            app.update();
            if done(app) {
                return;
            }
            std::thread::yield_now();
        }
        panic!("{what}: not reached");
    }

    /// Against the real files: the head's face material uses exactly `SOURCE_PATH` (as the asset server names
    /// it), the helmet material does not, and the mask loads linear, at the source's size.
    #[test]
    fn real_head_material_and_mask() {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin { file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")), ..default() },
            TimePlugin,
            bevy::image::ImagePlugin::default(),
            bevy::mesh::MeshPlugin,
            bevy::world_serialization::WorldSerializationPlugin,
            bevy::gltf::GltfPlugin::default(),
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)));
        // Headless: the real image loader is normally registered by the render plugin.
        app.register_asset_loader(bevy::image::ImageLoader::new(CompressedImageFormats::NONE));
        app.finish();
        app.cleanup();

        let mask = VisorMask::create(app.world_mut());
        let head: Handle<Gltf> = app.world().resource::<AssetServer>().load("Body/Head/Body_Head.gltf");
        update_until(&mut app, "head and mask loaded", |app| {
            let server = app.world().resource::<AssetServer>();
            server.is_loaded_with_dependencies(&head) && server.is_loaded_with_dependencies(&mask.texture)
        });

        let world = app.world();
        let server = world.resource::<AssetServer>();
        let gltf = world.resource::<Assets<Gltf>>().get(&head).expect("head glTF");
        let materials = world.resource::<Assets<GltfMaterial>>();
        let base_color_path = |index: usize| {
            let material = materials.get(&gltf.materials[index]).expect("material");
            let texture = material.base_color_texture.as_ref().expect("base colour texture");
            server.get_path(texture.id()).expect("texture path").into_owned()
        };
        assert_eq!(gltf.materials.len(), 2);
        assert!(mask.texture_for(&base_color_path(0)).is_some(), "face material: {}", base_color_path(0));
        assert!(mask.texture_for(&base_color_path(1)).is_none(), "helmet material: {}", base_color_path(1));

        let images = world.resource::<Assets<Image>>();
        let mask_image = images.get(&mask.texture).expect("mask image");
        assert_eq!(mask_image.texture_descriptor.format, TextureFormat::Rgba8Unorm, "linear, greyscale expanded");
        let source_handle = server.get_handle::<Image>(SOURCE_PATH).expect("source texture loaded by the glTF");
        let source = images.get(&source_handle).expect("source image");
        assert_eq!(mask_image.size(), source.size(), "same UV space as the source");
        // The fallback handle of `create` (no asset server) never counts as a loaded mask.
        assert!(!server.is_loaded_with_dependencies(&Handle::<Image>::default()));
    }
}
