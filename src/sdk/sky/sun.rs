//! Sun and moon: two `DirectionalLight`s driven by [`SunState`].
//!
//! Illuminance follows the body's elevation ([`ElevationCurve`] from `sky.ron`). The sun's
//! value is the light above the atmosphere: the atmosphere applies its transmittance per
//! pixel (dimmer, redder light near the horizon), so ~120 klx gives ~100 klx at midday. It
//! is balanced by the sky cameras' exposure (EV100 14.5 by day, `atmosphere.rs`), which the
//! sky owns. Only the sun casts shadow maps, and only while it is up.

use bevy::light::SunDisk;
use bevy::prelude::*;

use super::config::{MoonTuning, SkyTuning, SunTuning};
use super::{MoonState, SunState};
use crate::utils::math::sun::{ElevationCurve, direction_to_body, light_rotation, moon_phase_factor};

/// Marks the sun light.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Sun;

/// Marks the moon light.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Moon;

/// What one directional light should be this frame (pure result).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightParams {
    pub rotation: Quat,
    pub illuminance: f32,
    pub shadows: bool,
}

/// Pure: the sun light for `state`.
pub fn sun_light(state: &SunState, tuning: &SunTuning) -> LightParams {
    let curve = ElevationCurve {
        peak_lux: tuning.peak_illuminance_lux,
        full_at_deg: tuning.full_at_deg,
        zero_at_deg: tuning.zero_at_deg,
    };
    let illuminance = curve.illuminance(state.elevation_deg, state.illuminance_scale);
    LightParams {
        rotation: light_rotation(direction_to_body(state.elevation_deg, state.azimuth_deg)),
        illuminance,
        shadows: illuminance > 0.0,
    }
}

/// Pure: the moon light for `moon` (dimmed by its phase and the weather `scale`).
pub fn moon_light(moon: &MoonState, scale: f32, tuning: &MoonTuning) -> LightParams {
    let curve = ElevationCurve {
        peak_lux: tuning.full_illuminance_lux,
        full_at_deg: tuning.full_at_deg,
        zero_at_deg: tuning.zero_at_deg,
    };
    let illuminance = curve.illuminance(moon.elevation_deg, scale) * moon_phase_factor(moon.phase);
    LightParams {
        rotation: light_rotation(direction_to_body(moon.elevation_deg, moon.azimuth_deg)),
        illuminance,
        shadows: tuning.shadows && illuminance > 0.0,
    }
}

fn srgb(color: [f32; 3]) -> Color {
    Color::srgb(color[0], color[1], color[2])
}

/// The sun's components (light, disk); the cascade config comes from `shadows.rs`.
pub fn sun_bundle(state: &SunState, tuning: &SkyTuning) -> impl Bundle {
    let params = sun_light(state, &tuning.sun);
    (
        Sun,
        DirectionalLight {
            color: srgb(tuning.sun.color),
            illuminance: params.illuminance,
            shadow_maps_enabled: params.shadows,
            shadow_depth_bias: tuning.sun.shadow_depth_bias,
            shadow_normal_bias: tuning.sun.shadow_normal_bias,
            ..default()
        },
        SunDisk { angular_size: tuning.sun.disk_angular_size_deg.to_radians(), intensity: tuning.sun.disk_intensity },
        Transform::from_rotation(params.rotation),
    )
}

/// The moon's components.
pub fn moon_bundle(state: &SunState, tuning: &SkyTuning) -> impl Bundle {
    let params = moon_light(&state.moon, state.illuminance_scale, &tuning.moon);
    (
        Moon,
        DirectionalLight {
            color: srgb(tuning.moon.color),
            illuminance: params.illuminance,
            shadow_maps_enabled: params.shadows,
            ..default()
        },
        SunDisk { angular_size: tuning.moon.disk_angular_size_deg.to_radians(), intensity: tuning.moon.disk_intensity },
        Transform::from_rotation(params.rotation),
    )
}

/// Writes only the values that changed, so an idle light does not trigger change detection.
fn apply(params: LightParams, shown: bool, item: (Mut<DirectionalLight>, Mut<Transform>, Option<Mut<Visibility>>)) {
    let (mut light, mut transform, visibility) = item;
    light.reborrow().map_unchanged(|light| &mut light.illuminance).set_if_neq(params.illuminance);
    light.reborrow().map_unchanged(|light| &mut light.shadow_maps_enabled).set_if_neq(params.shadows);
    transform.reborrow().map_unchanged(|transform| &mut transform.rotation).set_if_neq(params.rotation);
    if let Some(mut visibility) = visibility {
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Pure: which of the two lights take part in rendering, `(sun, moon)`. Only one at a time: the sun while it is
/// up, else the moon while it gives light. Bevy sorts directional lights with shadow-less ones first, so a
/// dark moon (no shadows) used to be light 0, the one `bevy_grass` and other "the sun" shaders read: blades
/// turned toward the moon went black at noon. A hidden light is not extracted at all.
pub fn lights_shown(sun: &LightParams, moon: &LightParams) -> (bool, bool) {
    let sun_up = sun.illuminance > 0.0;
    (sun_up, !sun_up && moon.illuminance > 0.0)
}

/// The light components the driver writes.
type LightItem = (&'static mut DirectionalLight, &'static mut Transform, Option<&'static mut Visibility>);

/// `Update`: points and dims the sun and moon from [`SunState`] (writes only on change).
pub fn drive_lights(
    state: Res<SunState>,
    tuning: Res<SkyTuning>,
    mut suns: Query<LightItem, (With<Sun>, Without<Moon>)>,
    mut moons: Query<LightItem, (With<Moon>, Without<Sun>)>,
) {
    let sun = sun_light(&state, &tuning.sun);
    let moon = moon_light(&state.moon, state.illuminance_scale, &tuning.moon);
    let (sun_shown, moon_shown) = lights_shown(&sun, &moon);
    for item in &mut suns {
        apply(sun, sun_shown, item);
    }
    for item in &mut moons {
        apply(moon, moon_shown, item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn sun_follows_its_elevation() {
        let tuning = SkyTuning::parse(SkyTuning::embedded_text()).expect("valid");
        let mut state = SunState { elevation_deg: 45.0, azimuth_deg: 180.0, ..SunState::default() };
        let noon = sun_light(&state, &tuning.sun);
        assert_exact_eq!(noon.illuminance, tuning.sun.peak_illuminance_lux);
        assert!(noon.shadows);
        // Light travels away from the sun: sun in the south (+Z), 45 degrees up.
        let forward = noon.rotation * Vec3::NEG_Z;
        assert!((forward - Vec3::new(0.0, -1.0, -1.0).normalize()).length() < 1e-5, "{forward}");

        state.elevation_deg = -10.0;
        let night = sun_light(&state, &tuning.sun);
        assert_exact_eq!(night.illuminance, 0.0);
        assert!(!night.shadows, "no shadow pass at night");

        state.elevation_deg = 45.0;
        state.illuminance_scale = 0.3;
        assert!((sun_light(&state, &tuning.sun).illuminance - 0.3 * tuning.sun.peak_illuminance_lux).abs() < 1e-2);
    }

    #[test]
    fn moon_depends_on_phase_and_elevation() {
        let tuning = SkyTuning::parse(SkyTuning::embedded_text()).expect("valid");
        let full = MoonState { elevation_deg: 40.0, azimuth_deg: 0.0, phase: 1.0 };
        assert!((moon_light(&full, 1.0, &tuning.moon).illuminance - tuning.moon.full_illuminance_lux).abs() < 1e-6);
        let new = MoonState { phase: 0.0, ..full };
        assert_exact_eq!(moon_light(&new, 1.0, &tuning.moon).illuminance, 0.0);
        let set = MoonState { elevation_deg: -5.0, ..full };
        assert_exact_eq!(moon_light(&set, 1.0, &tuning.moon).illuminance, 0.0);
        assert!(!moon_light(&full, 1.0, &tuning.moon).shadows, "moon shadows off in sky.ron");
    }

    #[test]
    fn one_light_at_a_time() {
        let tuning = SkyTuning::parse(SkyTuning::embedded_text()).expect("valid");
        let up = SunState { elevation_deg: 45.0, ..SunState::default() };
        let down = SunState { elevation_deg: -20.0, ..SunState::default() };
        let full = MoonState { elevation_deg: 40.0, azimuth_deg: 0.0, phase: 1.0 };
        let moon = moon_light(&full, 1.0, &tuning.moon);
        assert_eq!(lights_shown(&sun_light(&up, &tuning.sun), &moon), (true, false), "day: the sun only");
        assert_eq!(lights_shown(&sun_light(&down, &tuning.sun), &moon), (false, true), "night: the moon only");
        let dark = moon_light(&MoonState { phase: 0.0, ..full }, 1.0, &tuning.moon);
        assert_eq!(lights_shown(&sun_light(&down, &tuning.sun), &dark), (false, false));
    }
}
