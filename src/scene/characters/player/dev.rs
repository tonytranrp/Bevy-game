//! `--features dev` only: drive and capture the player without touching the game window (runtime checks
//! and performance runs). Every variable is optional:
//!
//! - `SENTINEL_AUTOWALK=<steps>`: a script of `action:seconds` steps, comma separated, looping; actions
//!   `idle`, `walk` (walk toggle on), `run`, `sprint`, `crouch`, `crouchwalk`, `jump` (a held jump), `left` /
//!   `right` (run with the stick at 45 degrees), `turn` (run with the stick 90 degrees right), `back` (run toward
//!   the camera: the body turns to face it, for front captures). E.g.
//!   `idle:2,walk:3,run:3,sprint:3,jump:1,idle:2,crouch:2`.
//! - `SENTINEL_PLAYER_AT=<x>,<z>`: after the arrival placement, once the terrain has a height there, send
//!   `PlacePlayerRequested` to put the
//!   player on it (world-terrain logic sends this after the merge; this is the stand-in for test runs).
//! - `SENTINEL_SCREENSHOTS=<s>,<s>,...`: in-game seconds at which to save `shot_<i>.png` of the window into
//!   `SENTINEL_SCREENSHOT_DIR` (default `screenshots`).
//! - `SENTINEL_EXIT_AFTER_SECS=<s>`: quit after that many in-game seconds.
//! - `SENTINEL_CAPSULE_ONLY=1`: remove the rigged Sentinel (capsule only), for frame time comparisons.

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

use super::spawn::{FallbackBody, SentinelInstance};
use crate::events::messages::player::{PlacePlayerRequested, PlayerPlaced};
use crate::logic::character::animation::CharacterAnimation;
use crate::logic::character::gaze::GazeTarget;
use crate::logic::player::Player;
use crate::logic::player::components::{MoveIntent, WantsCrouch, WantsJump, WantsSprint, WantsWalk};
use crate::sdk::animation::gaze::HeadLook;
use crate::sdk::animation::rig::FootIk;
use crate::sdk::schedule::{AppState, GameSet, GameState};
use crate::sdk::terrain::TerrainQuery;

/// One scripted action.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Idle,
    Walk,
    Run,
    Turn,
    Sprint,
    Crouch,
    CrouchWalk,
    Jump,
    Left,
    Right,
    /// Walk toward the camera (the body turns to face it: front captures).
    Back,
}

/// Pure: parses `action:seconds,...` (unknown actions and bad numbers are skipped).
pub fn parse_script(text: &str) -> Vec<(Action, f32)> {
    text.split(',')
        .filter_map(|step| {
            let (name, secs) = step.trim().split_once(':')?;
            let action = match name.trim() {
                "idle" => Action::Idle,
                "walk" => Action::Walk,
                "run" => Action::Run,
                "turn" => Action::Turn,
                "sprint" => Action::Sprint,
                "crouch" => Action::Crouch,
                "crouchwalk" => Action::CrouchWalk,
                "jump" => Action::Jump,
                "left" => Action::Left,
                "back" => Action::Back,
                "right" => Action::Right,
                _ => return None,
            };
            let secs: f32 = secs.trim().parse().ok().filter(|s: &f32| s.is_finite() && *s > 0.0)?;
            Some((action, secs))
        })
        .collect()
}

/// Pure: the action at `t` seconds into a looping script.
pub fn action_at(script: &[(Action, f32)], t: f32) -> Option<Action> {
    let total: f32 = script.iter().map(|(_, secs)| secs).sum();
    if total <= 0.0 {
        return None;
    }
    let mut left = t.rem_euclid(total);
    for (action, secs) in script {
        if left < *secs {
            return Some(*action);
        }
        left -= secs;
    }
    script.last().map(|(action, _)| *action)
}

#[derive(Resource, Debug, Default)]
struct DevRun {
    script: Vec<(Action, f32)>,
    place_at: Option<Vec2>,
    placed: bool,
    /// The arrival placement happened (the dev spot must come after it, or the arrival overrides it).
    arrived: bool,
    shots: Vec<f32>,
    shot_dir: String,
    taken: usize,
    exit_after: Option<f32>,
    capsule_only: bool,
    elapsed: f32,
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|value| value.trim().to_owned()).filter(|value| !value.is_empty())
}

fn numbers(text: &str) -> Vec<f32> {
    text.split(',').filter_map(|n| n.trim().parse().ok()).filter(|n: &f32| n.is_finite()).collect()
}

pub(super) fn plugin(app: &mut App) {
    let run = DevRun {
        script: env("SENTINEL_AUTOWALK").map(|text| parse_script(&text)).unwrap_or_default(),
        place_at: env("SENTINEL_PLAYER_AT").and_then(|text| match numbers(&text).as_slice() {
            [x, z] => Some(Vec2::new(*x, *z)),
            _ => None,
        }),
        shots: env("SENTINEL_SCREENSHOTS").map(|text| numbers(&text)).unwrap_or_default(),
        shot_dir: env("SENTINEL_SCREENSHOT_DIR").unwrap_or_else(|| "screenshots".to_owned()),
        exit_after: env("SENTINEL_EXIT_AFTER_SECS").and_then(|text| text.parse().ok()),
        capsule_only: env("SENTINEL_CAPSULE_ONLY").is_some_and(|v| v == "1"),
        ..default()
    };
    if run.script.is_empty()
        && run.place_at.is_none()
        && run.shots.is_empty()
        && run.exit_after.is_none()
        && !run.capsule_only
    {
        return;
    }
    info!("dev player run: {run:?}");
    let playing = in_state(AppState::InGame).and_then(in_state(GameState::Playing));
    // The script overrides the intents the input bridge wrote this frame (after `GameSet::Input`), before the rules.
    app.insert_resource(run)
        .add_systems(Update, autowalk.after(GameSet::Input).before(GameSet::Logic).run_if(playing.clone()))
        .add_systems(Update, (place_on_terrain, capture, log_animation).run_if(playing));
    app.add_systems(Update, capsule_only.run_if(in_state(AppState::InGame)));
}

fn place_on_terrain(
    mut run: ResMut<DevRun>,
    terrain: TerrainQuery,
    players: Query<Entity, With<Player>>,
    mut placed: MessageReader<PlayerPlaced>,
    mut orders: MessageWriter<PlacePlayerRequested>,
) {
    // With the ground prebuilt during loading, the arrival placement and this one can land in the same frame.
    if placed.read().count() > 0 {
        run.arrived = true;
    }
    let (false, true, Some(xz)) = (run.placed, run.arrived, run.place_at) else { return };
    let (Some(height), Some(player)) = (terrain.height_at(xz), players.iter().next()) else { return };
    orders.write(PlacePlayerRequested { player, at: Transform::from_xyz(xz.x, height + 0.05, xz.y) });
    info!("dev player run: placed at ({}, {height:.2}, {})", xz.x, xz.y);
    run.placed = true;
}

type Intents<'a> = (&'a mut MoveIntent, &'a mut WantsSprint, &'a mut WantsJump, &'a mut WantsCrouch, &'a mut WantsWalk);

fn autowalk(time: Res<Time>, mut run: ResMut<DevRun>, mut players: Query<Intents, With<Player>>) {
    run.elapsed += time.delta_secs();
    let Some(action) = action_at(&run.script, run.elapsed) else { return };
    for (mut walk, mut sprint, mut jump, mut crouch, mut walking) in &mut players {
        walking.0 = action == Action::Walk;
        let (intent, fast, jumping, crouching) = match action {
            Action::Idle => (Vec2::ZERO, false, false, false),
            Action::Walk | Action::Run => (Vec2::Y, false, false, false),
            Action::Turn => (Vec2::X, false, false, false),
            Action::Sprint => (Vec2::Y, true, false, false),
            Action::Crouch => (Vec2::ZERO, false, false, true),
            Action::CrouchWalk => (Vec2::Y, false, false, true),
            Action::Jump => (Vec2::Y, false, true, false),
            Action::Left => (Vec2::new(-1.0, 1.0).normalize(), false, false, false),
            Action::Right => (Vec2::new(1.0, 1.0).normalize(), false, false, false),
            Action::Back => (Vec2::NEG_Y, false, false, false),
        };
        walk.0 = intent;
        sprint.0 = fast;
        if jumping && !jump.held {
            jump.pressed = true;
        }
        jump.held = jumping;
        crouch.0 = crouching;
    }
}

fn capture(mut commands: Commands, time: Res<Time>, mut run: ResMut<DevRun>, mut exit: MessageWriter<AppExit>) {
    if run.script.is_empty() {
        run.elapsed += time.delta_secs();
    }
    let elapsed = run.elapsed;
    if let Some(&at) = run.shots.get(run.taken)
        && elapsed >= at
    {
        let path = format!("{}/shot_{}.png", run.shot_dir, run.taken);
        info!("dev player run: screenshot {path} at {elapsed:.2} s");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        run.taken += 1;
    }
    if run.exit_after.is_some_and(|after| elapsed >= after) {
        info!("dev player run: exit after {elapsed:.2} s");
        exit.write(AppExit::Success);
    }
}

/// Every half second: the blend state (weights, phase, crouch, air), the foot IK and the gaze for the run log.
fn log_animation(
    time: Res<Time>,
    mut since: Local<f32>,
    players: Query<(&Transform, &CharacterAnimation, Option<&GazeTarget>), With<Player>>,
    feet: Query<(&FootIk, Option<&HeadLook>)>,
) {
    *since += time.delta_secs();
    if *since < 0.5 {
        return;
    }
    *since = 0.0;
    for (ik, head) in &feet {
        let r = &ik.report;
        info!(
            "dev player run: foot ik w {:.2} | ground {:?} | offsets {:.3?} pelvis {:.3} | planted {:.2?} | residual {:.4?} | head yaw {:.1} pitch {:.1}",
            ik.weight,
            r.ground,
            r.offsets,
            r.pelvis_drop,
            r.planted,
            r.ankle_error_m,
            head.map_or(0.0, |h| h.yaw.value.to_degrees()),
            head.map_or(0.0, |h| h.pitch.value.to_degrees()),
        );
    }
    for (transform, animation, gaze) in &players {
        if let Some(gaze) = gaze {
            info!("dev player run: gaze {:?} at {:?} weight {:.2}", gaze.kind, gaze.point, gaze.weight);
        }
        let s = &animation.state;
        let w = &s.weights;
        info!(
            "dev player run: feet {:.2} | idle {:.2} cycles {:.2?} air {:.2} land {:.2} crouch {:.2} | phase {:.2} rate {:.2} tuck {:.2}",
            transform.translation, w.idle, w.cycles, w.air, w.land, w.crouch, s.phase, s.phase_rate, s.air_tuck
        );
    }
}

fn capsule_only(
    run: Res<DevRun>,
    mut commands: Commands,
    instances: Query<Entity, With<SentinelInstance>>,
    mut capsules: Query<&mut Visibility, With<FallbackBody>>,
) {
    if !run.capsule_only {
        return;
    }
    for entity in &instances {
        commands.entity(entity).despawn();
    }
    for mut visibility in &mut capsules {
        visibility.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_parse_and_loop() {
        let script = parse_script("idle:1, walk:2,bogus:3,jump:x,sprint:0.5");
        assert_eq!(script, vec![(Action::Idle, 1.0), (Action::Walk, 2.0), (Action::Sprint, 0.5)]);
        assert_eq!(parse_script("run:1,turn:2"), vec![(Action::Run, 1.0), (Action::Turn, 2.0)]);
        assert_eq!(action_at(&script, 0.5), Some(Action::Idle));
        assert_eq!(action_at(&script, 2.9), Some(Action::Walk));
        assert_eq!(action_at(&script, 3.2), Some(Action::Sprint));
        assert_eq!(action_at(&script, 3.6), Some(Action::Idle), "loops");
        assert_eq!(action_at(&[], 1.0), None);
    }
}
