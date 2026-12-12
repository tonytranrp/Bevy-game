//! Physics wrapper (`bevy_rapier3d` 0.37 + `bevy-tnua` 0.33 / `bevy-tnua-rapier3d` 0.19):
//!
//! - [`PhysicsPlugin`]: Rapier in `FixedUpdate` with a fixed timestep (`controller.ron` `physics.hz`,
//!   `TimestepMode::Fixed` matching `Time<Fixed>`), gravity from the same file, and the Tnua controller
//!   plugins in the same schedule (Tnua must share Rapier's timestep). The camera's scene queries read the
//!   query pipeline of the last fixed step; static geometry does not move.
//! - [`groups`]: collision groups, incl. [`groups::CAMERA_BLOCKER`] and [`groups::PLAYER_BODY`].
//! - [`config`]: [`ControllerTuning`] (`assets/config/controller.ron`).
//! - [`controller`]: the character controller (Tnua scheme, body bundle, commands, motion, placement).
//! - [`CameraProbe`]: the sphere sweep of the camera boom.
//! - [`GroundProbe`]: rays straight down for the feet (foot IK), skipping character bodies.
//! - [`traversal`]: ledge probes and the mantle motion (rules in `logic/player/traversal.rs`).
//! - [`climb`]: surface tags, the climb-surface probe and the climb motion (rules in `logic/player/climb.rs`).

pub mod climb;
mod climb_config;
#[cfg(test)]
mod climb_tests;
pub mod config;
pub mod controller;
#[cfg(test)]
mod controller_tests;
pub mod groups;
pub mod traversal;
#[cfg(test)]
mod traversal_tests;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_rapier3d::parry::shape::Ball;
use bevy_rapier3d::prelude::{
    NoUserData, QueryFilter, RapierConfiguration, RapierPhysicsPlugin, ReadRapierContext, ShapeCastOptions,
    TimestepMode,
};
use bevy_tnua::prelude::TnuaControllerPlugin;
use bevy_tnua_rapier3d::prelude::TnuaRapier3dPlugin;

pub use config::{ControllerTuning, StaminaTuning};
pub use controller::{
    BodyTrack, CharacterBodies, CharacterCommand, CharacterControlConfig, CharacterMotion, CharacterScheme,
};
pub use groups::{camera_probe_groups, ground_probe_groups};

use crate::sdk::assets::embedded::install;

/// Adds Rapier, Tnua and the character controller (once).
pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        if app.is_plugin_added::<RapierPhysicsPlugin<NoUserData>>() {
            return;
        }
        install::<ControllerTuning>(app);
        let tuning = app.world().get_resource::<ControllerTuning>().cloned().unwrap_or_else(ControllerTuning::fallback);
        app.insert_resource(Time::<Fixed>::from_hz(f64::from(tuning.physics.hz)))
            .insert_resource(TimestepMode::Fixed {
                dt: tuning.fixed_dt(),
                substeps: usize::try_from(tuning.physics.substeps).unwrap_or(1),
            })
            .add_plugins(RapierPhysicsPlugin::<NoUserData>::default().in_fixed_schedule())
            .add_plugins((
                TnuaControllerPlugin::<CharacterScheme>::new(FixedUpdate),
                TnuaRapier3dPlugin::new(FixedUpdate),
            ))
            .add_plugins(controller::plugin)
            .add_systems(Startup, apply_gravity);
        let Some(mut configs) = app.world_mut().get_resource_mut::<Assets<controller::CharacterSchemeConfig>>() else {
            error!("physics: Tnua's configuration assets are missing (AssetPlugin?); characters get no controller");
            return;
        };
        let config = configs.add(controller::scheme_config(&tuning));
        app.insert_resource(CharacterControlConfig(config));
    }
}

/// Startup: gravity from the tuning on every Rapier context.
fn apply_gravity(tuning: Res<ControllerTuning>, mut contexts: Query<&mut RapierConfiguration>) {
    for mut configuration in &mut contexts {
        configuration.gravity = Vec3::NEG_Y * tuning.physics.gravity_mps2;
    }
}

/// Scene queries for the camera.
#[derive(SystemParam)]
pub struct CameraProbe<'w, 's> {
    rapier: ReadRapierContext<'w, 's>,
}

impl CameraProbe<'_, '_> {
    /// Sweeps a sphere of `radius_m` from `start` to `end` against colliders whose groups block the
    /// camera ([`CAMERA_BLOCKER`]; sensors ignored, `exclude` = the followed body). Returns the distance
    /// from `start` of the sphere centre at the first contact, `None` if the way is clear, no physics
    /// world exists, or the input is degenerate. A start already inside geometry reports 0.
    pub fn sweep(&self, start: Vec3, end: Vec3, radius_m: f32, exclude: Option<Entity>) -> Option<f32> {
        let delta = end - start;
        let length = delta.length();
        if !(length.is_finite() && length > 1e-5 && radius_m.is_finite() && radius_m > 0.0 && start.is_finite()) {
            return None;
        }
        let context = self.rapier.single().ok()?;
        let mut filter = QueryFilter::default().exclude_sensors().groups(camera_probe_groups());
        if let Some(body) = exclude {
            filter = filter.exclude_rigid_body(body).exclude_collider(body);
        }
        let ball = Ball::new(radius_m);
        // Unit velocity: time of impact = distance.
        let options = ShapeCastOptions::with_max_time_of_impact(length);
        let (_, hit) = context.cast_shape(start, Quat::IDENTITY, delta / length, &ball, options, filter)?;
        Some(hit.time_of_impact.clamp(0.0, length))
    }
}

/// A ground point under a ray.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundHit {
    pub point: Vec3,
    /// Unit, pointing up (`Vec3::Y` when the hit's normal is unusable, e.g. a ray starting inside).
    pub normal: Vec3,
}

/// Ground rays for the feet.
#[derive(SystemParam)]
pub struct GroundProbe<'w, 's> {
    rapier: ReadRapierContext<'w, 's>,
}

impl GroundProbe<'_, '_> {
    /// The first solid, non-sensor collider straight down from `origin` within `length_m`, character bodies
    /// skipped ([`groups::PLAYER_BODY`]). `None` if nothing is hit, no physics world exists or the input is
    /// degenerate.
    pub fn down(&self, origin: Vec3, length_m: f32) -> Option<GroundHit> {
        if !(origin.is_finite() && length_m.is_finite() && length_m > 0.0) {
            return None;
        }
        let context = self.rapier.single().ok()?;
        let filter = QueryFilter::default().exclude_sensors().groups(ground_probe_groups());
        let (_, hit) = context.cast_ray_and_get_normal(origin, Vec3::NEG_Y, length_m, true, filter)?;
        let normal =
            hit.normal.try_normalize().filter(|normal| normal.y > 0.0 && hit.time_of_impact > 0.0).unwrap_or(Vec3::Y);
        hit.point.is_finite().then_some(GroundHit { point: hit.point, normal })
    }
}

/// Test helper for other layers' tests: a static box collider (half extents) that blocks the camera.
#[cfg(test)]
pub fn wall_collider(half_extents: Vec3) -> impl Bundle {
    bevy_rapier3d::prelude::Collider::cuboid(half_extents.x, half_extents.y, half_extents.z)
}

#[cfg(test)]
mod tests {
    use bevy::time::TimeUpdateStrategy;
    use bevy_rapier3d::prelude::{Collider, CollisionGroups, Group, Sensor};

    use super::*;
    use crate::sdk::terrain::collider::heightfield_collider;
    use crate::sdk::terrain::{Heightmap, HeightmapLayout};

    #[derive(Resource, Default)]
    struct Probes(Vec<Option<f32>>);

    #[derive(Resource)]
    struct Rays(Vec<(Vec3, Vec3, f32)>);

    #[derive(Resource, Default)]
    struct Exclude(Option<Entity>);

    fn probe(probe: CameraProbe, rays: Res<Rays>, exclude: Option<Res<Exclude>>, mut out: ResMut<Probes>) {
        let exclude = exclude.and_then(|e| e.0);
        out.0 = rays.0.iter().map(|&(a, b, r)| probe.sweep(a, b, r, exclude)).collect();
    }

    fn physics_app(rays: Vec<(Vec3, Vec3, f32)>) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default()))
            .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(1.0 / 60.0)))
            .add_plugins(PhysicsPlugin)
            .init_resource::<Probes>()
            .insert_resource(Rays(rays))
            .add_systems(Update, probe);
        app
    }

    #[test]
    fn sweep_hits_blockers_and_ignores_the_rest() {
        let rays = vec![
            (Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 1.0, 10.0), 0.25), // wall at z = 5 (cuboid half 0.5)
            (Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 1.0, 3.0), 0.25),  // stops short of it
            (Vec3::new(20.0, 1.0, 0.0), Vec3::new(20.0, 1.0, 10.0), 0.25), // sensor only
            (Vec3::new(40.0, 1.0, 0.0), Vec3::new(40.0, 1.0, 10.0), 0.25), // non-blocking group
        ];
        let mut app = physics_app(rays);
        app.world_mut().spawn((Collider::cuboid(5.0, 5.0, 0.5), Transform::from_xyz(0.0, 0.0, 5.0)));
        app.world_mut().spawn((Collider::cuboid(5.0, 5.0, 0.5), Sensor, Transform::from_xyz(20.0, 0.0, 5.0)));
        app.world_mut().spawn((
            Collider::cuboid(5.0, 5.0, 0.5),
            // A prop group without CAMERA_BLOCKER (e.g. a plant that fades instead).
            CollisionGroups::new(Group::GROUP_3, Group::GROUP_3),
            Transform::from_xyz(40.0, 0.0, 5.0),
        ));
        for _ in 0..3 {
            app.update();
        }
        let hits = &app.world().resource::<Probes>().0;
        let wall = hits.first().copied().flatten().expect("the wall blocks");
        // Wall face at z = 4.5, sphere radius 0.25: centre stops at 4.25.
        assert!((wall - 4.25).abs() < 0.02, "{wall}");
        assert_eq!(hits.get(1).copied().flatten(), None, "short of the wall");
        assert_eq!(hits.get(2).copied().flatten(), None, "sensors do not block the camera");
        assert_eq!(hits.get(3).copied().flatten(), None, "colliders outside CAMERA_BLOCKER do not block it");
    }

    #[test]
    fn the_followed_entity_is_excluded() {
        let mut app = physics_app(vec![(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 1.0, 10.0), 0.25)]);
        let own = app.world_mut().spawn((Collider::cuboid(5.0, 5.0, 0.5), Transform::from_xyz(0.0, 0.0, 5.0))).id();
        for _ in 0..3 {
            app.update();
        }
        assert!(app.world().resource::<Probes>().0.first().copied().flatten().is_some(), "blocks when not excluded");
        app.world_mut().insert_resource(Exclude(Some(own)));
        app.update();
        assert_eq!(
            app.world().resource::<Probes>().0.first().copied().flatten(),
            None,
            "its own collider never blocks"
        );
    }

    #[test]
    fn terrain_heightfield_blocks_the_camera() {
        // A 3 x 3 heightmap 8 m across, flat at 2 m: a sweep straight down from 10 m hits at 8 - r.
        let layout = HeightmapLayout { samples: 3, size_m: 8.0, height_min_m: 0.0, height_max_m: 4.0 };
        let map = Heightmap::new(layout, vec![2.0; 9]).expect("valid heightmap");
        let collider = heightfield_collider(&map, None).expect("collider");
        let mut app = physics_app(vec![(Vec3::new(0.5, 10.0, 0.5), Vec3::new(0.5, -10.0, 0.5), 0.3)]);
        app.world_mut().spawn((collider, Transform::default()));
        for _ in 0..3 {
            app.update();
        }
        let hit = app.world().resource::<Probes>().0.first().copied().flatten().expect("ground hit");
        assert!((hit - (8.0 - 0.3)).abs() < 0.02, "{hit}");
    }

    #[derive(Resource, Default)]
    struct Grounds(Vec<Option<GroundHit>>);

    #[test]
    fn ground_rays_find_slopes_and_skip_character_bodies() {
        let mut app = physics_app(Vec::new());
        app.init_resource::<Grounds>().add_systems(Update, |probe: GroundProbe, mut out: ResMut<Grounds>| {
            out.0 = vec![
                probe.down(Vec3::new(0.0, 5.0, 0.0), 10.0),
                probe.down(Vec3::new(30.0, 5.0, 0.0), 10.0),
                probe.down(Vec3::new(0.0, 5.0, 0.0), 1.0),
                probe.down(Vec3::NAN, 10.0),
            ];
        });
        // A 25 degree ramp through the origin (top face), and a character body standing on plain ground.
        let slope = 25f32.to_radians();
        app.world_mut().spawn((
            Collider::cuboid(10.0, 0.5, 10.0),
            Transform::from_rotation(Quat::from_rotation_x(slope)).with_translation(Vec3::NEG_Y * 0.5 / slope.cos()),
        ));
        app.world_mut().spawn((Collider::cuboid(10.0, 0.5, 10.0), Transform::from_xyz(30.0, -0.5, 0.0)));
        app.world_mut().spawn((
            Collider::ball(0.5),
            crate::sdk::physics::groups::player_body_groups(),
            Transform::from_xyz(30.0, 1.0, 0.0),
        ));
        for _ in 0..3 {
            app.update();
        }
        let hits = &app.world().resource::<Grounds>().0;
        let ramp = hits.first().copied().flatten().expect("the ramp");
        assert!(ramp.point.y.abs() < 0.01, "{}", ramp.point);
        assert!((ramp.normal.angle_between(Vec3::Y) - slope).abs() < 1e-3, "{}", ramp.normal);
        let flat = hits.get(1).copied().flatten().expect("ground under the body");
        assert!(flat.point.y.abs() < 0.01, "the body above it is skipped: {}", flat.point);
        assert_eq!(hits.get(2).copied().flatten(), None, "too short");
        assert_eq!(hits.get(3).copied().flatten(), None, "degenerate");
    }

    #[test]
    fn degenerate_sweeps_and_no_world() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Probes>()
            .insert_resource(Rays(vec![
                (Vec3::ZERO, Vec3::Z, 0.2),
                (Vec3::ZERO, Vec3::ZERO, 0.2),
                (Vec3::ZERO, Vec3::Z, 0.0),
            ]))
            .add_systems(Update, probe);
        app.update();
        assert_eq!(app.world().resource::<Probes>().0, vec![None, None, None], "no Rapier world: clear");
    }
}
