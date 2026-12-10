//! In-house toolkit the game is built on. The only layer that imports third-party game crates.

pub mod animation;
pub mod assets;
pub mod audio;
pub mod camera;
pub mod cloth;
pub mod foliage;
pub mod input;
pub mod physics;
pub mod render;
pub mod save;
pub mod schedule;
pub mod settings;
pub mod sky;
pub mod terrain;
pub mod water;
pub mod world;

use bevy::prelude::*;

pub struct SdkPlugin;

impl Plugin for SdkPlugin {
    fn build(&self, app: &mut App) {
        // Schedule first: it registers the states the others build on.
        app.add_plugins((
            schedule::SchedulePlugin,
            assets::AssetsPlugin,
            input::InputPlugin,
            render::RenderExtrasPlugin,
            settings::GameSettingsPlugin,
            audio::GameAudioPlugin,
        ));
        app.add_plugins(world::WorldDataPlugin);
        app.add_plugins((terrain::TerrainPlugin, sky::SkyPlugin, water::WaterPlugin, foliage::FoliagePlugin));
        app.add_plugins((physics::PhysicsPlugin, camera::CameraPlugin));
    }
}
