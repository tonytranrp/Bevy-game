//! Modifiers, run in this order on a virtual camera's solved frame (plan s5):
//!
//! 1. [`smoothing`] (REAL, `CameraSet::Modify`): springs on pivot, yaw/pitch, boom; dead zone.
//! 2. [`look_ahead`] (STUB), 3. [`framing`] (STUB): pure maths, wired in Phase 2.
//! 4. [`collision`] (REAL, `CameraSet::Collide`): sphere sweep, fast in / slow out, near limit, then the
//!    target capsule guard.
//! 5. [`obstruction`] (STUB): fade props on the sight line.
//! 6. [`terrain`] (REAL, `Collide`): never below the ground + margin (runs before and after the capsule
//!    guard so both hold).
//! 7. [`volume`] (STUB): interiors.
//! 8. Effects on the brain's output (`CameraSet::Effects`): [`shake`] + impulses (REAL), [`fov_kick`]
//!    (REAL), [`wind`] (STUB).
//! 9. [`self_fade`] (STUB).
//!
//! [`smooth_frame`] and [`collide_frame`] are the pure stages the ECS systems call; [`run_rig`] chains a
//! mode solve and both (golden tests replay it).

pub mod collision;
pub mod fov_kick;
pub mod shake;
pub mod smoothing;
pub mod terrain;

// Phase 2/3 stubs: pure maths unit-tested now, wired when their feature lands (unused items
// carry an item-level `expect(dead_code)`).
mod framing;
mod look_ahead;
pub mod obstruction;
pub mod self_fade;
mod volume;
mod wind;

use bevy::prelude::*;

use super::config::CameraTuning;
use super::input::RigInput;
#[cfg(test)]
use super::modes::CameraMode;
use super::modes::{ModeOutput, ViewPrefs};
use super::pose::{CameraPose, RigFrame};
use collision::{BoomState, clear_length, keep_outside_capsule};
use smoothing::FollowSmoothing;
use terrain::clamp_above_ground;

/// What the collision stage may ask the world (the ECS gives `TerrainQuery` and the Rapier sweep; tests
/// give closures).
pub struct WorldProbe<'a> {
    /// Ground height (world Y) at an X/Z, `None` off the terrain.
    pub ground: &'a dyn Fn(Vec2) -> Option<f32>,
    /// Sweeps a sphere of `radius` from `start` to `end`; returns the distance from `start` of the first
    /// hit (sphere centre at contact), `None` if clear.
    pub sweep: &'a dyn Fn(Vec3, Vec3, f32) -> Option<f32>,
}

/// Per-virtual-camera modifier state.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RigState {
    pub smoothing: FollowSmoothing,
    pub boom: BoomState,
}

impl RigState {
    /// Forgets all lag: the next frame snaps (cuts, take-overs).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// The result of a virtual camera's frame (also drawn by the dev gizmos).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigStep {
    pub pose: CameraPose,
    /// The smoothed frame.
    pub frame: RigFrame,
    /// Where the lens wanted to be (full boom).
    pub wanted_position: Vec3,
    /// Distance of the first sweep hit from the pivot, if any.
    pub hit_m: Option<f32>,
    /// How much the collision shortened the boom (m).
    pub pulled_in_m: f32,
}

/// Pure apart from `state`: the smoothing stage. `snap` resets the springs onto the wanted frame.
pub fn smooth_frame(
    output: &ModeOutput,
    state: &mut RigState,
    input: &RigInput,
    tuning: &CameraTuning,
    prefs: ViewPrefs,
    snap: bool,
) -> RigFrame {
    if snap || !output.smoothed {
        state.smoothing.reset(&output.frame);
        return output.frame;
    }
    state.smoothing.smooth(&output.frame, &tuning.orbit.smoothing, prefs.smooth_look, input.dt)
}

/// Pure apart from `state`: the collision stage (boom sweep, capsule guard, terrain clamp).
pub fn collide_frame(
    frame: &RigFrame,
    collides: bool,
    state: &mut RigState,
    input: &RigInput,
    tuning: &CameraTuning,
    world: &WorldProbe,
    snap: bool,
) -> RigStep {
    let wanted_position = frame.camera_position();
    if !collides {
        return RigStep { pose: frame.compose(), frame: *frame, wanted_position, hit_m: None, pulled_in_m: 0.0 };
    }
    let c = &tuning.collision;
    let start = frame.pivot;
    let boom = wanted_position - start;
    let wanted_m = boom.length();
    let direction = boom.normalize_or_zero();
    let hit_m = if wanted_m > 1e-4 { (world.sweep)(start, wanted_position, c.radius_m) } else { None };
    let clear_m = clear_length(wanted_m, hit_m, c);
    let length_m = state.boom.step(clear_m, wanted_m, c, input.dt, snap);
    let swept = start + direction * length_m;
    // Terrain, then the target's capsule (horizontal push), then terrain again (only raises): the lens
    // ends above the ground and outside the capsule.
    let mut position = clamp_above_ground(swept, world.ground, c.radius_m, c.terrain_margin_m);
    position = keep_outside_capsule(
        position,
        input.target.translation,
        c.target_height_m,
        c.target_radius_m,
        c.radius_m,
        frame.rotation() * Vec3::Z,
    );
    position = clamp_above_ground(position, world.ground, c.radius_m, c.terrain_margin_m);
    // The near limit or the capsule guard may have moved the lens past what the sweep cleared (a wall
    // right behind the Sentinel): if the way from the pivot is blocked, go over the head instead.
    if position.distance(swept) > 1e-3 || length_m > clear_m + 1e-3 {
        let to_lens = position - start;
        let reach = to_lens.length();
        if reach > 1e-4 && (world.sweep)(start, position, c.radius_m).is_some_and(|hit| hit < reach - 1e-3) {
            position = over_head(input.target.translation, c);
            position = clamp_above_ground(position, world.ground, c.radius_m, c.terrain_margin_m);
        }
    }
    RigStep {
        pose: frame.compose_at(position),
        frame: *frame,
        wanted_position,
        hit_m,
        pulled_in_m: (wanted_m - length_m).max(0.0),
    }
}

/// Pure: a blended pose kept above the ground and outside the target's capsule (a straight blend between
/// two good poses can cut through a hill or the Sentinel).
pub fn guard_pose(
    pose: CameraPose,
    feet: Vec3,
    tuning: &CameraTuning,
    ground: &dyn Fn(Vec2) -> Option<f32>,
) -> CameraPose {
    let c = &tuning.collision;
    let mut position = clamp_above_ground(pose.position, ground, c.radius_m, c.terrain_margin_m);
    position =
        keep_outside_capsule(position, feet, c.target_height_m, c.target_radius_m, c.radius_m, pose.rotation * Vec3::Z);
    position = clamp_above_ground(position, ground, c.radius_m, c.terrain_margin_m);
    CameraPose { position, ..pose }
}

/// Pure: the last-resort lens position straight above the target's head (outside its capsule).
pub fn over_head(feet: Vec3, tuning: &super::config::CollisionTuning) -> Vec3 {
    feet + Vec3::Y * (tuning.target_height_m + tuning.radius_m)
}

/// Pure apart from the mode and rig state: solve + modify + collide for one frame (what the ECS stages
/// do in three systems; the replay goldens run it).
#[cfg(test)]
pub fn run_rig(
    mode: &mut CameraMode,
    state: &mut RigState,
    input: &RigInput,
    tuning: &CameraTuning,
    prefs: ViewPrefs,
    world: &WorldProbe,
    snap: bool,
) -> RigStep {
    let output = mode.solve(input, tuning, prefs);
    let frame = smooth_frame(&output, state, input, tuning, prefs, snap);
    collide_frame(&frame, output.collides, state, input, tuning, world, snap)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::collision::inside_capsule;
    use super::*;
    use crate::sdk::camera::input::MovementState;
    use crate::sdk::camera::modes::{OrbitState, ShoulderSide};

    fn prefs() -> ViewPrefs {
        ViewPrefs { fov_deg: 60.0, smooth_look: true, auto_recenter: true }
    }

    #[test]
    fn wall_behind_pulls_the_camera_in() {
        let tuning = CameraTuning::fallback();
        let mut mode = CameraMode::ThirdPersonOrbit(OrbitState::new(0.0, -0.2, 4.0, ShoulderSide::Centre));
        let mut state = RigState::default();
        // A wall 2 m behind the pivot (camera looks north, so behind = +Z).
        let sweep = |start: Vec3, end: Vec3, radius: f32| {
            let wall_z = 2.0;
            (end.z > wall_z - radius && start.z < wall_z)
                .then(|| ((wall_z - radius - start.z) / (end - start).normalize().z).max(0.0))
        };
        let world = WorldProbe { ground: &|_| Some(0.0), sweep: &sweep };
        let input = RigInput { dt: 1.0 / 60.0, ..default() };
        let first = run_rig(&mut mode, &mut state, &input, &tuning, prefs(), &world, true);
        assert!(first.hit_m.is_some());
        assert!(
            first.pose.position.z < 2.0 - tuning.collision.radius_m + 1e-3,
            "in front of the wall: {}",
            first.pose.position
        );
        assert!(first.pulled_in_m > 1.0);
        // Without the wall it is at the full boom.
        let mut open = RigState::default();
        let free = run_rig(
            &mut mode,
            &mut open,
            &input,
            &tuning,
            prefs(),
            &WorldProbe { ground: &|_| Some(0.0), sweep: &|_, _, _| None },
            true,
        );
        assert!(((free.pose.position - free.frame.pivot).length() - free.frame.distance_m).abs() < 1e-3);
    }

    #[test]
    fn a_wall_right_behind_puts_the_lens_over_the_head_not_in_the_wall() {
        let tuning = CameraTuning::fallback();
        let c = &tuning.collision;
        // Wall plane z = 0.4 behind the Sentinel standing at the origin (camera looks north).
        let wall_z = 0.4;
        let sweep = move |start: Vec3, end: Vec3, radius: f32| {
            let d = end - start;
            let length = d.length();
            (end.z > wall_z - radius && d.z > 1e-6)
                .then(|| ((wall_z - radius - start.z) / (d.z / length)).clamp(0.0, length))
        };
        let world = WorldProbe { ground: &|_| Some(0.0), sweep: &sweep };
        let mut mode = CameraMode::ThirdPersonOrbit(OrbitState::new(0.0, -0.2, 3.5, ShoulderSide::Centre));
        let mut state = RigState::default();
        let step =
            run_rig(&mut mode, &mut state, &RigInput { dt: 1.0 / 60.0, ..default() }, &tuning, prefs(), &world, true);
        let lens = step.pose.position;
        assert!(lens.z < wall_z - c.radius_m + 1e-3, "not in the wall: {lens}");
        assert!((lens - over_head(Vec3::ZERO, c)).length() < 1e-4, "over the head: {lens}");
        assert!(!inside_capsule(lens, Vec3::ZERO, c.target_height_m, c.target_radius_m));
    }

    #[test]
    fn guarded_blend_poses_stay_above_ground_and_outside_the_target() {
        let tuning = CameraTuning::fallback();
        let c = &tuning.collision;
        let under = CameraPose { position: Vec3::new(5.0, -3.0, 5.0), ..default() };
        let ground = |_: Vec2| Some(1.0);
        assert!((guard_pose(under, Vec3::ZERO, &tuning, &ground).position.y - (1.0 + c.terrain_margin_m)).abs() < 1e-5);
        let through = CameraPose { position: Vec3::new(0.1, 1.0, 0.0), ..default() };
        let out = guard_pose(through, Vec3::new(0.0, 1.0, 0.0), &tuning, &ground).position;
        assert!(!inside_capsule(out, Vec3::new(0.0, 1.0, 0.0), c.target_height_m, c.target_radius_m), "{out}");
        let fine = CameraPose { position: Vec3::new(0.0, 3.0, 4.0), ..default() };
        assert_eq!(guard_pose(fine, Vec3::ZERO, &tuning, &ground), fine);
    }

    #[test]
    fn free_modes_do_not_collide() {
        let tuning = CameraTuning::fallback();
        let frame = RigFrame::free(Vec3::new(0.0, -50.0, 0.0), Quat::IDENTITY, 60.0);
        let mut state = RigState::default();
        let step = collide_frame(
            &frame,
            false,
            &mut state,
            &RigInput::default(),
            &tuning,
            &WorldProbe { ground: &|_| Some(0.0), sweep: &|_, _, _| Some(0.0) },
            false,
        );
        assert!((step.pose.position.y + 50.0).abs() < 1e-6, "the dev camera may fly under ground");
    }

    proptest! {
        #[test]
        fn orbit_never_under_terrain_nor_inside_the_target(
            frames in proptest::collection::vec((-0.3f32..0.3, -0.3f32..0.3, -2.0f32..2.0, -3.0f32..3.0, -3.0f32..3.0), 1..50),
            wall in proptest::option::of(0.2f32..5.0),
        ) {
            let tuning = CameraTuning::fallback();
            let mut mode = CameraMode::ThirdPersonOrbit(OrbitState::new(0.0, -0.2, 3.5, ShoulderSide::Right));
            let mut state = RigState::default();
            let ground = |p: Vec2| Some(3.0 * (p.x * 0.7).sin() + 2.0 * (p.y * 0.5).cos());
            let sweep = move |start: Vec3, end: Vec3, _r: f32| wall.map(|w| w.min((end - start).length()));
            let world = WorldProbe { ground: &ground, sweep: &sweep };
            let mut target = Vec3::ZERO;
            for (lx, ly, zoom, dx, dz) in frames {
                target += Vec3::new(dx, 0.0, dz) * 0.1;
                target.y = ground(target.xz()).unwrap_or(0.0);
                let input = RigInput { look: Vec2::new(lx, ly), zoom, target: Transform::from_translation(target), movement: MovementState::Walk, dt: 1.0 / 60.0, ..default() };
                let step = run_rig(&mut mode, &mut state, &input, &tuning, prefs(), &world, false);
                prop_assert!(step.pose.is_finite());
                let lens = step.pose.position;
                prop_assert!(lens.y >= ground(lens.xz()).unwrap_or(f32::MIN) + tuning.collision.terrain_margin_m - 1e-3, "under terrain");
                prop_assert!(!inside_capsule(lens, target, tuning.collision.target_height_m, tuning.collision.target_radius_m), "inside the target");
            }
        }
    }
}
