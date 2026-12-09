//! `--features dev` only: camera environment variables (the `logic/frontend/dev.rs` pattern) and the
//! free-camera toggle (F4).
//!
//! - `SENTINEL_CAMERA_MODE=<mode>`: on entering the game, request that mode (`orbit`, `aim`, `fixed`,
//!   `dev_free`, ...; unknown names are logged).
//! - `SENTINEL_CAMERA_SPOT=<n>` (alias `SENTINEL_INSPECTION_SPOT`): the fixed camera at `camera.ron`
//!   spot `n` (implies `fixed`).
//! - `SENTINEL_CAMERA_PROFILE=<low|medium|high|ultra>`: the render preset.
//! - `SENTINEL_CAMERA_GIZMOS=1`: gizmo overlay (`scene/camera/dev`).

use bevy::prelude::*;

use super::mode_rules::CameraModeOverride;
use crate::events::messages::camera::{CameraModeRequested, CameraProfileRequested};
use crate::logic::player::components::{CameraIntent, Player};
use crate::sdk::camera::{CameraModeKind, RenderProfileKind};
use crate::sdk::schedule::AppState;

const MODE: &str = "SENTINEL_CAMERA_MODE";
const SPOT: &str = "SENTINEL_CAMERA_SPOT";
const SPOT_ALIAS: &str = "SENTINEL_INSPECTION_SPOT";
const PROFILE: &str = "SENTINEL_CAMERA_PROFILE";

/// The camera options read from the environment once.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default)]
struct DevCamera {
    mode: Option<CameraModeKind>,
    spot: Option<usize>,
    profile: Option<RenderProfileKind>,
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|value| value.trim().to_owned()).filter(|value| !value.is_empty())
}

pub(super) fn plugin(app: &mut App) {
    let spot = env(SPOT).or_else(|| env(SPOT_ALIAS)).and_then(|value| value.parse::<usize>().ok());
    let mode = env(MODE).and_then(|name| {
        let parsed = CameraModeKind::parse(&name);
        if parsed.is_none() {
            warn!("dev camera: unknown {MODE}={name:?}");
        }
        parsed
    });
    let profile = env(PROFILE).and_then(|name| {
        let parsed = RenderProfileKind::parse(&name);
        if parsed.is_none() {
            warn!("dev camera: unknown {PROFILE}={name:?}");
        }
        parsed
    });
    let dev = DevCamera { mode: mode.or(spot.map(|_| CameraModeKind::Fixed)), spot, profile };
    info!("dev camera: mode {:?}, spot {:?}, profile {:?}", dev.mode, dev.spot, dev.profile);
    app.insert_resource(dev)
        .add_systems(OnEnter(AppState::InGame), request_from_env.after(super::reset_rules))
        .add_systems(
            Update,
            toggle_free_camera
                .in_set(crate::sdk::camera::CameraSet::Input)
                .run_if(in_state(crate::sdk::schedule::GameState::Playing)),
        );
}

fn request_from_env(
    dev: Res<DevCamera>,
    mut modes: MessageWriter<CameraModeRequested>,
    mut profiles: MessageWriter<CameraProfileRequested>,
) {
    if let Some(mode) = dev.mode {
        modes.write(CameraModeRequested { mode, spot: dev.spot });
    }
    if let Some(profile) = dev.profile {
        profiles.write(CameraProfileRequested { profile });
    }
}

/// F4: dev free camera on / off.
fn toggle_free_camera(
    rules: Res<CameraModeOverride>,
    players: Query<&CameraIntent, With<Player>>,
    mut modes: MessageWriter<CameraModeRequested>,
) {
    if players.iter().any(|intent| intent.pressed.toggle_free_camera) {
        let mode = if rules.mode == Some(CameraModeKind::DevFree) {
            CameraModeKind::ThirdPersonOrbit
        } else {
            CameraModeKind::DevFree
        };
        modes.write(CameraModeRequested { mode, spot: None });
    }
}
