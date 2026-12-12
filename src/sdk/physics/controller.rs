//! The character controller: bevy-tnua 0.33 (floating capsule, `TnuaBuiltinWalk` + jump + crouch) over
//! Rapier, wrapped so gameplay only sees our own components:
//!
//! - [`CharacterCommand`] (input, written by gameplay in `Update`): wanted planar velocity, jump held /
//!   pressed (a press is fed to Tnua for `jump.input_buffer_s` or until a jump starts, so a tap in the air
//!   just before touching down still jumps), crouch.
//! - [`CharacterMotion`] (output, after every fixed step): grounded, crouching, velocity, ground proximity,
//!   counters of jumps and landings (so frames that run zero or several fixed steps lose nothing).
//! - [`BodyTrack`]: the body's last two fixed-step positions, for interpolating what is shown.
//! - [`CharacterBodies`]: placing a body (teleport + full reset).
//!
//! Frame order: everything runs in `FixedUpdate` (Rapier's `PhysicsSet` and Tnua's sets are there too):
//! [`CharacterSet::Prepare`] (settle hold, body `GlobalTransform` refresh) before Tnua's sensors, then the
//! sensors, [`CharacterSet::Feed`] (in `TnuaUserControlsSystems`), Tnua logic -> motors, Rapier
//! `SyncBackend -> StepSimulation -> Writeback`, then [`CharacterSet::Track`].
//!
//! The body: a dynamic rigid body with all rotations locked (the body never turns; the player entity's
//! yaw is the facing, see `logic/camera/facing.rs`), a capsule from `step_height_m` to `height_m` above the
//! feet, centred at the float height Tnua's spring keeps above the ground, a disc ground probe slightly
//! smaller than the capsule (ledges), and its own collision group (the camera probe never sees it).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_rapier3d::prelude::{
    Ccd, Collider, ColliderMassProperties, ExternalForce, Friction, GravityScale, LockedAxes, PhysicsSet, QueryFilter,
    ReadRapierContext, RigidBody, Velocity,
};
use bevy_tnua::builtins::{TnuaBuiltinCrouch, TnuaBuiltinCrouchConfig, TnuaBuiltinJumpConfig, TnuaBuiltinWalkConfig};
use bevy_tnua::prelude::*;
use bevy_tnua::{TnuaMotor, TnuaToggle};
use bevy_tnua_rapier3d::prelude::TnuaRapier3dSensorShape;

use super::config::ControllerTuning;
use super::groups::player_body_groups;

/// The control scheme: walk basis plus jump and crouch actions.
#[derive(TnuaScheme)]
#[scheme(basis = TnuaBuiltinWalk)]
pub enum CharacterScheme {
    /// Held: full height; released early: a shorter jump.
    Jump(TnuaBuiltinJump),
    /// Held: the body sinks by `crouch.sink_m`.
    Crouch(TnuaBuiltinCrouch),
}

/// Controller sets in `FixedUpdate`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CharacterSet {
    /// Before Tnua's sensors: the settle hold and the bodies' `GlobalTransform` (Rapier's writeback only
    /// writes `Transform`; a second fixed step in one frame would otherwise sense from the old position).
    Prepare,
    /// Command feeding (inside `TnuaUserControlsSystems`).
    Feed,
    /// After Rapier's writeback: positions and motion state.
    Track,
}

/// Marks a character's physics body.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct CharacterBody;

/// What the character wants. Gameplay writes it every frame; the fixed steps read it.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
#[expect(clippy::struct_excessive_bools, reason = "independent inputs of one frame (held, pressed, crouch, blocked)")]
pub struct CharacterCommand {
    /// Wanted planar velocity (world, m/s).
    pub velocity: Vec3,
    /// The jump button is held.
    pub jump_held: bool,
    /// A new jump press (set by gameplay; the fixed step turns it into [`Self::jump_buffer_s`]).
    pub jump_pressed: bool,
    /// The crouch button is held.
    pub crouch: bool,
    /// Seconds a press is still fed as a jump (controller-owned: gameplay leaves it alone).
    pub jump_buffer_s: f32,
    /// No jump may start this step (gameplay's distance-aware coyote cut-off, a mantle latch). A buffered
    /// press is kept.
    pub jump_blocked: bool,
}

/// What the controller did (updated after every fixed step).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent controller facts read by different rules (mode, animation, landing)"
)]
pub struct CharacterMotion {
    /// Standing on something (including coyote time after walking off a ledge).
    pub grounded: bool,
    /// The crouch action is running.
    pub crouching: bool,
    /// The body's velocity (m/s).
    pub velocity: Vec3,
    /// Distance from the body centre down to the ground while grounded.
    pub ground_proximity: Option<f32>,
    /// Jumps started so far.
    pub jumps: u32,
    /// Landings so far (airborne -> grounded).
    pub landings: u32,
    /// Downward speed at the last landing (m/s, >= 0).
    pub last_landing_speed: f32,
    /// In an airborne phase (after coyote time or a jump); the next ground contact is a landing.
    pub airborne: bool,
    /// Fastest downward speed of the current airborne phase.
    pub air_fall_speed: f32,
    /// Held still by the settle hold.
    pub held: bool,
    /// Being carried over a ledge (`traversal::MantleMotion`): the controller is off.
    pub mantling: bool,
    /// On a wall (`climb::ClimbMotion`): the controller is off.
    pub climbing: bool,
    /// Seconds since the ground sensor last had ground under it (0 while standing; counts through coyote time).
    pub unsupported_s: f32,
    /// Highest body centre of the current airborne phase, and the drop of the last landing (m).
    pub air_top_y: f32,
    pub last_drop_m: f32,
}

/// The body's last two fixed-step positions (centre).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct BodyTrack {
    pub previous: Vec3,
    pub current: Vec3,
}

impl BodyTrack {
    /// Both positions at `at` (no interpolation across a teleport).
    pub fn snap(at: Vec3) -> Self {
        Self { previous: at, current: at }
    }

    /// The position `fraction` (0..1) of the way from the previous to the current step.
    pub fn interpolate(&self, fraction: f32) -> Vec3 {
        self.previous.lerp(self.current, fraction.clamp(0.0, 1.0))
    }
}

/// While present the body is held still (no gravity, controller off) until ground is found below it or
/// the time runs out: an async terrain may not have its collider yet after a spawn or a placement.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct SettleHold {
    pub remaining_s: f32,
}

/// The shared Tnua configuration asset built from [`ControllerTuning`].
#[derive(Resource, Debug, Clone)]
pub struct CharacterControlConfig(pub Handle<CharacterSchemeConfig>);

/// Pure: Tnua's configuration from our tuning. Walk speed is 1 so `desired_motion` is the velocity in m/s.
pub fn scheme_config(tuning: &ControllerTuning) -> CharacterSchemeConfig {
    let (walk, jump, body) = (&tuning.walk, &tuning.jump, &tuning.body);
    CharacterSchemeConfig {
        basis: TnuaBuiltinWalkConfig {
            speed: 1.0,
            float_height: body.float_height_m(),
            headroom: None,
            cling_distance: walk.cling_distance_m,
            spring_strength: walk.spring_strength,
            spring_dampening: walk.spring_dampening,
            acceleration: walk.acceleration_mps2,
            air_acceleration: walk.air_acceleration_mps2,
            coyote_time: walk.coyote_time_s,
            free_fall_extra_gravity: walk.free_fall_extra_gravity_mps2,
            // Rotation is locked on the rigid body: no tilt correction or turning torque.
            tilt_offset_angvel: 0.0,
            tilt_offset_angacl: 0.0,
            turning_angvel: 0.0,
            max_slope: walk.max_slope_deg.to_radians(),
        },
        jump: TnuaBuiltinJumpConfig {
            height: jump.height_m,
            shorten_extra_gravity: jump.shorten_extra_gravity_mps2,
            fall_extra_gravity: jump.fall_extra_gravity_mps2,
            takeoff_extra_gravity: jump.takeoff_extra_gravity_mps2,
            peak_prevention_extra_gravity: jump.peak_prevention_extra_gravity_mps2,
            input_buffer_time: jump.input_buffer_s,
            ..default()
        },
        crouch: TnuaBuiltinCrouchConfig { float_offset: -tuning.crouch.sink_m, ..default() },
    }
}

/// Everything a character body needs, with its feet at `feet` (held until ground is found).
pub fn character_body(tuning: &ControllerTuning, config: &CharacterControlConfig, feet: Vec3) -> impl Bundle {
    let body = &tuning.body;
    let centre = feet + Vec3::Y * body.float_height_m();
    (
        (
            Name::new("Character body"),
            CharacterBody,
            RigidBody::Dynamic,
            Collider::capsule_y(body.half_segment_m(), body.radius_m),
            ColliderMassProperties::Mass(body.mass_kg),
            // The body floats; only walls touch it. No friction so it never sticks to them.
            Friction::coefficient(0.0),
            LockedAxes::ROTATION_LOCKED,
            player_body_groups(),
            Transform::from_translation(centre),
            Velocity::zero(),
            GravityScale(1.0),
            // Continuous collision detection: fast falls never step through thin ground.
            Ccd::enabled(),
        ),
        (
            TnuaController::<CharacterScheme>::default(),
            TnuaConfig::<CharacterScheme>(config.0.clone()),
            TnuaRapier3dSensorShape(Collider::cylinder(0.01, body.radius_m * body.sensor_radius_fraction).raw),
            CharacterCommand::default(),
            CharacterMotion { held: true, ..default() },
            BodyTrack::snap(centre),
            SettleHold { remaining_s: tuning.settle.timeout_s },
        ),
    )
}

/// `FixedUpdate`, `CharacterSet::Prepare`: `GlobalTransform` of the (root) bodies from their `Transform`, so
/// Tnua's tracker and ground sensor see the last step's position also on the second step of a frame.
pub fn refresh_body_globals(
    mut bodies: Query<(&Transform, &mut GlobalTransform), (With<CharacterBody>, Without<ChildOf>)>,
) {
    for (transform, mut global) in &mut bodies {
        let fresh = GlobalTransform::from(*transform);
        if *global != fresh {
            *global = fresh;
        }
    }
}

/// `FixedUpdate`, `CharacterSet::Prepare`: the hold of bodies whose ground may not exist yet.
pub fn settle_bodies(
    time: Res<Time>,
    tuning: Res<ControllerTuning>,
    rapier: ReadRapierContext,
    mut commands: Commands,
    mut bodies: Query<
        (Entity, &Transform, &mut SettleHold, &mut Velocity, &mut GravityScale, &mut CharacterMotion),
        With<CharacterBody>,
    >,
) {
    let context = rapier.single().ok();
    for (entity, transform, mut hold, mut velocity, mut gravity, mut motion) in &mut bodies {
        let filter = QueryFilter::default().exclude_sensors().exclude_rigid_body(entity).exclude_collider(entity);
        let ground = context.as_ref().and_then(|context| {
            context.cast_ray(transform.translation, Vec3::NEG_Y, tuning.settle.probe_m, true, filter)
        });
        hold.remaining_s -= time.delta_secs();
        if ground.is_some() || hold.remaining_s <= 0.0 {
            if ground.is_none() {
                warn!(
                    "character body {entity}: no ground within {} m after the settle hold; releasing it",
                    tuning.settle.probe_m
                );
            }
            commands.entity(entity).remove::<SettleHold>().insert(TnuaToggle::Enabled);
            gravity.0 = 1.0;
            motion.held = false;
        } else {
            commands.entity(entity).insert(TnuaToggle::Disabled);
            *velocity = Velocity::zero();
            gravity.0 = 0.0;
            motion.held = true;
        }
    }
}

/// Pure: a velocity with its downward part capped at `max_fall_mps`.
pub fn capped_fall(velocity: Vec3, max_fall_mps: f32) -> Vec3 {
    if velocity.y < -max_fall_mps { velocity.with_y(-max_fall_mps) } else { velocity }
}

/// `FixedUpdate`, `CharacterSet::Prepare` and `CharacterSet::Track`: no body falls faster than
/// `physics.max_fall_speed_mps` (before the step, and again after it so what is reported respects it).
pub fn cap_fall_speed(tuning: Res<ControllerTuning>, mut bodies: Query<&mut Velocity, With<CharacterBody>>) {
    for mut velocity in &mut bodies {
        let capped = capped_fall(velocity.linear, tuning.physics.max_fall_speed_mps);
        if capped != velocity.linear {
            velocity.linear = capped;
        }
    }
}

/// `FixedUpdate`, `CharacterSet::Feed` (inside `TnuaUserControlsSystems`): commands -> Tnua. A held body gets
/// no actions (a press during the hold must not fire when it ends) and its presses are dropped.
pub fn feed_controllers(
    time: Res<Time>,
    tuning: Res<ControllerTuning>,
    mut bodies: Query<
        (&mut CharacterCommand, &CharacterMotion, &mut TnuaController<CharacterScheme>),
        With<CharacterBody>,
    >,
) {
    for (mut command, motion, mut controller) in &mut bodies {
        controller.initiate_action_feeding();
        let velocity =
            if command.velocity.is_finite() && !motion.held { command.velocity.with_y(0.0) } else { Vec3::ZERO };
        controller.basis = TnuaBuiltinWalk { desired_motion: velocity, desired_forward: None };
        if command.jump_pressed {
            command.jump_pressed = false;
            command.jump_buffer_s = tuning.jump.input_buffer_s;
        }
        if motion.held {
            command.jump_buffer_s = 0.0;
            continue;
        }
        if (command.jump_held || command.jump_buffer_s > 0.0) && !command.jump_blocked {
            controller.action(CharacterScheme::Jump(TnuaBuiltinJump::default()));
        }
        command.jump_buffer_s = (command.jump_buffer_s - time.delta_secs()).max(0.0);
        if command.crouch {
            controller.action(CharacterScheme::Crouch(TnuaBuiltinCrouch));
        }
    }
}

/// `FixedUpdate`, `CharacterSet::Track` (after Rapier's writeback): positions and motion state.
pub fn track_bodies(
    time: Res<Time>,
    tuning: Res<ControllerTuning>,
    mut bodies: Query<
        (
            &Transform,
            &Velocity,
            &TnuaController<CharacterScheme>,
            &mut BodyTrack,
            &mut CharacterMotion,
            &mut CharacterCommand,
        ),
        With<CharacterBody>,
    >,
) {
    for (transform, velocity, controller, mut track, mut motion, mut command) in &mut bodies {
        track.previous = track.current;
        track.current = transform.translation;
        // Held, or Tnua has not pulled its configuration yet: nothing to report.
        let (false, Ok(airborne)) = (motion.held, controller.is_airborne()) else {
            continue;
        };
        let grounded = !airborne;
        motion.unsupported_s = if controller.basis_memory.standing_on_entity().is_some() {
            0.0
        } else {
            motion.unsupported_s + time.delta_secs()
        };
        if controller.action_flow_status().just_starting() == Some(CharacterSchemeActionDiscriminant::Jump) {
            motion.jumps += 1;
            command.jump_buffer_s = 0.0;
        }
        if airborne {
            if !motion.airborne {
                motion.air_top_y = transform.translation.y;
            }
            motion.airborne = true;
            motion.air_fall_speed = motion.air_fall_speed.max(-velocity.linear.y);
            motion.air_top_y = motion.air_top_y.max(transform.translation.y);
        } else if motion.airborne {
            motion.airborne = false;
            motion.landings += 1;
            motion.last_landing_speed = motion.air_fall_speed.max(0.0);
            motion.last_drop_m = (motion.air_top_y - transform.translation.y).max(0.0);
            motion.air_fall_speed = 0.0;
        }
        motion.grounded = grounded;
        motion.crouching = controller.action_discriminant() == Some(CharacterSchemeActionDiscriminant::Crouch);
        motion.velocity = velocity.linear;
        motion.ground_proximity =
            grounded.then(|| tuning.body.float_height_m() + controller.basis_memory.standing_offset.y);
    }
}

/// Character bodies for gameplay: placing them.
#[derive(SystemParam)]
pub struct CharacterBodies<'w, 's> {
    tuning: Res<'w, ControllerTuning>,
    commands: Commands<'w, 's>,
    bodies: Query<
        'w,
        's,
        (
            &'static mut Transform,
            &'static mut Velocity,
            &'static mut ExternalForce,
            &'static mut TnuaController<CharacterScheme>,
            &'static mut TnuaMotor,
            &'static mut BodyTrack,
            &'static mut CharacterMotion,
            &'static mut CharacterCommand,
        ),
        With<CharacterBody>,
    >,
    climbs: Query<'w, 's, &'static mut super::climb::ClimbMotion>,
}

impl CharacterBodies<'_, '_> {
    /// Teleports a body so its feet are at `feet`: zero velocity and forces, a fresh controller (no carried
    /// jump or crouch, no stale ground contact), no interpolation across the jump, the settle hold re-armed.
    /// The jump / landing counters keep counting. `false` if `body` is not a character body.
    pub fn place(&mut self, body: Entity, feet: Vec3) -> bool {
        let Ok((mut transform, mut velocity, mut force, mut controller, mut motor, mut track, mut motion, mut command)) =
            self.bodies.get_mut(body)
        else {
            return false;
        };
        let centre = feet + Vec3::Y * self.tuning.body.float_height_m();
        transform.translation = centre;
        transform.rotation = Quat::IDENTITY;
        *velocity = Velocity::zero();
        *force = ExternalForce::default();
        *controller = TnuaController::default();
        *motor = TnuaMotor::default();
        *track = BodyTrack::snap(centre);
        *motion = CharacterMotion { jumps: motion.jumps, landings: motion.landings, held: true, ..default() };
        *command = CharacterCommand::default();
        // A placement ends any move in progress.
        self.commands
            .entity(body)
            .remove::<(super::traversal::MantleMotion, super::climb::ClimbMotion)>()
            .insert((SettleHold { remaining_s: self.tuning.settle.timeout_s }, TnuaToggle::Disabled));
        true
    }

    /// Starts carrying a body over a ledge to stand with its feet at `stand_feet`, in `duration_s` (the controller
    /// is off meanwhile). `false` if `body` is not a character body or is already moving.
    pub fn start_mantle(&mut self, body: Entity, stand_feet: Vec3, duration_s: f32) -> bool {
        let Ok((transform, mut velocity, _, _, _, _, mut motion, _)) = self.bodies.get_mut(body) else { return false };
        if !(stand_feet.is_finite() && duration_s.is_finite() && duration_s > 0.0) || motion.mantling {
            return false;
        }
        motion.mantling = true;
        let from = transform.translation;
        let to = stand_feet + Vec3::Y * self.tuning.body.float_height_m();
        *velocity = Velocity::zero();
        let rise_share = self.tuning.traversal.rise_share;
        self.commands.entity(body).insert((
            super::traversal::MantleMotion { from, to, elapsed_s: 0.0, duration_s, rise_share },
            TnuaToggle::Disabled,
        ));
        true
    }

    /// Puts a body on a wall with unit `normal` (out of the wall); it stays where it is until
    /// [`Self::set_climb_velocity`] moves it. `false` if `body` is not a character body or is already moving.
    pub fn start_climb(&mut self, body: Entity, normal: Vec3) -> bool {
        let Ok((_, mut velocity, _, _, _, _, mut motion, _)) = self.bodies.get_mut(body) else { return false };
        if !normal.is_normalized() || motion.mantling || motion.climbing || motion.held {
            return false;
        }
        motion.climbing = true;
        *velocity = Velocity::zero();
        self.commands.entity(body).insert((
            super::climb::ClimbMotion { normal, velocity: Vec2::ZERO, wall_lost: false },
            TnuaToggle::Disabled,
        ));
        true
    }

    /// The wanted speed on the wall (x = right, y = up, m/s); `false` if the body is not climbing.
    pub fn set_climb_velocity(&mut self, body: Entity, velocity: Vec2) -> bool {
        let Ok(mut climb) = self.climbs.get_mut(body) else { return false };
        let velocity = if velocity.is_finite() { velocity } else { Vec2::ZERO };
        if climb.velocity != velocity {
            climb.velocity = velocity;
        }
        true
    }

    /// The climb state of a body (`None` when it is not on a wall).
    pub fn climb(&self, body: Entity) -> Option<&super::climb::ClimbMotion> {
        self.climbs.get(body).ok()
    }

    /// Takes a body off its wall and hands it back to the controller moving at `velocity` (a jump off, or zero).
    /// A fall from here is measured from here. `false` if the body is not climbing.
    pub fn stop_climb(&mut self, body: Entity, velocity: Vec3) -> bool {
        let Ok((transform, mut body_velocity, _, _, _, _, mut motion, _)) = self.bodies.get_mut(body) else {
            return false;
        };
        if !motion.climbing {
            return false;
        }
        motion.climbing = false;
        motion.airborne = false;
        motion.air_top_y = transform.translation.y;
        body_velocity.linear = if velocity.is_finite() { velocity } else { Vec3::ZERO };
        self.commands
            .entity(body)
            .remove::<super::climb::ClimbMotion>()
            .insert((TnuaToggle::Enabled, GravityScale(1.0)));
        true
    }

    /// A fall (for the landing tier) starts from here: sliding down a slope is not a fall.
    pub fn reset_fall(&mut self, body: Entity) {
        if let Ok((transform, _, _, _, _, _, mut motion, _)) = self.bodies.get_mut(body) {
            motion.air_top_y = transform.translation.y;
        }
    }

    /// The body's centre (`None` for other entities); its feet are [`Self::float_height`] below.
    pub fn centre(&self, body: Entity) -> Option<Vec3> {
        self.bodies.get(body).ok().map(|(transform, ..)| transform.translation)
    }

    /// What a character body reports (`None` for other entities).
    pub fn motion(&self, body: Entity) -> Option<&CharacterMotion> {
        self.bodies.get(body).ok().map(|(_, _, _, _, _, _, motion, _)| motion)
    }

    /// Float height (body centre above the feet when standing).
    pub fn float_height(&self) -> f32 {
        self.tuning.body.float_height_m()
    }
}

/// Schedules the controller (Tnua plugins and Rapier are added by `PhysicsPlugin`).
pub fn plugin(app: &mut App) {
    app.configure_sets(FixedUpdate, CharacterSet::Prepare.before(TnuaPipelineSystems::Sensors))
        .configure_sets(FixedUpdate, CharacterSet::Feed.in_set(TnuaUserControlsSystems))
        .configure_sets(FixedUpdate, CharacterSet::Track.after(PhysicsSet::Writeback))
        .add_systems(
            FixedUpdate,
            (
                refresh_body_globals,
                settle_bodies,
                super::traversal::drive_mantles,
                super::climb::drive_climbs,
                cap_fall_speed,
            )
                .chain()
                .in_set(CharacterSet::Prepare),
        )
        .add_systems(FixedUpdate, feed_controllers.in_set(CharacterSet::Feed))
        .add_systems(FixedUpdate, (cap_fall_speed, track_bodies).chain().in_set(CharacterSet::Track));
}
