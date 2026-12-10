//! Terrain built during a loading screen (loading stage kind `TerrainBuild`).
//!
//! The stage start inserts a [`TerrainBuildGate`] on the stage entity and, when a region is loaded, the
//! [`GroundPrebuildRequested`] resource (no region, e.g. an invalid catalog skipped into the fallback level =
//! nothing to build: the stage completes at once); the region scene answers it by spawning the target region's ground root with
//! [`PrebuiltGround`] (the normal `TerrainDesc` build then runs while the loading screen shows). The loading
//! runner follows the root with [`TerrainBuildGate::observe`]: progress from [`TerrainBuildProgress`] (each
//! change resets the stall timer), done on `TerrainReady`, and a failed build also completes the stage
//! (the arrival then falls back to the placeholder ground as before). On arrival the scene reuses the root
//! instead of spawning a second one, so the player is placed on ready ground at once.

use bevy::prelude::*;

use super::TerrainFailed;
use super::desc::{TerrainBuildProgress, TerrainReady};
use crate::utils::math::cast::u32_to_f32;

/// Asks the scene to spawn the ground of the region being loaded (removed when answered).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroundPrebuildRequested;

/// On a ground root spawned during loading, before its region is entered.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct PrebuiltGround {
    /// The region id (as text: `sdk::world` ids are not needed here).
    pub region: String,
}

/// On a `TerrainBuild` loading stage: what it has seen of the build.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct TerrainBuildGate {
    /// The region whose ground is built; `None` = nothing to build (no region is loaded, e.g. an invalid
    /// catalog skipped into the fallback level): the stage completes at once.
    pub region: Option<String>,
    pub started_at_secs: f32,
    /// Meshes ready at the last observation (progress changes reset the stall timer).
    pub last_ready: u32,
    /// When the build last moved (or the gate started).
    pub last_change_secs: f32,
}

/// What the build looks like this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GateState {
    /// No prebuilt root yet (the scene answers the request next frame).
    Waiting,
    /// No region is loaded: nothing to build.
    Nothing,
    /// Building: fraction 0..1, and whether it moved since the last observation.
    Building {
        fraction: f32,
        moved: bool,
    },
    Ready,
    Failed,
}

impl TerrainBuildGate {
    /// A gate following the ground of `region` (`None` = nothing to build).
    pub fn new(region: Option<String>, now_secs: f32) -> Self {
        Self { region, started_at_secs: now_secs, last_ready: 0, last_change_secs: now_secs }
    }

    /// Pure-ish: the state of the region's prebuilt root (`None` = none spawned yet) at `now_secs`.
    pub fn observe(&mut self, root: Option<(Option<&TerrainBuildProgress>, bool, bool)>, now_secs: f32) -> GateState {
        if self.region.is_none() {
            return GateState::Nothing;
        }
        let Some((progress, ready, failed)) = root else { return GateState::Waiting };
        if failed {
            return GateState::Failed;
        }
        if ready {
            return GateState::Ready;
        }
        let Some(progress) = progress else { return GateState::Building { fraction: 0.0, moved: false } };
        let total = u32_to_f32(progress.meshes_total.max(1));
        let collider = if progress.collider_ready { 1.0 } else { 0.0 };
        // Meshes 90 %, collider 10 %.
        let fraction = (u32_to_f32(progress.meshes_ready) / total * 0.9 + collider * 0.1).clamp(0.0, 1.0);
        let moved = progress.meshes_ready != self.last_ready;
        self.last_ready = progress.meshes_ready;
        if moved {
            self.last_change_secs = now_secs;
        }
        GateState::Building { fraction, moved }
    }
}

/// Read access to every prebuilt root, for the loading runner.
#[derive(bevy::ecs::system::SystemParam)]
pub struct PrebuiltRoots<'w, 's> {
    roots: Query<
        'w,
        's,
        (&'static PrebuiltGround, Option<&'static TerrainBuildProgress>, Has<TerrainReady>, Has<TerrainFailed>),
    >,
}

impl PrebuiltRoots<'_, '_> {
    /// The status of `region`'s prebuilt root (a stale root of another region never counts), as
    /// [`TerrainBuildGate::observe`] wants it.
    pub fn status(&self, region: Option<&str>) -> Option<(Option<&TerrainBuildProgress>, bool, bool)> {
        let region = region?;
        self.roots
            .iter()
            .find(|(ground, ..)| ground.region == region)
            .map(|(_, progress, ready, failed)| (progress, ready, failed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_follows_the_build() {
        assert_eq!(TerrainBuildGate::new(None, 0.0).observe(None, 1.0), GateState::Nothing, "no region: done at once");
        let mut gate = TerrainBuildGate::new(Some("valley".to_owned()), 0.0);
        assert_eq!(gate.observe(None, 1.0), GateState::Waiting);
        let mut progress = TerrainBuildProgress { meshes_total: 100, meshes_ready: 50, collider_ready: false };
        match gate.observe(Some((Some(&progress), false, false)), 2.0) {
            GateState::Building { fraction, moved } => assert!((fraction - 0.45).abs() < 1e-6 && moved),
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            gate.observe(Some((Some(&progress), false, false)), 2.0),
            GateState::Building { moved: false, .. }
        ));
        assert!((gate.last_change_secs - 2.0).abs() < 1e-6, "the first observation moved it");
        progress.meshes_ready = 100;
        progress.collider_ready = true;
        assert!(
            matches!(gate.observe(Some((Some(&progress), false, false)), 2.0), GateState::Building { fraction, .. } if (fraction - 1.0).abs() < 1e-6)
        );
        assert_eq!(gate.observe(Some((Some(&progress), true, false)), 3.0), GateState::Ready);
        assert_eq!(gate.observe(Some((None, false, true)), 4.0), GateState::Failed);
    }
}
