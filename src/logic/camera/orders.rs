//! The handlers of the camera orders: exactly one system per `...Requested` (checked on the built game by
//! `scene/order_handlers_tests.rs`). Orders for features that do not exist yet
//! are refused with `CameraRequestRefused { reason }`.

use bevy::prelude::*;

use super::mode_rules::CameraModeOverride;
use super::zones::preset_for;
use crate::events::messages::camera::{
    CameraCutRequested, CameraImpulseRequested, CameraInteractionRequested, CameraModeRequested, CameraPresetRequested,
    CameraProfileRequested, CameraRequestRefused, CameraShakeRequested, CinematicRequested, PhotoModeRequested,
};
use crate::sdk::camera::{CameraBrain, CameraEffects, CameraModeKind, CameraTuning, VirtualCamera};
use crate::sdk::settings::CameraSettings;

const NO_CAMERA: &str = "no game camera exists";

fn refuse(refused: &mut MessageWriter<CameraRequestRefused>, request: &'static str, reason: impl Into<String>) {
    refused.write(CameraRequestRefused { request, reason: reason.into() });
}

/// Pure: the new override for a mode request, or why it is refused. `available` = kinds with a virtual
/// camera; `spots` = number of fixed spots.
pub fn mode_request(
    mode: CameraModeKind,
    spot: Option<usize>,
    available: &[CameraModeKind],
    spots: usize,
) -> Result<CameraModeOverride, String> {
    match mode {
        CameraModeKind::ThirdPersonOrbit => Ok(CameraModeOverride::default()),
        CameraModeKind::Fixed => match spot {
            Some(index) if index < spots && available.contains(&CameraModeKind::Fixed) => {
                Ok(CameraModeOverride { mode: Some(mode), spot: Some(index) })
            }
            Some(index) if index >= spots => Err(format!("no fixed spot {index} ({spots} in camera.ron)")),
            Some(_) => Err("no fixed camera exists".to_owned()),
            None => Err("a fixed camera needs a spot".to_owned()),
        },
        CameraModeKind::DevFree if !available.contains(&mode) => {
            Err("the free camera needs `--features dev`".to_owned())
        }
        CameraModeKind::Aim | CameraModeKind::DevFree => Ok(CameraModeOverride { mode: Some(mode), spot: None }),
        CameraModeKind::Photo => Err("photo mode is not available yet".to_owned()),
        other => Err(format!("{other:?} camera is not built yet (Phase 2/3)")),
    }
}

pub fn handle_mode_requests(
    mut requests: MessageReader<CameraModeRequested>,
    tuning: Res<CameraTuning>,
    cameras: Query<&VirtualCamera>,
    mut rules: ResMut<CameraModeOverride>,
    mut refused: MessageWriter<CameraRequestRefused>,
) {
    let available: Vec<CameraModeKind> = cameras.iter().map(VirtualCamera::kind).collect();
    for request in requests.read() {
        match mode_request(request.mode, request.spot, &available, tuning.spots.len()) {
            Ok(wanted) => {
                if *rules != wanted {
                    *rules = wanted;
                }
            }
            Err(reason) => refuse(&mut refused, "CameraModeRequested", reason),
        }
    }
}

pub fn handle_cut_requests(
    mut requests: MessageReader<CameraCutRequested>,
    mut brains: Query<&mut CameraBrain>,
    mut refused: MessageWriter<CameraRequestRefused>,
) {
    for _ in requests.read() {
        if brains.is_empty() {
            refuse(&mut refused, "CameraCutRequested", NO_CAMERA);
        }
        for mut brain in &mut brains {
            brain.cut_requested = true;
        }
    }
}

pub fn handle_shake_requests(
    mut requests: MessageReader<CameraShakeRequested>,
    mut cameras: Query<&mut CameraEffects>,
    mut refused: MessageWriter<CameraRequestRefused>,
) {
    for request in requests.read() {
        if !(request.trauma.is_finite() && request.trauma >= 0.0) {
            refuse(&mut refused, "CameraShakeRequested", "trauma must be a finite number >= 0");
        } else if cameras.is_empty() {
            refuse(&mut refused, "CameraShakeRequested", NO_CAMERA);
        } else {
            for mut effects in &mut cameras {
                effects.shake.add_trauma(request.trauma);
            }
        }
    }
}

pub fn handle_impulse_requests(
    mut requests: MessageReader<CameraImpulseRequested>,
    mut cameras: Query<&mut CameraEffects>,
    mut refused: MessageWriter<CameraRequestRefused>,
) {
    for request in requests.read() {
        let kick = Vec2::new(request.yaw_deg.to_radians(), request.pitch_deg.to_radians());
        if !kick.is_finite() {
            refuse(&mut refused, "CameraImpulseRequested", "the kick must be finite");
        } else if cameras.is_empty() {
            refuse(&mut refused, "CameraImpulseRequested", NO_CAMERA);
        } else {
            for mut effects in &mut cameras {
                effects.shake.add_impulse(kick);
            }
        }
    }
}

pub fn handle_interaction_requests(
    mut requests: MessageReader<CameraInteractionRequested>,
    tuning: Res<CameraTuning>,
    mut refused: MessageWriter<CameraRequestRefused>,
) {
    for request in requests.read() {
        let reason = if tuning.interactions.contains_key(&request.kind) {
            format!("interaction camera {:?} comes in Phase 2", request.kind)
        } else {
            format!("unknown interaction kind {:?}", request.kind)
        };
        refuse(&mut refused, "CameraInteractionRequested", reason);
    }
}

pub fn handle_cinematic_requests(
    mut requests: MessageReader<CinematicRequested>,
    mut refused: MessageWriter<CameraRequestRefused>,
) {
    for request in requests.read() {
        refuse(
            &mut refused,
            "CinematicRequested",
            format!("cinematic track {:?}: cinematics come in Phase 3", request.track),
        );
    }
}

pub fn handle_preset_requests(
    mut requests: MessageReader<CameraPresetRequested>,
    tuning: Res<CameraTuning>,
    mut refused: MessageWriter<CameraRequestRefused>,
) {
    for request in requests.read() {
        let reason = match preset_for(&tuning, &request.preset) {
            Ok(_) => format!("camera preset {:?}: zone presets are applied in Phase 2", request.preset),
            Err(reason) => reason,
        };
        refuse(&mut refused, "CameraPresetRequested", reason);
    }
}

pub fn handle_profile_requests(
    mut requests: MessageReader<CameraProfileRequested>,
    mut settings: ResMut<CameraSettings>,
) {
    for request in requests.read() {
        if settings.graphics.profile != request.profile {
            settings.graphics.profile = request.profile;
        }
    }
}

pub fn handle_photo_requests(
    mut requests: MessageReader<PhotoModeRequested>,
    mut refused: MessageWriter<CameraRequestRefused>,
) {
    for _ in requests.read() {
        refuse(&mut refused, "PhotoModeRequested", "photo mode is not available yet");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use CameraModeKind::*;

    #[test]
    fn mode_request_rules() {
        let normal = [ThirdPersonOrbit, Aim, Fixed];
        assert_eq!(mode_request(ThirdPersonOrbit, None, &normal, 5), Ok(CameraModeOverride::default()));
        assert_eq!(
            mode_request(Fixed, Some(2), &normal, 5),
            Ok(CameraModeOverride { mode: Some(Fixed), spot: Some(2) })
        );
        assert!(mode_request(Fixed, Some(5), &normal, 5).is_err());
        assert!(mode_request(Fixed, None, &normal, 5).is_err());
        assert!(mode_request(Fixed, Some(0), &[ThirdPersonOrbit], 5).is_err());
        assert!(mode_request(DevFree, None, &normal, 5).is_err(), "no free camera in normal builds");
        assert_eq!(
            mode_request(DevFree, None, &[ThirdPersonOrbit, DevFree], 5),
            Ok(CameraModeOverride { mode: Some(DevFree), spot: None })
        );
        assert_eq!(mode_request(Aim, None, &normal, 5), Ok(CameraModeOverride { mode: Some(Aim), spot: None }));
        for later in [Interaction, AuthoredShot, Inspect, Cinematic, Traversal, Framing, Photo] {
            assert!(mode_request(later, None, &normal, 5).is_err(), "{later:?}");
        }
    }
}
