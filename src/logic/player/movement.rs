//! The movement rule: walk intents (relative to the camera, `MoveBasis`; mixed facing in
//! `logic/camera/facing.rs` turns the body first) become the character controller's command
//! (`sdk::physics::CharacterCommand`: planar velocity, jump, crouch). The controller (bevy-tnua over Rapier,
//! fixed steps) does gravity, slopes, steps and collisions; this rule reads its result back: the movement
//! mode, `PlayerVelocity`, and the `PlayerJumped` / `PlayerLanded` facts (from the controller's counters, so
//! frames with zero or several physics steps report every jump and landing exactly once).
//!
//! Gaits: walk (walk toggle, or the stick tilted less than `walk.walk_stick_tilt`), run (default), sprint,
//! crouch. The commanded velocity is *shaped* ([`shape_velocity`]): it changes from the body's actual planar
//! velocity by at most the gait's acceleration / deceleration along it and `shaping.turn_accel_mps2` across it
//! (`controller.ron` `shaping`, from `Design/Research/01_human_locomotion.md` s12.4), so starts, stops and turns
//! take the time a heavy body needs while the controller itself tracks the command tightly.
//!
//! A player without a physics body (headless rigs and tests) walks kinematically on its transform at the
//! same speeds and with the same shaping, with no gravity or collision.

use bevy::prelude::*;

use crate::events::messages::player::{LandingTier, MovementMode, MovementModeChanged, PlayerJumped, PlayerLanded};
use crate::logic::player::components::{
    CurrentMovementMode, MoveBasis, MoveIntent, Player, PlayerBody, PlayerVelocity, ReportedMotion, WantsCrouch,
    WantsJump, WantsSprint, WantsWalk,
};
use crate::sdk::physics::{CharacterCommand, CharacterMotion, ControllerTuning};
use crate::sdk::terrain::TerrainQuery;

/// The smoothed terrain normal at `feet` (up when there is no terrain there): 3 x 3 samples `spacing` apart.
fn ground_normal(terrain: &TerrainQuery, feet: Vec3, spacing: f32) -> Vec3 {
    let mut sum = Vec3::ZERO;
    for dx in [-1.0, 0.0, 1.0] {
        for dz in [-1.0, 0.0, 1.0] {
            let at = feet.xz() + Vec2::new(dx, dz) * spacing;
            sum += terrain.normal_at(at).unwrap_or(Vec3::Y);
        }
    }
    sum.normalize_or(Vec3::Y)
}

type MoverQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        (
            &'static MoveIntent,
            &'static WantsSprint,
            &'static mut WantsJump,
            &'static WantsCrouch,
            &'static MoveBasis,
            &'static WantsWalk,
            Has<super::traversal::JumpLatch>,
            Option<&'static super::slide::Sliding>,
        ),
        Option<&'static PlayerBody>,
        &'static mut Transform,
        &'static mut CurrentMovementMode,
        &'static mut PlayerVelocity,
        &'static mut ReportedMotion,
    ),
    With<Player>,
>;

/// The facts the movement rule may send.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct MovementFacts<'w> {
    modes: MessageWriter<'w, MovementModeChanged>,
    jumped: MessageWriter<'w, PlayerJumped>,
    landed: MessageWriter<'w, PlayerLanded>,
}

/// Pure: the world walk direction (flat, length <= 1) of an intent (x = right, y = forward) relative to
/// a camera with `basis_yaw` (0 = looking north, -Z).
pub fn world_move_direction(intent: Vec2, basis_yaw: f32) -> Vec3 {
    let input = if intent.is_finite() { intent.clamp_length_max(1.0) } else { Vec2::ZERO };
    let rotation = Quat::from_rotation_y(if basis_yaw.is_finite() { basis_yaw } else { 0.0 });
    rotation * Vec3::new(input.x, 0.0, -input.y)
}

/// A ground gait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gait {
    Walk,
    Run,
    Sprint,
    Crouch,
}

/// Pure: the gait for the held buttons and the stick tilt (0..1). Crouching wins, then sprinting; walking
/// is the toggle or a stick tilted less than `walk_stick_tilt`.
pub fn gait(tuning: &ControllerTuning, sprint: bool, crouch: bool, walk_toggle: bool, tilt: f32) -> Gait {
    match (crouch, sprint) {
        (true, _) => Gait::Crouch,
        (false, true) => Gait::Sprint,
        (false, false) if walk_toggle || tilt < tuning.walk.walk_stick_tilt => Gait::Walk,
        (false, false) => Gait::Run,
    }
}

/// Pure: the speed (m/s) at full stick for a gait.
pub fn target_speed(tuning: &ControllerTuning, gait: Gait) -> f32 {
    match gait {
        Gait::Walk => tuning.walk.walk_speed_mps,
        Gait::Run => tuning.walk.run_speed_mps,
        Gait::Sprint => tuning.walk.sprint_speed_mps,
        Gait::Crouch => tuning.walk.crouch_speed_mps,
    }
}

/// Pure: the wanted planar velocity for a world direction whose length is the stick tilt (0..1): a tilt below
/// the walk threshold walks at the tilt's share of it (a gentle push creeps), otherwise the gait's speed x tilt.
pub fn wanted_velocity(tuning: &ControllerTuning, gait: Gait, direction: Vec3, walk_toggle: bool) -> Vec3 {
    let tilt = direction.length();
    if tilt <= f32::EPSILON || !tilt.is_finite() {
        return Vec3::ZERO;
    }
    let speed = match gait {
        Gait::Walk if !walk_toggle => tuning.walk.walk_speed_mps * (tilt / tuning.walk.walk_stick_tilt).min(1.0),
        other => target_speed(tuning, other) * tilt,
    };
    direction / tilt * speed
}

/// Pure: the next commanded planar velocity from the current one toward `wanted` in `dt` seconds (see the
/// module doc): along the current velocity at most the acceleration of the wanted gait (speeding up) or the
/// deceleration of the current speed's gait (slowing down), across it at most the turn acceleration.
pub fn shape_velocity(current: Vec3, wanted: Vec3, tuning: &ControllerTuning, dt: f32) -> Vec3 {
    let (current, wanted) = (current.with_y(0.0), wanted.with_y(0.0));
    if !(current.is_finite() && wanted.is_finite() && dt.is_finite() && dt > 0.0) {
        return if wanted.is_finite() { wanted } else { Vec3::ZERO };
    }
    let (walk, shaping) = (&tuning.walk, &tuning.shaping);
    let wanted_speed = wanted.length();
    let accel = if wanted_speed <= walk.walk_speed_mps + 1e-3 {
        shaping.walk_accel_mps2
    } else if wanted_speed <= walk.run_speed_mps + 1e-3 {
        shaping.run_accel_mps2
    } else {
        shaping.sprint_accel_mps2
    };
    let speed = current.length();
    let decel = if speed > walk.run_speed_mps + 1e-3 {
        shaping.sprint_decel_mps2
    } else if speed > walk.walk_speed_mps + 1e-3 {
        shaping.run_decel_mps2
    } else {
        shaping.walk_decel_mps2
    };
    // Near rest the heading is free: straight toward the wanted velocity (a standing body turns on the spot).
    let Some(along) = current.try_normalize().filter(|_| speed > shaping.free_heading_mps) else {
        let rate = if wanted_speed > speed { accel } else { decel };
        return current + (wanted - current).clamp_length_max(rate * dt);
    };
    let wanted_along = wanted.dot(along);
    let change = wanted_along - speed;
    let rate = if change > 0.0 { accel } else { decel };
    let new_along = speed + change.clamp(-rate * dt, rate * dt);
    let across = (wanted - along * wanted_along).clamp_length_max(shaping.turn_accel_mps2 * dt);
    along * new_along + across
}

/// Pure: where this frame's shaping starts: the last command (the body only changes on fixed steps, so
/// shaping from it would make the acceleration depend on the frame rate, `review_phase3` R3-2), unless the body's
/// real velocity is more than `resync_mps` away from it (a wall, a landing, a push): then the real velocity.
pub fn shaping_base(previous: Vec3, actual: Vec3, tuning: &ControllerTuning) -> Vec3 {
    let (previous, actual) = (previous.with_y(0.0), actual.with_y(0.0));
    if previous.is_finite() && previous.distance(actual) <= tuning.shaping.resync_mps { previous } else { actual }
}

/// Pure: the uphill angle (degrees; negative downhill) of walking along `direction` on ground with `normal`.
pub fn uphill_deg(normal: Vec3, direction: Vec3) -> f32 {
    let d = direction.with_y(0.0).normalize_or_zero();
    if d == Vec3::ZERO || !(normal.is_finite() && normal.y > 1e-3) {
        return 0.0;
    }
    (-(normal.x * d.x + normal.z * d.z) / normal.y).atan().to_degrees()
}

/// Pure: the speed factor and whether sprinting is allowed, walking `uphill` degrees up (s3.5 of the traversal
/// research). Downhill and flat: 1.
pub fn slope_factor(uphill: f32, tuning: &ControllerTuning) -> (f32, bool) {
    let s = &tuning.slope;
    let factor = if uphill.is_nan() || uphill <= s.full_deg {
        1.0
    } else if uphill < s.slow_deg {
        1.0 + (s.slow_factor - 1.0) * (uphill - s.full_deg) / (s.slow_deg - s.full_deg)
    } else {
        s.scramble_factor
    };
    (factor, uphill.is_nan() || uphill <= s.no_sprint_deg)
}

/// Pure: the coyote time at a planar speed: `min(coyote_time_s, coyote_distance_m / speed)` (doc 06 s2.3).
pub fn coyote_s(speed: f32, tuning: &ControllerTuning) -> f32 {
    let walk = &tuning.walk;
    if speed.is_finite() && speed > 0.0 {
        walk.coyote_time_s.min(walk.coyote_distance_m / speed)
    } else {
        walk.coyote_time_s
    }
}

/// Drop heights (m) where each landing tier starts (traversal research s3.4).
const LANDING_TIERS_M: [(f32, LandingTier); 5] = [
    (1.3, LandingTier::Medium),
    (2.5, LandingTier::Heavy),
    (4.5, LandingTier::Hard),
    (8.0, LandingTier::Damaging),
    (20.0, LandingTier::Critical),
];

/// Pure: a landing's tier from its drop height.
pub fn landing_tier(drop_m: f32) -> LandingTier {
    LANDING_TIERS_M.iter().rev().find(|(from, _)| drop_m >= *from).map_or(LandingTier::Light, |(_, tier)| *tier)
}

/// Pure: the movement mode from what the controller reports and the gait asked for.
pub fn movement_mode(airborne: bool, crouching: bool, moving: bool, gait: Gait) -> MovementMode {
    match (airborne, crouching, moving, gait) {
        (true, ..) => MovementMode::Air,
        (false, true, ..) => MovementMode::Crouch,
        (false, false, false, _) => MovementMode::Idle,
        (false, false, true, Gait::Sprint) => MovementMode::Sprint,
        (false, false, true, Gait::Walk) => MovementMode::Walk,
        (false, false, true, Gait::Run | Gait::Crouch) => MovementMode::Run,
    }
}

/// `GameSet::Logic`, `PlayerMovementSet` (after facing).
pub(super) fn drive_movement(
    time: Res<Time>,
    tuning: Res<ControllerTuning>,
    mut players: MoverQuery,
    mut bodies: Query<(&mut CharacterCommand, &CharacterMotion)>,
    mut facts: MovementFacts,
    terrain: TerrainQuery,
) {
    let dt = time.delta_secs();
    for (
        player,
        (intent, sprint, mut jump, crouch, basis, walk, latched, sliding),
        body,
        mut transform,
        mut current,
        mut velocity,
        mut reported,
    ) in &mut players
    {
        let direction = if basis.locked { Vec3::ZERO } else { world_move_direction(intent.0, basis.yaw) };
        let (slope, sprint_allowed) = slope_factor(
            uphill_deg(ground_normal(&terrain, transform.translation, tuning.slope.sample_spacing_m), direction),
            &tuning,
        );
        let gait = gait(&tuning, sprint.0 && sprint_allowed, crouch.0, walk.0, direction.length());
        let wanted = wanted_velocity(&tuning, gait, direction, walk.0) * slope;
        let moving = direction != Vec3::ZERO;
        let mode = if let Some((mut command, motion)) = body.and_then(|body| bodies.get_mut(body.0).ok()) {
            // Shaped from the last command, or from what the body really does when that is far off (a wall that
            // stops it also stops the ramp); in the air the controller's air acceleration rules, and the command
            // is the plain wish.
            // On a wall the climb rule moves the body: no walk command (it would also be the air wish after a jump off).
            let commanded = if motion.climbing {
                Vec3::ZERO
            } else if let Some(sliding) = sliding {
                super::slide::slide_velocity(sliding.normal, direction, &tuning)
            } else if motion.grounded && !motion.held {
                shape_velocity(shaping_base(command.velocity, motion.velocity, &tuning), wanted, &tuning, dt)
            } else {
                wanted
            };
            let next = CharacterCommand {
                velocity: commanded,
                // A mantle's jump (still held) never jumps when the mantle ends: `JumpLatch` until released.
                jump_held: jump.held && !basis.locked && !latched,
                jump_pressed: command.jump_pressed || (jump.pressed && !basis.locked && !latched),
                // Off a ledge: Tnua's coyote time also ends once the body has covered coyote_distance_m.
                jump_blocked: latched
                    || motion.climbing
                    || sliding.is_some()
                    || (motion.grounded
                        && motion.unsupported_s > coyote_s(motion.velocity.with_y(0.0).length(), &tuning)),
                crouch: crouch.0 && !basis.locked,
                ..*command
            };
            if *command != next {
                *command = next;
            }
            velocity.set_if_neq(PlayerVelocity(motion.velocity));
            report_counts(player, motion, &mut reported, &mut facts);
            if motion.climbing {
                MovementMode::Climb
            } else if sliding.is_some() {
                MovementMode::Slide
            } else {
                movement_mode(!motion.grounded && !motion.held, motion.crouching, moving, gait)
            }
        } else {
            let shaped = shape_velocity(velocity.0, wanted, &tuning, dt);
            transform.translation += shaped * dt;
            velocity.set_if_neq(PlayerVelocity(shaped));
            movement_mode(false, false, moving, gait)
        };
        jump.pressed = false;
        if mode != current.0 {
            facts.modes.write(MovementModeChanged { player, from: current.0, to: mode });
            current.0 = mode;
        }
    }
}

/// Sends one `PlayerJumped` per new jump and one `PlayerLanded` per new landing. Several landings within one
/// frame (only possible below a few fps) all carry the last landing's impact speed.
fn report_counts(player: Entity, motion: &CharacterMotion, reported: &mut ReportedMotion, facts: &mut MovementFacts) {
    for _ in reported.jumps..motion.jumps {
        facts.jumped.write(PlayerJumped { player });
    }
    for _ in reported.landings..motion.landings {
        facts.landed.write(PlayerLanded {
            player,
            impact_speed: motion.last_landing_speed,
            drop_height_m: motion.last_drop_m,
            tier: landing_tier(motion.last_drop_m),
        });
    }
    let counts = ReportedMotion { jumps: motion.jumps, landings: motion.landings };
    if *reported != counts {
        *reported = counts;
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    #[test]
    fn intent_is_relative_to_the_camera() {
        assert!((world_move_direction(Vec2::Y, 0.0) - Vec3::NEG_Z).length() < 1e-6, "forward = north");
        assert!((world_move_direction(Vec2::X, 0.0) - Vec3::X).length() < 1e-6, "right = east");
        // Camera looking west (yaw +90): forward goes west.
        assert!((world_move_direction(Vec2::Y, FRAC_PI_2) - Vec3::NEG_X).length() < 1e-6);
        assert!((world_move_direction(Vec2::new(3.0, 4.0), 0.0).length() - 1.0).abs() < 1e-6);
        assert_eq!(world_move_direction(Vec2::splat(f32::NAN), 0.0), Vec3::ZERO);
        assert_eq!(world_move_direction(Vec2::ZERO, 1.0), Vec3::ZERO);
    }

    /// `review_phase3` R3-2: the body's velocity only changes on 60 Hz fixed steps; frames at 30, 60, 144 and
    /// 240 Hz must all reach 4 m/s from rest in the same 0.18 s.
    #[test]
    fn shaping_does_not_depend_on_the_frame_rate() {
        let t = ControllerTuning::fallback();
        let wanted = Vec3::NEG_Z * 4.0;
        for fps in [30.0_f32, 60.0, 144.0, 240.0] {
            let (frame, step) = (1.0 / fps, 1.0 / 60.0);
            let (mut command, mut body, mut time, mut next_step) = (Vec3::ZERO, Vec3::ZERO, 0.0_f32, step);
            while body.length() < 3.999 && time < 2.0 {
                command = shape_velocity(shaping_base(command, body, &t), wanted, &t, frame);
                time += frame;
                // Fixed steps up to this frame's time: Tnua reaches the command within a step.
                while next_step <= time + 1e-6 {
                    body = command;
                    next_step += step;
                }
            }
            assert!((time - 0.18).abs() < 0.04, "{fps} fps: {time}");
        }
        // A wall stops the body: the shaping restarts from the real velocity.
        crate::utils::testing::assert_exact_eq!(shaping_base(Vec3::X * 4.0, Vec3::ZERO, &t), Vec3::ZERO);
    }

    #[test]
    fn landing_tiers_by_drop_height() {
        assert_eq!(landing_tier(1.1), LandingTier::Light, "the robot's own jump");
        assert_eq!(landing_tier(2.0), LandingTier::Medium);
        assert_eq!(landing_tier(3.0), LandingTier::Heavy);
        assert_eq!(landing_tier(6.0), LandingTier::Hard);
        assert_eq!(landing_tier(12.0), LandingTier::Damaging);
        assert_eq!(landing_tier(25.0), LandingTier::Critical);
        assert_eq!(landing_tier(f32::NAN), LandingTier::Light);
    }

    #[test]
    fn slopes_slow_the_climb() {
        let t = ControllerTuning::fallback();
        let up = |deg: f32| Quat::from_rotation_x(deg.to_radians()) * Vec3::Y;
        // Ground rising toward -Z: walking north climbs, south descends.
        assert!((uphill_deg(up(30.0), Vec3::NEG_Z) - 30.0).abs() < 1e-3);
        assert!((uphill_deg(up(30.0), Vec3::Z) + 30.0).abs() < 1e-3);
        assert!(uphill_deg(up(30.0), Vec3::X).abs() < 1e-3, "across the slope");
        assert_eq!(slope_factor(10.0, &t), (1.0, true));
        assert_eq!(slope_factor(-40.0, &t), (1.0, true), "downhill unchanged");
        let (mid, sprint) = slope_factor(31.5, &t);
        assert!((mid - 0.8).abs() < 1e-4 && !sprint, "{mid}");
        assert_eq!(slope_factor(40.0, &t), (0.4, false));
        assert_eq!(slope_factor(f32::NAN, &t), (1.0, true));
    }

    #[test]
    fn gaits_speeds_and_modes() {
        let t = ControllerTuning::fallback();
        assert_eq!(gait(&t, false, false, false, 1.0), Gait::Run, "full stick / keys: run");
        assert_eq!(gait(&t, false, false, true, 1.0), Gait::Walk, "walk toggle");
        assert_eq!(gait(&t, false, false, false, 0.3), Gait::Walk, "a gentle tilt walks");
        assert_eq!(gait(&t, true, false, true, 1.0), Gait::Sprint, "sprint beats the walk toggle");
        assert_eq!(gait(&t, true, true, false, 1.0), Gait::Crouch, "crouch wins");
        crate::utils::testing::assert_exact_eq!(target_speed(&t, Gait::Run), 4.0);
        crate::utils::testing::assert_exact_eq!(target_speed(&t, Gait::Walk), 1.5);
        crate::utils::testing::assert_exact_eq!(target_speed(&t, Gait::Sprint), 6.5);
        // A quarter tilt walks at half the walk speed; the toggle walks at the walk speed x tilt.
        assert!((wanted_velocity(&t, Gait::Walk, Vec3::X * 0.25, false).length() - 0.75).abs() < 1e-5);
        assert!((wanted_velocity(&t, Gait::Walk, Vec3::X, true).length() - 1.5).abs() < 1e-5);
        assert!((wanted_velocity(&t, Gait::Run, Vec3::NEG_Z, false) - Vec3::NEG_Z * 4.0).length() < 1e-5);
        assert_eq!(wanted_velocity(&t, Gait::Run, Vec3::ZERO, false), Vec3::ZERO);
        assert_eq!(movement_mode(true, true, true, Gait::Sprint), MovementMode::Air);
        assert_eq!(movement_mode(false, true, true, Gait::Sprint), MovementMode::Crouch);
        assert_eq!(movement_mode(false, false, false, Gait::Sprint), MovementMode::Idle);
        assert_eq!(movement_mode(false, false, true, Gait::Sprint), MovementMode::Sprint);
        assert_eq!(movement_mode(false, false, true, Gait::Run), MovementMode::Run);
        assert_eq!(movement_mode(false, false, true, Gait::Walk), MovementMode::Walk);
    }

    fn time_to(t: &ControllerTuning, from: Vec3, wanted: Vec3, done: impl Fn(Vec3) -> bool) -> (f32, Vec3) {
        let dt = 1.0 / 60.0;
        let mut v = from;
        for step in 1..=600 {
            v = shape_velocity(v, wanted, t, dt);
            if done(v) {
                return (crate::utils::math::cast::usize_to_f32(step) * dt, v);
            }
        }
        (f32::INFINITY, v)
    }

    #[test]
    fn shaping_takes_the_research_times() {
        let t = ControllerTuning::fallback();
        // Doc 06 s3: 0 -> 4.0 m/s at 22 m/s^2: 0.18 s; 0 -> 1.5: 0.07 s; 4.0 -> 6.5 at 9: 0.28 s.
        let (run, _) = time_to(&t, Vec3::ZERO, Vec3::NEG_Z * 4.0, |v| v.length() >= 3.999);
        assert!((run - 0.18).abs() < 0.03, "{run}");
        let (walk, _) = time_to(&t, Vec3::ZERO, Vec3::NEG_Z * 1.5, |v| v.length() >= 1.499);
        assert!((walk - 0.07).abs() < 0.03, "{walk}");
        let (sprint, _) = time_to(&t, Vec3::NEG_Z * 4.0, Vec3::NEG_Z * 6.5, |v| v.length() >= 6.499);
        assert!((sprint - 0.28).abs() < 0.03, "{sprint}");
        crate::utils::testing::assert_exact_eq!(coyote_s(1.5, &t), 0.12);
        assert!((coyote_s(6.5, &t) - 0.45 / 6.5).abs() < 1e-6, "0.07 s at a sprint");
        crate::utils::testing::assert_exact_eq!(coyote_s(0.0, &t), 0.12);
        // Stopping from a run at 26 m/s^2: 0.15 s.
        let (stop, _) = time_to(&t, Vec3::NEG_Z * 4.0, Vec3::ZERO, |v| v.length() <= 1e-3);
        assert!((stop - 0.154).abs() < 0.03, "{stop}");
    }

    #[test]
    fn turning_is_limited_across_the_velocity() {
        let t = ControllerTuning::fallback();
        // Running north, the stick turns east: across at most 20 m/s^2, along braking at 26 m/s^2.
        let mut v = Vec3::NEG_Z * 4.0;
        let dt = 1.0 / 60.0;
        for _ in 0..6 {
            v = shape_velocity(v, Vec3::X * 4.0, &t, dt);
        }
        // After 0.1 s: across 2 m/s, along 4 - 2.6 = 1.4 m/s: ~55 deg.
        let turned = v.angle_between(Vec3::NEG_Z).to_degrees();
        assert!((40.0..60.0).contains(&turned), "0.1 s of a 90 deg stick turn: {turned}");
        for _ in 0..24 {
            v = shape_velocity(v, Vec3::X * 4.0, &t, dt);
        }
        assert!((v - Vec3::X * 4.0).length() < 0.05, "settled on the new heading in 0.5 s: {v}");
        // Any input: finite, never faster than the wish allows plus one step.
        assert_eq!(shape_velocity(Vec3::NAN, Vec3::X, &t, dt), Vec3::X);
        assert_eq!(shape_velocity(Vec3::X, Vec3::X * 2.0, &t, 0.0), Vec3::X * 2.0);
    }
}
