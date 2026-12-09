//! Facts from the brain: `CameraModeChanged`, `CameraCutHappened`, `CameraBlendFinished` (from
//! `BrainReport`) and `CameraObstructed` (on change, when the collision pulls the live camera in by more
//! than `collision.obstructed_report_m`).

use bevy::prelude::*;

use crate::events::messages::camera::{CameraBlendFinished, CameraCutHappened, CameraModeChanged, CameraObstructed};
use crate::sdk::camera::{CameraBrain, CameraTuning, VirtualCamera};

/// Whether the boom is currently reported as obstructed.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ObstructionReported(pub bool);

/// Pure: the obstruction fact to send, if the state changed.
pub fn obstruction_change(was: bool, pulled_in_m: f32, threshold_m: f32) -> Option<CameraObstructed> {
    let now = pulled_in_m > threshold_m;
    (now != was).then_some(CameraObstructed { obstructed: now, pulled_in_m: if now { pulled_in_m } else { 0.0 } })
}

/// `CameraSet::Apply`: brain report -> facts.
pub fn report_brain_facts(
    tuning: Res<CameraTuning>,
    brains: Query<&CameraBrain>,
    cameras: Query<&VirtualCamera>,
    mut obstruction: ResMut<ObstructionReported>,
    mut changed: MessageWriter<CameraModeChanged>,
    mut cuts: MessageWriter<CameraCutHappened>,
    mut finished: MessageWriter<CameraBlendFinished>,
    mut obstructed: MessageWriter<CameraObstructed>,
) {
    for brain in &brains {
        let report = brain.report;
        if let Some((from, to)) = report.live_changed {
            changed.write(CameraModeChanged { from, to });
        }
        if report.cut {
            cuts.write(CameraCutHappened);
        }
        if let Some(to) = report.blend_finished {
            finished.write(CameraBlendFinished { to });
        }
        let pulled_in = brain
            .live
            .and_then(|live| cameras.get(live).ok())
            .and_then(|camera| camera.step)
            .map_or(0.0, |step| step.pulled_in_m);
        if let Some(fact) = obstruction_change(obstruction.0, pulled_in, tuning.collision.obstructed_report_m) {
            obstruction.0 = fact.obstructed;
            obstructed.write(fact);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obstruction_edges() {
        assert_eq!(obstruction_change(false, 0.2, 0.5), None);
        assert_eq!(obstruction_change(false, 0.8, 0.5), Some(CameraObstructed { obstructed: true, pulled_in_m: 0.8 }));
        assert_eq!(obstruction_change(true, 0.9, 0.5), None, "only on change");
        assert_eq!(obstruction_change(true, 0.1, 0.5), Some(CameraObstructed { obstructed: false, pulled_in_m: 0.0 }));
    }
}
