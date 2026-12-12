//! Climbing and stamina (`Design/Research/04_traversal_and_climbing.md` s2.2, s3.3, s4.2, s4.3):
//!
//! - grab: a climbable wall in front (`sdk::physics::climb::find_climb_surface`: tagged `Rock` / `Ladder`, or
//!   untagged and steeper than `climb.untagged_min_deg`), stamina >= `stamina.start_min`, not just let go
//!   (`climb.regrab_s`); on the ground after walking into it for `climb.enter_hold_s`, in the air at once while
//!   falling slower than `climb.max_catch_fall_mps`;
//! - on the wall the stick moves the body (forward = up, right = right; `climb.up_mps` / `down_mps` / `side_mps`)
//!   and the body faces the wall;
//! - leave: hands over a walkable top while climbing up -> a `ClimbOver` mantle (`TopOut`); climbing down onto
//!   walkable ground (`Ground`); Crouch (`LetGo`); Jump (`JumpOff`: backward, `jump_off_height_scale` of the
//!   jump height); out of stamina -> slip down for `climb.slip_s`, then fall (`Exhausted`); the wall ends with no
//!   top (`SurfaceLost`);
//! - stamina: `climb_per_s` moving / `hold_per_s` holding on the wall, regeneration on walkable ground
//!   (`stamina.rs`).
//!
//! Facts `ClimbStarted`, `ClimbFinished { reason }`, `StaminaDepleted`, `StaminaRecovered` (+ `MantleStarted`
//! for the climb-over). The body is moved by `sdk::physics::climb`. Runs in `GameSet::Logic` after the mantle
//! rule and before the slide and movement rules.

use bevy::prelude::*;

use super::stamina::{Stamina, StaminaChange, step_stamina};
use super::traversal::{JumpLatch, Mantling};
use crate::events::messages::traversal::{
    ClimbEndReason, ClimbFinished, ClimbStarted, MantleKind, MantleStarted, StaminaDepleted, StaminaRecovered,
};
use crate::logic::player::components::{MoveBasis, MoveIntent, Player, PlayerBody, WantsCrouch, WantsJump};
use crate::logic::player::movement::world_move_direction;
use crate::sdk::physics::climb::{ClimbMotion, find_climb_surface};
use crate::sdk::physics::controller::CharacterBody;
use crate::sdk::physics::traversal::{TraversalProbe, find_ledge};
use crate::sdk::physics::{CharacterBodies, CharacterMotion, ControllerTuning};

/// Stick share (0..1) that counts as pushing up / down / into a wall.
const STICK_PUSH: f32 = 0.3;

/// A player's climb timers.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
#[expect(clippy::struct_field_names, reason = "every field is a time in seconds; the _s suffix is the unit")]
pub struct Climber {
    /// Seconds spent walking into a climbable wall.
    pub hold_s: f32,
    /// Seconds before a new grab is allowed.
    pub regrab_s: f32,
    /// Seconds of the exhaustion slip left.
    pub slip_s: Option<f32>,
}

/// Pure: the speed on the wall (x = right, y = up) for a stick `intent` (x = right, y = forward = up).
pub fn climb_velocity(intent: Vec2, tuning: &ControllerTuning) -> Vec2 {
    let c = &tuning.climb;
    let stick = if intent.is_finite() { intent.clamp_length_max(1.0) } else { Vec2::ZERO };
    let up = if stick.y >= 0.0 { stick.y * c.up_mps } else { stick.y * c.down_mps };
    Vec2::new(stick.x * c.side_mps, up)
}

/// Pure: the body's velocity when jumping off a wall with unit `normal`.
pub fn jump_off_velocity(normal: Vec3, tuning: &ControllerTuning) -> Vec3 {
    let out = normal.with_y(0.0).normalize_or_zero();
    let height = tuning.jump.height_m * tuning.climb.jump_off_height_scale;
    let up = (2.0 * tuning.physics.gravity_mps2 * height).max(0.0).sqrt();
    out * tuning.climb.jump_off_out_mps + Vec3::Y * up
}

/// Pure: the stamina drain per second for what the body does.
pub fn drain_per_s(motion: &CharacterMotion, climb: Option<&ClimbMotion>, tuning: &ControllerTuning) -> f32 {
    match climb.filter(|_| motion.climbing) {
        Some(climb) if climb.velocity.length() > 0.05 => tuning.stamina.climb_per_s,
        Some(_) => tuning.stamina.hold_per_s,
        None => 0.0,
    }
}

/// The facts the climb rule may send.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ClimbFacts<'w> {
    started: MessageWriter<'w, ClimbStarted>,
    finished: MessageWriter<'w, ClimbFinished>,
    mantled: MessageWriter<'w, MantleStarted>,
    depleted: MessageWriter<'w, StaminaDepleted>,
    recovered: MessageWriter<'w, StaminaRecovered>,
}

type ClimberQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        (&'static MoveIntent, &'static MoveBasis, &'static mut WantsJump, &'static WantsCrouch),
        &'static PlayerBody,
        Option<&'static mut Climber>,
        Option<&'static mut Stamina>,
        Has<Mantling>,
        &'static mut Transform,
    ),
    // Disjoint from the bodies' transforms (`CharacterBodies`).
    (With<Player>, Without<CharacterBody>),
>;

/// `GameSet::Logic`, after the mantle rule, before movement.
pub fn update_climbing(
    time: Res<Time>,
    tuning: Res<ControllerTuning>,
    probe: TraversalProbe,
    mut commands: Commands,
    mut players: ClimberQuery,
    mut bodies: CharacterBodies,
    mut facts: ClimbFacts,
) {
    let dt = time.delta_secs();
    for (player, (intent, basis, mut jump, crouch), body, climber, stamina, mantling, mut transform) in &mut players {
        let (Some(mut climber), Some(mut stamina)) = (climber, stamina) else {
            commands.entity(player).insert((Climber::default(), Stamina::full(&tuning.stamina)));
            continue;
        };
        let (Some(motion), Some(centre)) = (bodies.motion(body.0).copied(), bodies.centre(body.0)) else { continue };
        let climb = bodies.climb(body.0).copied();
        let on_ground = motion.grounded && !motion.airborne && !motion.climbing && !motion.mantling && !motion.held;
        let drain = drain_per_s(&motion, climb.as_ref(), &tuning);
        match step_stamina(&mut stamina, drain, on_ground, dt, &tuning.stamina) {
            Some(StaminaChange::Depleted) => {
                facts.depleted.write(StaminaDepleted { player });
            }
            Some(StaminaChange::Recovered) => {
                facts.recovered.write(StaminaRecovered { player });
            }
            None => {}
        }
        climber.regrab_s = (climber.regrab_s - dt).max(0.0);
        let feet = centre - Vec3::Y * bodies.float_height();
        if mantling || motion.held || basis.locked {
            climber.hold_s = 0.0;
            continue;
        }
        let ctx = Ctx { player, body: body.0, feet, dt, tuning: &tuning, probe: &probe };
        if let (true, Some(climb)) = (motion.climbing, climb) {
            // Face the wall.
            let facing = (-climb.normal).with_y(0.0).normalize_or(Vec3::NEG_Z);
            let yaw = (-facing.x).atan2(-facing.z);
            if (transform.rotation.angle_between(Quat::from_rotation_y(yaw))).abs() > 1e-4 {
                transform.rotation = Quat::from_rotation_y(yaw);
            }
            let input = ClimbInput {
                intent: intent.0,
                jump: jump.pressed,
                crouch: crouch.0,
                out_of_stamina: stamina.value <= 0.0,
            };
            if let Some(reason) = on_wall(&ctx, &climb, input, &mut climber, &mut bodies, &mut facts) {
                if reason == ClimbEndReason::JumpOff {
                    jump.pressed = false;
                    commands.entity(player).insert(JumpLatch);
                }
                if matches!(reason, ClimbEndReason::TopOut) {
                    commands.entity(player).insert(Mantling(MantleKind::ClimbOver));
                }
                if matches!(reason, ClimbEndReason::LetGo | ClimbEndReason::JumpOff | ClimbEndReason::Exhausted) {
                    climber.regrab_s = tuning.climb.regrab_s;
                }
                climber.slip_s = None;
                facts.finished.write(ClimbFinished { player, reason });
            }
            continue;
        }
        // Not on a wall: may grab one.
        let direction = world_move_direction(intent.0, basis.yaw);
        let ready = climber.regrab_s <= 0.0 && stamina.value >= tuning.stamina.start_min;
        let into = |normal: Vec3| normal.with_y(0.0).normalize_or_zero().dot(direction.normalize_or_zero()) < -0.7;
        let surface = (ready && direction.length() > STICK_PUSH)
            .then(|| find_climb_surface(&probe, feet, direction, &tuning))
            .flatten()
            .filter(|surface| surface.climbable && into(surface.normal));
        let Some(surface) = surface else {
            climber.hold_s = 0.0;
            continue;
        };
        let grab = if on_ground {
            climber.hold_s += dt;
            climber.hold_s >= tuning.climb.enter_hold_s
        } else {
            motion.velocity.y > -tuning.climb.max_catch_fall_mps
        };
        if grab && bodies.start_climb(body.0, surface.normal) {
            climber.hold_s = 0.0;
            climber.slip_s = None;
            facts.started.write(ClimbStarted { player, surface: surface.kind, wall_deg: surface.wall_deg });
        }
    }
}

/// What the rule needs about the player this frame.
struct Ctx<'a, 'w, 's> {
    player: Entity,
    body: Entity,
    feet: Vec3,
    dt: f32,
    tuning: &'a ControllerTuning,
    probe: &'a TraversalProbe<'w, 's>,
}

/// The player's buttons and pool, on a wall.
#[derive(Debug, Clone, Copy)]
struct ClimbInput {
    intent: Vec2,
    jump: bool,
    crouch: bool,
    out_of_stamina: bool,
}

/// One frame on a wall: moves the body, or ends the climb (and says why).
fn on_wall(
    ctx: &Ctx<'_, '_, '_>,
    climb: &ClimbMotion,
    input: ClimbInput,
    climber: &mut Climber,
    bodies: &mut CharacterBodies<'_, '_>,
    facts: &mut ClimbFacts<'_>,
) -> Option<ClimbEndReason> {
    let (t, body) = (ctx.tuning, ctx.body);
    // Exhausted: slip down, then fall.
    if let Some(left) = climber.slip_s {
        let left = left - ctx.dt;
        climber.slip_s = Some(left);
        bodies.set_climb_velocity(body, Vec2::new(0.0, -t.climb.down_mps));
        return (left <= 0.0 && bodies.stop_climb(body, Vec3::ZERO)).then_some(ClimbEndReason::Exhausted);
    }
    if input.out_of_stamina {
        climber.slip_s = Some(t.climb.slip_s);
        bodies.set_climb_velocity(body, Vec2::new(0.0, -t.climb.down_mps));
        return None;
    }
    if input.crouch {
        return bodies.stop_climb(body, Vec3::ZERO).then_some(ClimbEndReason::LetGo);
    }
    if input.jump {
        return bodies.stop_climb(body, jump_off_velocity(climb.normal, t)).then_some(ClimbEndReason::JumpOff);
    }
    let into_wall = (-climb.normal).with_y(0.0).normalize_or(Vec3::NEG_Z);
    // Hands over a walkable top while climbing up (or the wall ran out under the hands).
    if (input.intent.y > STICK_PUSH || climb.wall_lost)
        && let Some(ledge) = find_ledge(ctx.probe, ctx.feet, into_wall, t)
    {
        if !bodies.stop_climb(body, Vec3::ZERO) {
            return None;
        }
        if !bodies.start_mantle(body, ledge.stand, t.climb.top_out_s) {
            return Some(ClimbEndReason::SurfaceLost);
        }
        let kind = MantleKind::ClimbOver;
        facts.mantled.write(MantleStarted { player: ctx.player, kind, height_m: ledge.height });
        return Some(ClimbEndReason::TopOut);
    }
    if climb.wall_lost {
        return bodies.stop_climb(body, Vec3::ZERO).then_some(ClimbEndReason::SurfaceLost);
    }
    // Climbing down onto walkable ground.
    if input.intent.y < -STICK_PUSH {
        let start = ctx.feet + Vec3::Y * 0.3;
        let walkable = t.walk.max_slope_deg.to_radians().cos();
        let ground = ctx
            .probe
            .sweep_sphere(start, Vec3::NEG_Y, 0.3 + t.climb.ground_exit_m, t.climb.probe_radius_m)
            .filter(|hit| hit.distance > 0.0 && hit.normal.y >= walkable);
        if ground.is_some() && bodies.stop_climb(body, Vec3::ZERO) {
            return Some(ClimbEndReason::Ground);
        }
    }
    bodies.set_climb_velocity(body, climb_velocity(input.intent, t));
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stick_to_wall_speeds() {
        let t = ControllerTuning::fallback();
        assert_eq!(climb_velocity(Vec2::Y, &t), Vec2::new(0.0, t.climb.up_mps));
        assert_eq!(climb_velocity(Vec2::NEG_Y, &t), Vec2::new(0.0, -t.climb.down_mps));
        assert_eq!(climb_velocity(Vec2::X, &t), Vec2::new(t.climb.side_mps, 0.0));
        assert!(climb_velocity(Vec2::ONE * 5.0, &t).length() <= t.climb.side_mps.max(t.climb.up_mps) + 1e-5);
        assert_eq!(climb_velocity(Vec2::NAN, &t), Vec2::ZERO);
    }

    #[test]
    fn jumping_off_goes_back_and_up_to_sixty_percent_of_the_jump() {
        let t = ControllerTuning::fallback();
        let v = jump_off_velocity(Vec3::Z, &t);
        assert!((v.z - t.climb.jump_off_out_mps).abs() < 1e-5, "{v}");
        let apex = v.y * v.y / (2.0 * t.physics.gravity_mps2);
        assert!((apex - 0.6 * t.jump.height_m).abs() < 1e-4, "{apex}");
    }

    #[test]
    fn drain_follows_what_the_body_does() {
        let t = ControllerTuning::fallback();
        let climbing = CharacterMotion { climbing: true, ..default() };
        let moving = ClimbMotion { normal: Vec3::Z, velocity: Vec2::new(0.0, 0.8), wall_lost: false };
        let still = ClimbMotion { velocity: Vec2::ZERO, ..moving };
        crate::utils::testing::assert_exact_eq!(drain_per_s(&climbing, Some(&moving), &t), t.stamina.climb_per_s);
        crate::utils::testing::assert_exact_eq!(drain_per_s(&climbing, Some(&still), &t), t.stamina.hold_per_s);
        crate::utils::testing::assert_exact_eq!(drain_per_s(&CharacterMotion::default(), None, &t), 0.0);
    }
}
