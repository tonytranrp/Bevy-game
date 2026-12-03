//! [`SunSample`]: where the sun is for the current region, from the world clock (time of day, calendar
//! day) and the region's latitude (manifest `sky`). The maths is `utils/math/sun_position.rs`.
//! Read by the sky (presentation) and by solar sites.

use bevy::prelude::*;

use crate::logic::world::CurrentRegion;
use crate::sdk::world::config::WorldClockConfig;
use crate::utils::math::sun_position::sun_position;

use super::clock::WorldClock;

/// The sun right now.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct SunSample {
    /// Above the horizon (radians, negative = night).
    pub elevation: f32,
    /// Clockwise from north (radians).
    pub azimuth: f32,
    /// Unit vector towards the sun (x = east, y = up, z = south).
    pub direction: Vec3,
}

impl Default for SunSample {
    fn default() -> Self {
        Self { elevation: 0.0, azimuth: 0.0, direction: Vec3::Y }
    }
}

/// `WorldSet::Clock`, after the clock: samples the sun for the current region.
pub(super) fn update_sun(
    current: Res<CurrentRegion>,
    clock: Res<WorldClock>,
    config: Res<WorldClockConfig>,
    mut sun: ResMut<SunSample>,
) {
    let Some(visit) = current.visit() else {
        return;
    };
    let position = sun_position(clock.fraction, clock.day_of_year(&config), f64::from(visit.manifest.sky.latitude_deg));
    let next = SunSample { elevation: position.elevation, azimuth: position.azimuth, direction: position.direction };
    if *sun != next {
        *sun = next;
    }
}
