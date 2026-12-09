//! Screenshot spots: logs which `camera.ron` fixed spot the camera shows (repeatable captures).

use bevy::prelude::*;

use crate::events::messages::camera::CameraModeChanged;
use crate::logic::camera::CameraModeOverride;
use crate::sdk::camera::{CameraModeKind, CameraTuning};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, log_spot);
}

fn log_spot(mut changed: MessageReader<CameraModeChanged>, rules: Res<CameraModeOverride>, tuning: Res<CameraTuning>) {
    for change in changed.read() {
        if change.to != CameraModeKind::Fixed {
            continue;
        }
        if let Some((index, spot)) = rules.spot.and_then(|index| tuning.spots.get(index).map(|spot| (index, spot))) {
            info!(
                "dev camera: fixed spot {index} \"{}\" at {:?}, yaw {} pitch {}",
                spot.name, spot.position, spot.yaw_deg, spot.pitch_deg
            );
        }
    }
}
