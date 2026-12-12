//! Slides (`Design/Research/04_traversal_and_climbing.md` s3.5): ground steeper than the walkable angle
//! (`walk.max_slope_deg`, where Tnua starts to slip) for `slide.enter_s` starts a slide; flatter than
//! `slide.exit_deg` (or no ground) for `slide.exit_s` ends it. While sliding the movement rule commands the slide
//! velocity (downhill toward `slide.max_mps`, the stick steers sideways), blocks jumps (the 60 % slide jump is
//! planned) and reports `MovementMode::Slide`; a slide is not a fall (the landing at its end is measured from
//! there). Climbs and mantles end a slide. Runs in `GameSet::Logic` before the movement rule.

use bevy::prelude::*;

use crate::events::messages::traversal::{SlideFinished, SlideStarted};
use crate::logic::player::components::{Player, PlayerBody};
use crate::sdk::physics::climb::wall_deg;
use crate::sdk::physics::{CharacterBodies, ControllerTuning, GroundProbe};

/// The player is sliding on ground with this unit normal.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Sliding {
    pub normal: Vec3,
}

/// How long the ground has been too steep (not sliding) or flat enough (sliding).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct SlideTimer {
    pub seconds: f32,
}

/// What one step of the slide rule decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlideStep {
    Start,
    Finish,
    Keep,
}

/// Pure: the hysteresis. `slope_deg` = the ground under the body (`None`: no ground in reach).
pub fn slide_step(
    timer: &mut SlideTimer,
    sliding: bool,
    slope_deg: Option<f32>,
    dt: f32,
    tuning: &ControllerTuning,
) -> SlideStep {
    let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
    let s = &tuning.slide;
    let counting = if sliding {
        slope_deg.is_none_or(|deg| deg < s.exit_deg)
    } else {
        slope_deg.is_some_and(|deg| deg > tuning.walk.max_slope_deg)
    };
    timer.seconds = if counting { timer.seconds + dt } else { 0.0 };
    let (limit, step) = if sliding { (s.exit_s, SlideStep::Finish) } else { (s.enter_s, SlideStep::Start) };
    if counting && timer.seconds >= limit {
        timer.seconds = 0.0;
        step
    } else {
        SlideStep::Keep
    }
}

/// Pure: the commanded planar velocity on ground with unit `normal`: downhill at `slide.max_mps`, plus the walk
/// `direction` (flat, length <= 1) across the slope, at most `slide.steer_mps`.
pub fn slide_velocity(normal: Vec3, direction: Vec3, tuning: &ControllerTuning) -> Vec3 {
    let Some(downhill) = normal.with_y(0.0).try_normalize() else { return Vec3::ZERO };
    let across = Vec3::Y.cross(downhill);
    let steer = if direction.is_finite() { direction.dot(across).clamp(-1.0, 1.0) } else { 0.0 };
    downhill * tuning.slide.max_mps + across * steer * tuning.slide.steer_mps
}

/// `GameSet::Logic`, before movement.
pub fn update_slides(
    time: Res<Time>,
    tuning: Res<ControllerTuning>,
    ground: GroundProbe,
    mut commands: Commands,
    mut players: Query<(Entity, &PlayerBody, Option<&mut Sliding>, Option<&mut SlideTimer>), With<Player>>,
    mut bodies: CharacterBodies,
    mut started: MessageWriter<SlideStarted>,
    mut finished: MessageWriter<SlideFinished>,
) {
    for (player, body, sliding, timer) in &mut players {
        let Some(mut timer) = timer else {
            commands.entity(player).insert(SlideTimer::default());
            continue;
        };
        let (Some(motion), Some(centre)) = (bodies.motion(body.0).copied(), bodies.centre(body.0)) else { continue };
        if motion.climbing || motion.mantling || motion.held {
            timer.seconds = 0.0;
            if sliding.is_some() {
                commands.entity(player).remove::<Sliding>();
                finished.write(SlideFinished { player });
            }
            continue;
        }
        let hit = ground.down(centre, tuning.slide.ground_probe_m);
        let slope = hit.map(|hit| wall_deg(hit.normal));
        match slide_step(&mut timer, sliding.is_some(), slope, time.delta_secs(), &tuning) {
            SlideStep::Start => {
                if let (Some(hit), Some(deg)) = (hit, slope) {
                    commands.entity(player).insert(Sliding { normal: hit.normal });
                    started.write(SlideStarted { player, slope_deg: deg });
                }
            }
            SlideStep::Finish => {
                commands.entity(player).remove::<Sliding>();
                finished.write(SlideFinished { player });
            }
            SlideStep::Keep => {}
        }
        if let Some(mut sliding) = sliding {
            if let Some(hit) = hit.filter(|_| slope.is_some_and(|deg| deg >= tuning.slide.exit_deg)) {
                sliding.normal = hit.normal;
            }
            bodies.reset_fall(body.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_and_exit_with_hysteresis_at_any_frame_rate() {
        let t = ControllerTuning::fallback();
        for fps in [30.0_f32, 60.0, 144.0] {
            let dt = 1.0 / fps;
            let mut timer = SlideTimer::default();
            // 50 deg: starts after 0.1 s (one frame of slack).
            let mut frames = 0;
            while slide_step(&mut timer, false, Some(50.0), dt, &t) != SlideStep::Start {
                frames += 1;
                assert!(frames < 100, "never started");
            }
            let started = crate::utils::math::cast::u32_to_f32(frames + 1) * dt;
            assert!((started - t.slide.enter_s).abs() <= dt + 1e-4, "{fps} fps: {started}");
            // 42 deg (between exit and enter): keeps sliding.
            for _ in 0..crate::utils::math::cast::f32_to_u32_saturating(fps) {
                assert_eq!(slide_step(&mut timer, true, Some(42.0), dt, &t), SlideStep::Keep);
            }
            // Flat, or no ground: ends after 0.15 s.
            let mut frames = 0;
            while slide_step(&mut timer, true, if frames % 2 == 0 { Some(10.0) } else { None }, dt, &t)
                != SlideStep::Finish
            {
                frames += 1;
                assert!(frames < 100, "never finished");
            }
            let ended = crate::utils::math::cast::u32_to_f32(frames + 1) * dt;
            assert!((ended - t.slide.exit_s).abs() <= dt + 1e-4, "{fps} fps: {ended}");
        }
        // 44 deg (walkable): never starts.
        let mut timer = SlideTimer::default();
        for _ in 0..100 {
            assert_eq!(slide_step(&mut timer, false, Some(44.0), 1.0 / 60.0, &t), SlideStep::Keep);
        }
    }

    #[test]
    fn the_slide_goes_downhill_and_steers_sideways() {
        let t = ControllerTuning::fallback();
        // A slope falling toward +Z (normal leans to +Z).
        let normal = Vec3::new(0.0, 50f32.to_radians().cos(), 50f32.to_radians().sin());
        let straight = slide_velocity(normal, Vec3::ZERO, &t);
        assert!((straight - Vec3::Z * t.slide.max_mps).length() < 1e-4, "{straight}");
        let steered = slide_velocity(normal, Vec3::X, &t);
        assert!((steered.x.abs() - t.slide.steer_mps).abs() < 1e-4, "{steered}");
        crate::utils::testing::assert_exact_eq!(slide_velocity(Vec3::Y, Vec3::X, &t), Vec3::ZERO);
    }
}
