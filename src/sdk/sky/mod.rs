//! Physically based sky: atmosphere, sun and moon lights, cascaded shadows, distance fog,
//! camera exposure. Driven by two resources game logic writes:
//!
//! - [`SunState`]: sun and moon position (elevation/azimuth), weather dimming, moon phase.
//!   The world clock sets it later; today it can be set by hand (dev: `SENTINEL_TIME_OF_DAY`).
//! - [`FogBlend`]: clear / haze / fog mix (future weather).
//!
//! Spawn a sky with `commands.spawn((Sky, DespawnOnExit(..)))` and add [`SkyCamera`] to the
//! `Camera3d`s that should show it. Tuning: `assets/config/sky.ron` ([`SkyTuning`]).
//!
//! - `atmosphere.rs`: [`Sky`] spawning, [`SkyCamera`] opt-in, exposure / fill / fog driver.
//! - `sun.rs`: the two directional lights and their driver.
//! - `shadows.rs`: cascade config. `fog.rs`: presets and blending. `config.rs`: tuning.

pub mod atmosphere;
pub mod config;
pub mod fog;
pub mod shadows;
pub mod sun;

use bevy::prelude::*;

pub use atmosphere::{Sky, SkyCamera};
pub use fog::FogBlend;

/// Where the moon is and how full it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoonState {
    /// Degrees above the horizon.
    pub elevation_deg: f32,
    /// Degrees from north towards east (north = -Z, east = +X).
    pub azimuth_deg: f32,
    /// 0 = new moon, 0.5 = quarter, 1 = full.
    pub phase: f32,
}

/// The input of the sky: sun position, weather dimming and the moon. Write it from game logic.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct SunState {
    /// Degrees above the horizon (negative = below).
    pub elevation_deg: f32,
    /// Degrees from north towards east (north = -Z, east = +X).
    pub azimuth_deg: f32,
    /// Multiplies sun and moon illuminance (1 = clear sky; overcast weather lowers it).
    pub illuminance_scale: f32,
    pub moon: MoonState,
}

impl Default for SunState {
    /// Mid-afternoon sun in the south-west, a waning moon below the horizon.
    fn default() -> Self {
        Self {
            elevation_deg: 35.0,
            azimuth_deg: 215.0,
            illuminance_scale: 1.0,
            moon: MoonState { elevation_deg: -35.0, azimuth_deg: 35.0, phase: 0.75 },
        }
    }
}

/// Registers the tuning, the state resources, the spawn/camera observers and the drivers.
pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(config::plugin)
            .init_resource::<SunState>()
            .init_resource::<FogBlend>()
            .add_observer(atmosphere::spawn_sky)
            .add_observer(atmosphere::add_sky_camera)
            .add_observer(atmosphere::remove_sky_camera)
            .add_systems(Update, (sun::drive_lights, atmosphere::drive_sky_cameras));
    }
}
