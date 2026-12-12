//! Traversal messages (`Design/Research/04_traversal_and_climbing.md` s7.4). Facts only: the moves are started
//! by the rules in `logic/player` (`traversal.rs` mantles, `climb.rs` climbing and stamina, `slide.rs` slides)
//! from the context jump and the stick, not by orders.

use bevy::prelude::*;

use crate::sdk::physics::climb::SurfaceKind;

/// Which move carried the body over a ledge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MantleKind {
    /// 0.3-0.6 m: walking into it steps up.
    StepUp,
    /// 0.6-1.2 m: Jump mantles with the hands.
    Low,
    /// 1.2-2.2 m: Jump mantles high (heavy, slower).
    High,
    /// Climbing, the hands reached a walkable top.
    ClimbOver,
}

/// Fact: a mantle (or step-up) started; the ledge top was `height_m` above the feet.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct MantleStarted {
    pub player: Entity,
    pub kind: MantleKind,
    pub height_m: f32,
}

/// Fact: the move ended with the body handed back to the controller on the top.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct MantleFinished {
    pub player: Entity,
    pub kind: MantleKind,
}

/// Why a climb ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClimbEndReason {
    /// Over the top (a `ClimbOver` mantle follows).
    TopOut,
    /// Climbed down onto walkable ground.
    Ground,
    /// Crouch: let go.
    LetGo,
    /// Jump: pushed off backward.
    JumpOff,
    /// Out of stamina (after the slip).
    Exhausted,
    /// The wall ended (edge, hole) with no top to climb over.
    SurfaceLost,
}

/// Fact: the player grabbed a wall (`surface`: its tag, `None` when untagged and steep enough).
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct ClimbStarted {
    pub player: Entity,
    pub surface: Option<SurfaceKind>,
    pub wall_deg: f32,
}

/// Fact: the player left the wall.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClimbFinished {
    pub player: Entity,
    pub reason: ClimbEndReason,
}

/// Fact: stamina ran out (once per crossing).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaminaDepleted {
    pub player: Entity,
}

/// Fact: after running out, stamina is back to `stamina.start_min` (climbing possible again).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaminaRecovered {
    pub player: Entity,
}

/// Fact: the player started sliding down ground steeper than the walkable angle.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct SlideStarted {
    pub player: Entity,
    pub slope_deg: f32,
}

/// Fact: the slide ended (flatter ground for a moment, or a climb / mantle took over).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlideFinished {
    pub player: Entity,
}
