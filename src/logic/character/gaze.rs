//! What the Sentinel looks at (the head look-at's target), chosen every frame from the player's state
//! (`Design/Research/02_human_vision_and_camera.md` s8.2, priorities and timings in `character.ron` `gaze`):
//!
//! 1. aiming: the camera's aim point (fast spring) — it doubles as a gameplay cue;
//! 2. the nearest point of interest (teleport pad, energy site, resource node, refining station) within
//!    range and the cone ahead;
//! 3. a camera in front of the face: look back at it for at most `camera_stare_s`, then away;
//! 4. the camera looking around (its aim far enough off the body's forward): follow its direction;
//! 5. moving: a ground point a few metres ahead (head level, stable);
//! 6. standing: an idle glance now and then, else straight ahead.
//!
//! A target only starts after `latency_s` (the visor reacts first), and targets beyond `release_deg` off
//! the body's forward are dropped (taken again below `acquire_deg`). The look fades out while sprinting.
//! The result is [`GazeTarget`] on the player; the scene hands it to the model's head.

use bevy::prelude::*;

use crate::logic::chemistry::nodes::ResourceNode;
use crate::logic::chemistry::refine::RefineStation;
use crate::logic::energy::sites::EnergySite;
use crate::logic::player::PlayerMovementSet;
use crate::logic::player::components::{CameraIntent, Player, PlayerVelocity, PlayerView};
use crate::logic::world::current::TeleportPad;
use crate::sdk::animation::config::CharacterTuning;
use crate::sdk::animation::gaze::GazeTuning;
use crate::sdk::schedule::{GameSet, GameState};

/// Why the head looks where it looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GazeKind {
    #[default]
    Forward,
    Aim,
    Interest,
    Camera,
    FollowAim,
    Ahead,
    Glance,
}

/// The head's target this frame (on the player).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GazeTarget {
    pub kind: GazeKind,
    /// World point (`None`: straight ahead).
    pub point: Option<Vec3>,
    pub half_life_s: f32,
    /// 0..1.
    pub weight: f32,
}

impl Default for GazeTarget {
    fn default() -> Self {
        Self { kind: GazeKind::Forward, point: None, half_life_s: 0.3, weight: 1.0 }
    }
}

/// The choice's memory (on the player).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GazeMemory {
    pub shown: GazeKind,
    shown_point: Option<Vec3>,
    pending: Option<(GazeKind, f32)>,
    stare_s: f32,
    glance_in_s: f32,
    glance_left_s: f32,
    glance_yaw: f32,
    rng: u64,
}

impl Default for GazeMemory {
    fn default() -> Self {
        Self {
            shown: GazeKind::Forward,
            shown_point: None,
            pending: None,
            stare_s: 0.0,
            glance_in_s: 4.0,
            glance_left_s: 0.0,
            glance_yaw: 0.0,
            rng: 0x9E37_79B9_7F4A_7C15,
        }
    }
}

impl GazeMemory {
    /// Next pseudo-random number in 0..1 (xorshift; deterministic per player).
    fn next_unit(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        crate::utils::math::cast::f64_to_f32(crate::utils::math::cast::u64_to_f64(x >> 40) / 16_777_216.0)
    }
}

/// What the rule sees this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GazeInput {
    pub feet: Vec3,
    /// Body forward, horizontal unit.
    pub forward: Vec3,
    pub camera_eye: Vec3,
    pub camera_aim: Vec3,
    pub aiming: bool,
    pub speed: f32,
    /// Walking: faster than the locomotion's idle-to-walk band (`character.ron`), so the head and the clips agree.
    pub moving: bool,
}

/// Horizontal angle between the body's forward and the direction to `point` from `from` (radians, 0..pi).
fn off_forward(forward: Vec3, from: Vec3, point: Vec3) -> f32 {
    let to = (point - from).with_y(0.0);
    let f = forward.with_y(0.0);
    if to.length() < 1e-4 || f.length() < 1e-4 { 0.0 } else { f.angle_between(to) }
}

fn ramp(x: f32, (a, b): (f32, f32)) -> f32 {
    ((x - a) / (b - a)).clamp(0.0, 1.0)
}

/// Pure: the wanted kind and point before latency, from the input, the points of interest and the memory
/// (stare and glance timers advance by `dt`).
pub fn wanted(
    input: &GazeInput,
    interests: &[Vec3],
    memory: &mut GazeMemory,
    t: &GazeTuning,
    dt: f32,
) -> (GazeKind, Option<Vec3>) {
    let eye = input.feet + Vec3::Y * t.eye_height_m;
    let limit = |kind: GazeKind| if memory.shown == kind { t.release_deg } else { t.acquire_deg }.to_radians();
    let within = |kind: GazeKind, point: Vec3| off_forward(input.forward, eye, point) <= limit(kind);
    if input.aiming {
        return (GazeKind::Aim, Some(input.camera_eye + input.camera_aim * t.aim_point_m));
    }
    let interest = interests
        .iter()
        .map(|p| *p + Vec3::Y * t.poi_height_m)
        .filter(|p| {
            p.distance(eye) <= t.poi_range_m && off_forward(input.forward, eye, *p) <= t.poi_cone_deg.to_radians()
        })
        .min_by(|a, b| a.distance_squared(eye).total_cmp(&b.distance_squared(eye)));
    if let Some(point) = interest.filter(|p| within(GazeKind::Interest, *p)) {
        return (GazeKind::Interest, Some(point));
    }
    let camera_in_front = off_forward(input.forward, eye, input.camera_eye) <= t.camera_front_deg.to_radians();
    if camera_in_front {
        memory.stare_s += dt;
        if memory.stare_s <= t.camera_stare_s {
            return (GazeKind::Camera, Some(input.camera_eye));
        }
    } else {
        memory.stare_s = 0.0;
    }
    let aim_point = eye + input.camera_aim * t.follow_aim_point_m;
    let aim_off = off_forward(input.forward, eye, aim_point);
    if !camera_in_front && aim_off >= t.follow_aim_deg.to_radians() && within(GazeKind::FollowAim, aim_point) {
        return (GazeKind::FollowAim, Some(aim_point));
    }
    if input.moving {
        return (GazeKind::Ahead, Some(input.feet + input.forward * t.walk_fixation_m));
    }
    // Idle glances.
    if memory.glance_left_s > 0.0 {
        memory.glance_left_s -= dt;
        let direction = Quat::from_rotation_y(memory.glance_yaw) * input.forward;
        return (GazeKind::Glance, Some(eye + direction * t.glance_point_m));
    }
    memory.glance_in_s -= dt;
    if memory.glance_in_s <= 0.0 {
        let (every, dwell, side) = (t.glance_every_s, t.glance_dwell_s, t.glance_yaw_deg);
        memory.glance_in_s = every.0 + (every.1 - every.0) * memory.next_unit();
        memory.glance_left_s = dwell.0 + (dwell.1 - dwell.0) * memory.next_unit();
        let sign = if memory.next_unit() < 0.5 { -1.0 } else { 1.0 };
        memory.glance_yaw = sign * (side.0 + (side.1 - side.0) * memory.next_unit()).to_radians();
    }
    (GazeKind::Forward, None)
}

/// Pure: one frame of the rule: the wanted target through the latency, the half-life and the weight.
pub fn choose(input: &GazeInput, interests: &[Vec3], memory: &mut GazeMemory, t: &GazeTuning, dt: f32) -> GazeTarget {
    let (kind, point) = wanted(input, interests, memory, t, dt);
    if kind == memory.shown {
        memory.pending = None;
    } else {
        let waited = match memory.pending {
            Some((pending, waited)) if pending == kind => waited + dt,
            _ => 0.0,
        };
        if waited >= t.latency_s {
            memory.shown = kind;
            memory.pending = None;
        } else {
            memory.pending = Some((kind, waited));
        }
    }
    // While a new target waits, the head keeps its last point (the visor leads).
    let (kind, point) = if memory.shown == kind {
        memory.shown_point = point;
        (kind, point)
    } else {
        (memory.shown, memory.shown_point)
    };
    let half_life_s = match kind {
        GazeKind::Aim => t.aim_half_life_s,
        GazeKind::Interest | GazeKind::Camera | GazeKind::FollowAim => t.alert_half_life_s,
        GazeKind::Forward | GazeKind::Ahead | GazeKind::Glance => t.idle_half_life_s,
    };
    let weight = if input.aiming { 1.0 } else { 1.0 - ramp(input.speed, t.sprint_fade_mps) };
    GazeTarget { kind, point, half_life_s, weight }
}

/// Schedules [`update_gaze`] (after movement, while playing).
pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        update_gaze.in_set(GameSet::Logic).after(PlayerMovementSet).run_if(in_state(GameState::Playing)),
    );
}

type Interests<'w, 's> = Query<
    'w,
    's,
    &'static GlobalTransform,
    Or<(With<TeleportPad>, With<EnergySite>, With<ResourceNode>, With<RefineStation>)>,
>;

/// `GameSet::Logic`: every player's [`GazeTarget`].
pub fn update_gaze(
    time: Res<Time>,
    tuning: Res<CharacterTuning>,
    mut commands: Commands,
    mut players: Query<
        (Entity, &PlayerView, &PlayerVelocity, &CameraIntent, Option<&mut GazeMemory>, Option<&mut GazeTarget>),
        With<Player>,
    >,
    interests: Interests,
) {
    let points: Vec<Vec3> = interests.iter().map(GlobalTransform::translation).collect();
    for (player, view, velocity, intent, memory, target) in &mut players {
        let input = GazeInput {
            feet: view.feet,
            forward: view.forward,
            camera_eye: view.eye,
            camera_aim: view.aim,
            aiming: intent.aim,
            speed: velocity.0.with_y(0.0).length(),
            moving: velocity.0.with_y(0.0).length() > tuning.locomotion.idle_to_walk_mps.1,
        };
        let (Some(mut memory), Some(mut target)) = (memory, target) else {
            commands.entity(player).insert((GazeMemory::default(), GazeTarget::default()));
            continue;
        };
        let chosen = choose(&input, &points, &mut memory, &tuning.gaze, time.delta_secs());
        target.set_if_neq(chosen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> GazeInput {
        GazeInput {
            feet: Vec3::ZERO,
            forward: Vec3::NEG_Z,
            camera_eye: Vec3::new(0.0, 2.0, 4.0),
            camera_aim: Vec3::NEG_Z,
            aiming: false,
            speed: 0.0,
            moving: false,
        }
    }

    fn run(input: &GazeInput, interests: &[Vec3], memory: &mut GazeMemory, seconds: f32) -> GazeTarget {
        let t = GazeTuning::fallback();
        let mut out = GazeTarget::default();
        let steps = crate::utils::math::cast::f32_to_u32_saturating((seconds * 60.0).round());
        for _ in 0..steps {
            out = choose(input, interests, memory, &t, 1.0 / 60.0);
        }
        out
    }

    #[test]
    fn aiming_wins_and_comes_after_the_latency() {
        let mut memory = GazeMemory::default();
        let aim = GazeInput { aiming: true, ..input() };
        let first = run(&aim, &[], &mut memory, 0.05);
        assert_eq!(first.kind, GazeKind::Forward, "not yet: latency");
        let later = run(&aim, &[], &mut memory, 0.2);
        assert_eq!(later.kind, GazeKind::Aim);
        assert!((later.half_life_s - 0.06).abs() < 1e-6);
        let point = later.point.expect("aim point");
        assert!((point - Vec3::new(0.0, 2.0, -26.0)).length() < 1e-4);
    }

    #[test]
    fn points_of_interest_in_the_cone_and_range() {
        let mut memory = GazeMemory::default();
        let near = Vec3::new(3.0, 0.0, -8.0);
        let behind = Vec3::new(0.0, 0.0, 3.0);
        let far = Vec3::new(0.0, 0.0, -40.0);
        let out = run(&input(), &[behind, far, near], &mut memory, 0.3);
        assert_eq!(out.kind, GazeKind::Interest);
        assert!((out.point.expect("poi") - (near + Vec3::Y * 0.8)).length() < 1e-4);
        let none = run(&input(), &[behind, far], &mut GazeMemory::default(), 0.3);
        assert_ne!(none.kind, GazeKind::Interest);
    }

    #[test]
    fn a_camera_in_front_is_looked_at_then_left() {
        let mut memory = GazeMemory::default();
        let front = GazeInput { camera_eye: Vec3::new(0.5, 1.8, -3.0), camera_aim: Vec3::Z, ..input() };
        assert_eq!(run(&front, &[], &mut memory, 1.0).kind, GazeKind::Camera);
        assert_ne!(run(&front, &[], &mut memory, 2.0).kind, GazeKind::Camera, "no stare longer than 2.5 s");
    }

    #[test]
    fn walking_looks_ahead_and_sprinting_fades() {
        let mut memory = GazeMemory::default();
        let walk = GazeInput { speed: 4.0, moving: true, ..input() };
        let out = run(&walk, &[], &mut memory, 0.5);
        assert_eq!(out.kind, GazeKind::Ahead);
        assert!((out.point.expect("ahead") - Vec3::new(0.0, 0.0, -6.0)).length() < 1e-4);
        crate::utils::testing::assert_exact_eq!(out.weight, 1.0);
        let sprint = GazeInput { speed: 7.0, moving: true, ..input() };
        crate::utils::testing::assert_exact_eq!(run(&sprint, &[], &mut memory, 0.1).weight, 0.0);
    }

    #[test]
    fn following_the_camera_and_the_release_limit() {
        let mut memory = GazeMemory::default();
        // Camera behind, looking 45 degrees left of the body's forward: the head follows.
        let left = Quat::from_rotation_y(45f32.to_radians()) * Vec3::NEG_Z;
        let look = GazeInput { camera_aim: left, ..input() };
        assert_eq!(run(&look, &[], &mut memory, 0.3).kind, GazeKind::FollowAim);
        // Swung to 100 degrees (beyond release 90): dropped.
        let back = Quat::from_rotation_y(100f32.to_radians()) * Vec3::NEG_Z;
        let out = run(&GazeInput { camera_aim: back, ..input() }, &[], &mut memory, 0.3);
        assert_ne!(out.kind, GazeKind::FollowAim);
    }

    #[test]
    fn idle_glances_happen_and_end() {
        let mut memory = GazeMemory::default();
        let t = GazeTuning::fallback();
        let mut glances = 0;
        let mut last = GazeKind::Forward;
        for _ in 0..(60 * 30) {
            let out = choose(&input(), &[], &mut memory, &t, 1.0 / 60.0);
            if out.kind == GazeKind::Glance && last != GazeKind::Glance {
                glances += 1;
            }
            last = out.kind;
        }
        // Every 3-8 s over 30 s: 3 to 10 glances.
        assert!((3..=10).contains(&glances), "{glances}");
    }
}
