//! The physically based sky: an `Atmosphere` entity (Earth, `ScatteringMedium::earth`) and
//! the per-camera opt-in.
//!
//! - [`Sky`] on an entity spawns its children when added: the atmosphere (planet centre one
//!   radius below the scene origin, so Y = 0 is sea level), the [`Sun`](super::sun::Sun) and
//!   the [`Moon`](super::sun::Moon). It also sets the directional shadow map size.
//! - [`SkyCamera`] on a `Camera3d` adds `AtmosphereSettings` (which requires `Hdr`),
//!   `AtmosphereEnvironmentMapLight` (sky-lit ambient and reflections), `Exposure`,
//!   `AmbientLight` and `DistanceFog`. The exposure, fill light and fog then follow
//!   [`SunState`] and [`FogBlend`] every frame. Removing `SkyCamera` removes them again.
//!
//! Exposure: the sun is physical (~100 klx at the ground), so sky cameras use EV100 13.5 by
//! day (Bevy's default camera EV100 is 9.7, tuned for ~10 klx scenes) and fall to -1.5 at
//! night so moonlight (~0.3 lux) stays readable. Both from `sky.ron`.

use bevy::camera::Exposure;
use bevy::light::atmosphere::ScatteringMedium;
use bevy::light::{Atmosphere, AtmosphereEnvironmentMapLight, DirectionalLightShadowMap};
use bevy::pbr::{AtmosphereSettings, DistanceFog};
use bevy::prelude::*;

use super::SunState;
use super::config::{ExposureTuning, SkyTuning};
use super::fog::{FogBlend, fog_settings};
use super::shadows::cascade_config;
use super::sun::{moon_bundle, sun_bundle};
use crate::utils::math::sun::daylight_factor;

/// LUT resolutions of the Earth scattering medium (Bevy's defaults).
const MEDIUM_RESOLUTION: u32 = 256;

/// Root of a sky: insert it (with any scoping component) to spawn the atmosphere, sun and moon.
#[derive(Component, Debug, Default, Clone, Copy)]
#[require(Transform, Visibility)]
pub struct Sky;

/// Marks the atmosphere entity of a [`Sky`].
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct SkyAtmosphere;

/// Marks a `Camera3d` that renders the sky and follows the sky's exposure and fog.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct SkyCamera;

/// Pure: daylight (0 = night, 1 = day) from the sun's elevation.
pub fn daylight(state: &SunState, tuning: &ExposureTuning) -> f32 {
    daylight_factor(state.elevation_deg, tuning.night_at_deg, tuning.day_at_deg)
}

/// Pure: camera EV100 at `daylight` (interpolated in EV, i.e. log, space).
pub fn exposure_ev100(tuning: &ExposureTuning, daylight: f32) -> f32 {
    tuning.night_ev100 + (tuning.day_ev100 - tuning.night_ev100) * daylight.clamp(0.0, 1.0)
}

/// Pure: ambient fill (cd/m^2) at `daylight`.
pub fn ambient_nits(tuning: &ExposureTuning, daylight: f32) -> f32 {
    tuning.ambient_night_nits + (tuning.ambient_day_nits - tuning.ambient_night_nits) * daylight.clamp(0.0, 1.0)
}

/// Observer: fills a new [`Sky`].
pub fn spawn_sky(
    add: On<Add<Sky>>,
    mut commands: Commands,
    tuning: Res<SkyTuning>,
    state: Res<SunState>,
    mediums: Option<ResMut<Assets<ScatteringMedium>>>,
    shadow_map: Option<ResMut<DirectionalLightShadowMap>>,
) {
    let sky = add.event().entity;
    if let Some(mut mediums) = mediums {
        let atmosphere = Atmosphere::earth(mediums.add(ScatteringMedium::earth(MEDIUM_RESOLUTION, MEDIUM_RESOLUTION)));
        let below = atmosphere.inner_radius;
        commands.spawn((
            Name::new("Atmosphere"),
            SkyAtmosphere,
            atmosphere,
            Transform::from_xyz(0.0, -below, 0.0),
            ChildOf(sky),
        ));
    } else {
        warn!("sky {sky}: no ScatteringMedium assets (renderer missing), spawning lights only");
    }
    commands.spawn((Name::new("Sun"), sun_bundle(&state, &tuning), cascade_config(&tuning.shadows), ChildOf(sky)));
    commands.spawn((Name::new("Moon"), moon_bundle(&state, &tuning), ChildOf(sky)));
    if let Some(mut shadow_map) = shadow_map
        && shadow_map.size != tuning.shadows.map_size
    {
        shadow_map.size = tuning.shadows.map_size;
    }
}

/// Observer: opts a camera into the sky.
pub fn add_sky_camera(
    add: On<Add<SkyCamera>>,
    mut commands: Commands,
    tuning: Res<SkyTuning>,
    state: Res<SunState>,
    blend: Res<FogBlend>,
) {
    let daylight = daylight(&state, &tuning.exposure);
    let atmosphere = &tuning.atmosphere;
    let size = atmosphere.environment_size;
    commands.entity(add.event().entity).insert((
        AtmosphereSettings { aerial_view_lut_max_distance: atmosphere.aerial_view_max_distance_m, ..default() },
        AtmosphereEnvironmentMapLight {
            intensity: atmosphere.environment_intensity,
            size: UVec2::splat(size),
            ..default()
        },
        Exposure { ev100: exposure_ev100(&tuning.exposure, daylight) },
        AmbientLight { brightness: ambient_nits(&tuning.exposure, daylight), ..default() },
        fog_settings(&tuning.fog, *blend, daylight),
    ));
}

/// Observer: a camera leaves the sky.
pub fn remove_sky_camera(remove: On<Remove<SkyCamera>>, mut commands: Commands) {
    if let Ok(mut camera) = commands.get_entity(remove.event().entity) {
        camera.try_remove::<(AtmosphereSettings, AtmosphereEnvironmentMapLight, Exposure, AmbientLight, DistanceFog)>();
    }
}

/// `Update`: exposure, fill light and fog of sky cameras from [`SunState`] and [`FogBlend`].
/// Writes only when the inputs (daylight, blend, tuning) changed; new cameras get their
/// values from [`add_sky_camera`].
pub fn drive_sky_cameras(
    tuning: Res<SkyTuning>,
    state: Res<SunState>,
    blend: Res<FogBlend>,
    mut last: Local<Option<(FogBlend, f32)>>,
    mut cameras: Query<(&mut Exposure, &mut AmbientLight, &mut DistanceFog), With<SkyCamera>>,
) {
    let daylight = daylight(&state, &tuning.exposure);
    let inputs = (*blend, daylight);
    if *last == Some(inputs) && !tuning.is_changed() {
        return;
    }
    *last = Some(inputs);
    let ev100 = exposure_ev100(&tuning.exposure, daylight);
    let ambient = ambient_nits(&tuning.exposure, daylight);
    let fog = fog_settings(&tuning.fog, *blend, daylight);
    for (mut exposure, mut light, mut distance_fog) in &mut cameras {
        exposure.ev100 = ev100;
        light.brightness = ambient;
        *distance_fog = fog.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn exposure_follows_daylight() {
        let tuning = SkyTuning::parse(SkyTuning::embedded_text()).expect("valid").exposure;
        let at = |elevation_deg: f32| daylight(&SunState { elevation_deg, ..SunState::default() }, &tuning);
        assert_exact_eq!(at(45.0), 1.0);
        assert_exact_eq!(at(-40.0), 0.0);
        assert!(at(0.0) > 0.0 && at(0.0) < 1.0);
        assert_exact_eq!(exposure_ev100(&tuning, 1.0), tuning.day_ev100);
        assert_exact_eq!(exposure_ev100(&tuning, 0.0), tuning.night_ev100);
        assert_exact_eq!(ambient_nits(&tuning, 0.0), tuning.ambient_night_nits);
        // Monotonic in elevation.
        let mut last = f32::MIN;
        for step in 0..=60u8 {
            let ev = exposure_ev100(&tuning, at(-20.0 + f32::from(step)));
            assert!(ev >= last);
            last = ev;
        }
    }

    #[test]
    fn sky_and_camera_get_their_parts() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<ScatteringMedium>()
            .init_resource::<DirectionalLightShadowMap>()
            .add_plugins(super::super::SkyPlugin);
        let sky = app.world_mut().spawn(Sky).id();
        let camera = app.world_mut().spawn((Camera3d::default(), SkyCamera)).id();
        app.update();

        let world = app.world_mut();
        let children: Vec<Entity> = world.get::<Children>(sky).expect("children").iter().collect();
        assert_eq!(children.len(), 3, "atmosphere, sun, moon");
        let atmosphere = children.iter().find(|&&e| world.get::<Atmosphere>(e).is_some()).expect("atmosphere");
        let transform = world.get::<Transform>(*atmosphere).expect("transform");
        assert!(transform.translation.y < -6.0e6, "planet centre below the scene");
        let tuning = world.resource::<SkyTuning>().clone();
        assert_eq!(world.resource::<DirectionalLightShadowMap>().size, tuning.shadows.map_size);
        assert!(world.get::<AtmosphereSettings>(camera).is_some());
        assert!(world.get::<AtmosphereEnvironmentMapLight>(camera).is_some());
        assert!(world.get::<bevy::camera::Hdr>(camera).is_some(), "required by AtmosphereSettings");

        // Night: exposure follows, the sun light goes dark.
        world.resource_mut::<SunState>().elevation_deg = -30.0;
        app.update();
        let world = app.world_mut();
        assert_exact_eq!(world.get::<Exposure>(camera).expect("exposure").ev100, tuning.exposure.night_ev100);
        let mut suns = world.query_filtered::<&DirectionalLight, With<super::super::sun::Sun>>();
        assert_exact_eq!(suns.single(world).expect("one sun").illuminance, 0.0);

        world.entity_mut(camera).remove::<SkyCamera>();
        app.update();
        assert!(app.world().get::<AtmosphereSettings>(camera).is_none());
    }
}
