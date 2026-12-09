//! The brain: [`VirtualCamera`]s (a mode, its state, a priority, an optional blend-in) and the
//! [`CameraBrain`] on the real camera, which shows the highest-priority enabled virtual camera, blends
//! when that changes (duration + ease from `camera.ron`, or the camera's own blend-in), and cuts on
//! request (no blend, springs reset, TAA history reset, a short settle without follow lag).
//!
//! Everything here is plain data + pure functions; `systems.rs` calls them. The brain writes what
//! happened into [`BrainReport`]; `logic/camera` turns that into facts (`CameraModeChanged`,
//! `CameraCutHappened`, `CameraBlendFinished`).

use bevy::prelude::*;

use super::config::BlendTuning;
use super::modes::{CameraMode, CameraModeKind, ModeOutput};
use super::modifiers::{RigState, RigStep};
use super::pose::{CameraPose, RigFrame, blend_poses};
use crate::sdk::animation::timeline::Ease;

/// How a virtual camera blends in when it becomes live.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlendSpec {
    pub duration_s: f32,
    pub ease: Ease,
}

impl BlendSpec {
    /// The default blend of `camera.ron`.
    pub fn from_tuning(tuning: &BlendTuning) -> Self {
        Self { duration_s: tuning.default_s, ease: tuning.curve }
    }
}

/// A virtual camera: one candidate view for a brain.
#[derive(Component, Debug, Clone)]
pub struct VirtualCamera {
    /// The real camera (brain) this candidate belongs to.
    pub brain: Entity,
    pub mode: CameraMode,
    /// Higher wins.
    pub priority: i32,
    /// Only enabled cameras compete.
    pub enabled: bool,
    /// Overrides the default blend when this camera becomes live.
    pub blend_in: Option<BlendSpec>,
    /// Modifier state (springs, boom).
    pub rig: RigState,
    /// This frame's mode output (Solve stage).
    pub solved: Option<ModeOutput>,
    /// This frame's smoothed frame (Modify stage).
    pub frame: Option<RigFrame>,
    /// This frame's result (Collide stage), `None` before the first solve.
    pub step: Option<RigStep>,
    /// Snap (no smoothing) on the next frame: set by take-overs and cuts.
    pub snap_next: bool,
}

impl VirtualCamera {
    pub fn new(brain: Entity, mode: CameraMode, priority: i32, enabled: bool) -> Self {
        Self {
            brain,
            mode,
            priority,
            enabled,
            blend_in: None,
            rig: RigState::default(),
            solved: None,
            frame: None,
            step: None,
            snap_next: true,
        }
    }

    pub fn with_blend_in(mut self, blend: BlendSpec) -> Self {
        self.blend_in = Some(blend);
        self
    }

    pub fn kind(&self) -> CameraModeKind {
        self.mode.kind()
    }
}

/// One candidate as the brain sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    pub entity: Entity,
    pub priority: i32,
    pub enabled: bool,
}

/// Pure: the live camera: highest priority among the enabled ones; on a tie the current live one stays,
/// otherwise the lowest entity index (deterministic).
pub fn pick_live(candidates: &[Candidate], current: Option<Entity>) -> Option<Entity> {
    let best = candidates.iter().filter(|c| c.enabled).map(|c| c.priority).max()?;
    let tied: Vec<Entity> = candidates.iter().filter(|c| c.enabled && c.priority == best).map(|c| c.entity).collect();
    if let Some(current) = current
        && tied.contains(&current)
    {
        return Some(current);
    }
    tied.into_iter().min_by_key(|entity| (entity.index_u32(), entity.to_bits()))
}

/// A blend in progress.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveBlend {
    /// The camera blended away from (still solved while it exists), and its last pose.
    pub from: Option<Entity>,
    pub from_pose: CameraPose,
    pub elapsed_s: f32,
    pub spec: BlendSpec,
}

/// What the brain did this frame (read by `logic/camera`, cleared each frame).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BrainReport {
    /// The live camera changed: (previous kind, new kind).
    pub live_changed: Option<(Option<CameraModeKind>, CameraModeKind)>,
    /// A cut happened.
    pub cut: bool,
    /// A blend reached its end (the kind now fully shown).
    pub blend_finished: Option<CameraModeKind>,
}

/// The brain of one real camera.
#[derive(Component, Debug, Clone, Default)]
pub struct CameraBrain {
    /// The live virtual camera.
    pub live: Option<Entity>,
    pub live_kind: Option<CameraModeKind>,
    pub blend: Option<ActiveBlend>,
    /// Set by `CameraCutRequested` (and travel): the next frame cuts.
    pub cut_requested: bool,
    /// Seconds of post-cut settle left (springs snap each frame).
    pub settle_s: f32,
    /// The last output pose (base, before effects). Kept while paused.
    pub output: Option<CameraPose>,
    /// A cut happened and the TAA history still has to be thrown away (consumed by the Apply stage).
    pub taa_reset_pending: bool,
    pub report: BrainReport,
}

/// What [`CameraBrain::select`] decided.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Selection {
    /// The new live camera must take over the previous view (`CameraMode::take_over`) and snap.
    pub take_over: Option<Entity>,
    /// Cut this frame: every candidate snaps, TAA history is reset.
    pub cut: bool,
}

impl CameraBrain {
    /// Pure apart from `self`: picks the live camera for this frame. Call before solving.
    /// `kind_of` gives the mode kind of a candidate.
    pub fn select(
        &mut self,
        candidates: &[Candidate],
        kind_of: &dyn Fn(Entity) -> Option<CameraModeKind>,
        default_blend: BlendSpec,
        blend_in_of: &dyn Fn(Entity) -> Option<BlendSpec>,
        settle_s: f32,
        dt: f32,
    ) -> Selection {
        self.report = BrainReport::default();
        let mut selection = Selection::default();
        let next = pick_live(candidates, self.live);
        let cut = std::mem::take(&mut self.cut_requested);
        if next != self.live {
            if let Some(entity) = next {
                let kind = kind_of(entity);
                if let Some(kind) = kind {
                    self.report.live_changed = Some((self.live_kind, kind));
                }
                // Blend from what was shown, unless this is the first camera or a cut.
                let spec = blend_in_of(entity).unwrap_or(default_blend);
                // Switching again mid-blend: blend from the frozen blended pose (what is on screen),
                // not from the half-shown camera, or the view would jump.
                let from = if self.blend.is_some() { None } else { self.live };
                self.blend = match (self.output, cut) {
                    (Some(from_pose), false) if spec.duration_s > 0.0 => {
                        Some(ActiveBlend { from, from_pose, elapsed_s: 0.0, spec })
                    }
                    _ => None,
                };
                selection.take_over = Some(entity);
                self.live_kind = kind;
            } else {
                self.blend = None;
                self.live_kind = None;
            }
            self.live = next;
        }
        if cut {
            self.blend = None;
            self.settle_s = settle_s.max(0.0);
            self.report.cut = true;
            self.taa_reset_pending = true;
            selection.cut = true;
        } else {
            self.settle_s = (self.settle_s - dt.max(0.0)).max(0.0);
        }
        selection
    }

    /// True while the post-cut settle runs (springs snap).
    pub fn settling(&self) -> bool {
        self.settle_s > 0.0
    }

    /// Pure apart from `self`: the output pose from the live camera's pose and the blend source's pose
    /// (`None` if it is gone: its last pose is used). Advances the blend by `dt`.
    pub fn blend_output(
        &mut self,
        live_pose: Option<CameraPose>,
        from_pose_now: Option<CameraPose>,
        dt: f32,
    ) -> Option<CameraPose> {
        let Some(live_pose) = live_pose.filter(CameraPose::is_finite) else {
            // No live camera, or a broken pose: keep showing the last good one.
            return self.output;
        };
        let output = match self.blend.as_mut() {
            Some(blend) => {
                // A live source keeps moving; a frozen snapshot (`from: None`) stays as it was.
                if let (Some(_), Some(pose)) = (blend.from, from_pose_now.filter(CameraPose::is_finite)) {
                    blend.from_pose = pose;
                }
                blend.elapsed_s += dt.max(0.0);
                let t = if blend.spec.duration_s > 0.0 { blend.elapsed_s / blend.spec.duration_s } else { 1.0 };
                if t >= 1.0 {
                    self.blend = None;
                    self.report.blend_finished = self.live_kind;
                    live_pose
                } else {
                    blend_poses(&blend.from_pose, &live_pose, t, blend.spec.ease)
                }
            }
            None => live_pose,
        };
        self.output = Some(output);
        self.output
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn entity(index: u32) -> Entity {
        Entity::from_raw_u32(index).unwrap_or(Entity::PLACEHOLDER)
    }

    fn spec() -> BlendSpec {
        BlendSpec { duration_s: 0.4, ease: Ease::CubicInOut }
    }

    fn kind(e: Entity) -> CameraModeKind {
        if e == entity(1) { CameraModeKind::ThirdPersonOrbit } else { CameraModeKind::Aim }
    }

    #[test]
    fn priorities_and_ties() {
        let a = Candidate { entity: entity(1), priority: 10, enabled: true };
        let b = Candidate { entity: entity(2), priority: 20, enabled: false };
        assert_eq!(pick_live(&[a, b], None), Some(entity(1)), "disabled cameras do not compete");
        let b = Candidate { enabled: true, ..b };
        assert_eq!(pick_live(&[a, b], Some(entity(1))), Some(entity(2)), "higher priority wins");
        let c = Candidate { entity: entity(3), priority: 20, enabled: true };
        assert_eq!(pick_live(&[a, b, c], Some(entity(3))), Some(entity(3)), "a tie keeps the live one");
        assert_eq!(pick_live(&[c, b, a], None), Some(entity(2)), "else the lowest entity");
        assert_eq!(pick_live(&[], None), None);
    }

    #[test]
    fn change_blends_then_reports_finished() {
        let mut brain = CameraBrain::default();
        let orbit = Candidate { entity: entity(1), priority: 10, enabled: true };
        let aim = Candidate { entity: entity(2), priority: 20, enabled: false };
        let first = brain.select(&[orbit, aim], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.016);
        assert_eq!(first.take_over, Some(entity(1)));
        assert_eq!(brain.report.live_changed, Some((None, CameraModeKind::ThirdPersonOrbit)));
        assert!(brain.blend.is_none(), "nothing to blend from");
        let a = CameraPose::default();
        brain.blend_output(Some(a), None, 0.016);

        let aim = Candidate { enabled: true, ..aim };
        let s = brain.select(&[orbit, aim], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.016);
        assert_eq!(s.take_over, Some(entity(2)));
        assert_eq!(brain.report.live_changed, Some((Some(CameraModeKind::ThirdPersonOrbit), CameraModeKind::Aim)));
        let b = CameraPose { position: Vec3::new(1.0, 0.0, 0.0), ..default() };
        let mid = brain.blend_output(Some(b), Some(a), 0.2).expect("pose");
        assert!(mid.position.x > 0.0 && mid.position.x < 1.0, "blending");
        assert_eq!(brain.report.blend_finished, None);
        brain.select(&[orbit, aim], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.016);
        let end = brain.blend_output(Some(b), Some(a), 0.3).expect("pose");
        assert_eq!(end, b);
        assert_eq!(brain.report.blend_finished, Some(CameraModeKind::Aim));
        assert!(brain.blend.is_none());
    }

    #[test]
    fn cut_skips_the_blend_and_settles() {
        let mut brain = CameraBrain::default();
        let orbit = Candidate { entity: entity(1), priority: 10, enabled: true };
        brain.select(&[orbit], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.016);
        brain.blend_output(Some(CameraPose::default()), None, 0.016);
        brain.cut_requested = true;
        let aim = Candidate { entity: entity(2), priority: 20, enabled: true };
        let s = brain.select(&[orbit, aim], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.016);
        assert!(s.cut && brain.report.cut && brain.blend.is_none());
        assert!(brain.settling());
        let target = CameraPose { position: Vec3::splat(9.0), ..default() };
        assert_eq!(brain.blend_output(Some(target), None, 0.016), Some(target), "cut = instant");
        brain.select(&[orbit, aim], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.3);
        assert!(!brain.settling() && !brain.report.cut, "settled, one report per cut");
    }

    #[test]
    fn blend_in_override_and_no_live_keeps_the_last_pose() {
        let mut brain = CameraBrain::default();
        let orbit = Candidate { entity: entity(1), priority: 10, enabled: true };
        brain.select(&[orbit], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.016);
        brain.blend_output(Some(CameraPose::default()), None, 0.016);
        let aim = Candidate { entity: entity(2), priority: 20, enabled: true };
        let instant = BlendSpec { duration_s: 0.0, ease: Ease::Linear };
        brain.select(&[orbit, aim], &|e| Some(kind(e)), spec(), &|e| (e == entity(2)).then_some(instant), 0.25, 0.016);
        assert!(brain.blend.is_none(), "zero-length blend-in = cut-like switch");
        let last = brain.output;
        assert_eq!(brain.blend_output(None, None, 0.016), last, "no live camera: hold the last pose");
        brain.select(&[], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.016);
        assert_eq!(brain.live, None);
        assert_eq!(brain.output, last);
    }

    #[test]
    fn switching_again_mid_blend_does_not_jump() {
        let mut brain = CameraBrain::default();
        let orbit = Candidate { entity: entity(1), priority: 10, enabled: true };
        let aim = Candidate { entity: entity(2), priority: 20, enabled: true };
        let a = CameraPose::default();
        let b = CameraPose { position: Vec3::new(2.0, 0.0, 0.0), fov_deg: 48.0, ..default() };
        brain.select(&[orbit], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.016);
        brain.blend_output(Some(a), None, 0.016);
        // Orbit -> aim, half way.
        brain.select(&[orbit, aim], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.016);
        let mid = brain.blend_output(Some(b), Some(a), 0.2).expect("pose");
        // Aim released: back to the orbit. The next frame starts from what was on screen.
        let aim_off = Candidate { enabled: false, ..aim };
        brain.select(&[orbit, aim_off], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.016);
        assert_eq!(brain.blend.map(|blend| blend.from), Some(None), "frozen source");
        let next = brain.blend_output(Some(a), Some(b), 0.016).expect("pose");
        assert!((next.position - mid.position).length() < 0.05, "no jump: {} -> {}", mid.position, next.position);
        assert!((next.fov_deg - mid.fov_deg).abs() < 0.5);
    }

    #[test]
    fn a_broken_live_pose_keeps_the_last_good_one() {
        let mut brain = CameraBrain::default();
        let orbit = Candidate { entity: entity(1), priority: 10, enabled: true };
        brain.select(&[orbit], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.016);
        let good = brain.blend_output(Some(CameraPose::default()), None, 0.016);
        let bad = CameraPose { position: Vec3::splat(f32::NAN), ..default() };
        assert_eq!(brain.blend_output(Some(bad), None, 0.016), good);
    }

    proptest! {
        #[test]
        fn blends_have_no_jumps(steps in proptest::collection::vec(0.001f32..0.05, 1..60), x in -10.0f32..10.0) {
            let mut brain = CameraBrain::default();
            let orbit = Candidate { entity: entity(1), priority: 10, enabled: true };
            let aim = Candidate { entity: entity(2), priority: 20, enabled: true };
            brain.select(&[orbit], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.016);
            let a = CameraPose::default();
            let b = CameraPose { position: Vec3::new(x, 1.0, 2.0), ..default() };
            let mut last = brain.blend_output(Some(a), None, 0.016).expect("pose");
            brain.select(&[orbit, aim], &|e| Some(kind(e)), spec(), &|_| None, 0.25, 0.016);
            for dt in steps {
                let pose = brain.blend_output(Some(b), Some(a), dt).expect("pose");
                prop_assert!(pose.is_finite());
                // Cubic in-out peaks at 3x the linear rate (slope 12 t^2 at t = 0.5).
                let limit = (b.position - a.position).length() * 3.0 * dt / spec().duration_s + 1e-3;
                prop_assert!((pose.position - last.position).length() <= limit);
                last = pose;
            }
        }
    }
}
