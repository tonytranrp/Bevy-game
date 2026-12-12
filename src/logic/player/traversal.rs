//! Traversal rule (prototype: step-up and mantles; `Design/Research/04_traversal_and_climbing.md` s2.2, s3.2):
//!
//! - moving into an obstacle whose top is `step_min_m..step_up_max_m` above the feet steps up onto it
//!   (no button, `step_up_s`);
//! - Jump with a ledge `step_up_max_m..low_max_m` up mantles low (`low_s`), `low_max_m..high_max_m` mantles high
//!   (`high_s`) instead of jumping (the context jump: no new button);
//! - a ledge without standing room for the standing body but room for the crouched one is still taken (the
//!   body comes up crouched: the controller's crouch takes over if Crouch is held; prototype: standing).
//!
//! The probe and the motion live in `sdk::physics::traversal`; this rule decides, starts the move and reports
//! `MantleStarted` / `MantleFinished`. Runs in `GameSet::Logic` before the movement rule (it consumes the jump
//! press it turns into a mantle).

use bevy::prelude::*;

use crate::events::messages::traversal::{MantleFinished, MantleKind, MantleStarted};
use crate::logic::player::components::{MoveBasis, MoveIntent, Player, PlayerBody, PlayerView, WantsJump};
use crate::logic::player::movement::world_move_direction;
use crate::sdk::physics::traversal::{TraversalProbe, find_ledge};
use crate::sdk::physics::{CharacterBodies, ControllerTuning};

/// Pure: which move a ledge `height` m up allows (`jump`: the jump was pressed; `moving`: walking into it).
pub fn classify(height: f32, jump: bool, moving: bool, tuning: &ControllerTuning) -> Option<MantleKind> {
    let t = &tuning.traversal;
    if height.is_nan() || height <= t.step_min_m {
        None
    } else if height <= t.step_up_max_m {
        (moving || jump).then_some(MantleKind::StepUp)
    } else if height <= t.low_max_m {
        jump.then_some(MantleKind::Low)
    } else if height <= t.high_max_m {
        jump.then_some(MantleKind::High)
    } else {
        None
    }
}

/// Pure: how long a move takes.
pub fn duration(kind: MantleKind, tuning: &ControllerTuning) -> f32 {
    let t = &tuning.traversal;
    match kind {
        MantleKind::StepUp => t.step_up_s,
        MantleKind::Low => t.low_s,
        MantleKind::High => t.high_s,
        MantleKind::ClimbOver => tuning.climb.top_out_s,
    }
}

/// The move a player is in (until the body reports it finished).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Mantling(pub MantleKind);

/// The jump that started a mantle is still held: it must not jump when the mantle ends (removed on release).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct JumpLatch;

/// `GameSet::Logic`, before movement.
pub fn start_mantles(
    tuning: Res<ControllerTuning>,
    probe: TraversalProbe,
    mut commands: Commands,
    mut players: Query<
        (Entity, &PlayerView, &MoveIntent, &MoveBasis, &mut WantsJump, &PlayerBody, Option<&Mantling>, Has<JumpLatch>),
        With<Player>,
    >,
    mut bodies: CharacterBodies,
    mut started: MessageWriter<MantleStarted>,
    mut finished: MessageWriter<MantleFinished>,
) {
    for (player, view, intent, basis, mut jump, body, mantling, latched) in &mut players {
        if latched && !jump.held && mantling.is_none() {
            commands.entity(player).remove::<JumpLatch>();
        }
        let Some(motion) = bodies.motion(body.0).copied() else { continue };
        if let Some(Mantling(kind)) = mantling {
            if !motion.mantling {
                commands.entity(player).remove::<Mantling>();
                finished.write(MantleFinished { player, kind: *kind });
            }
            // Locked: a jump pressed during the move is kept (buffered) and fires on exit.
            continue;
        }
        if !motion.grounded || motion.held || motion.climbing || basis.locked {
            continue;
        }
        let direction = world_move_direction(intent.0, basis.yaw);
        let moving = direction.length() > 0.3;
        let forward = if moving { direction } else { view.forward };
        if !(jump.pressed || moving) {
            continue;
        }
        let Some(ledge) = find_ledge(&probe, view.feet, forward, &tuning) else { continue };
        let Some(kind) = classify(ledge.height, jump.pressed, moving, &tuning) else { continue };
        if bodies.start_mantle(body.0, ledge.stand, duration(kind, &tuning)) {
            jump.pressed = false;
            commands.entity(player).insert((Mantling(kind), JumpLatch));
            started.write(MantleStarted { player, kind, height_m: ledge.height });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_from_the_research_table() {
        let t = ControllerTuning::fallback();
        assert_eq!(classify(0.2, true, true, &t), None, "the spring climbs it");
        assert_eq!(classify(0.45, false, true, &t), Some(MantleKind::StepUp), "walking into a step");
        assert_eq!(classify(0.45, false, false, &t), None, "standing still: nothing");
        assert_eq!(classify(0.9, false, true, &t), None, "a low ledge needs the jump");
        assert_eq!(classify(0.9, true, false, &t), Some(MantleKind::Low));
        assert_eq!(classify(1.8, true, true, &t), Some(MantleKind::High));
        assert_eq!(classify(2.5, true, true, &t), None, "out of reach: a plain jump");
        assert_eq!(classify(f32::NAN, true, true, &t), None);
        crate::utils::testing::assert_exact_eq!(duration(MantleKind::High, &t), t.traversal.high_s);
    }
}
