//! Traversal messages (`Design/Research/04_traversal_and_climbing.md` s7.4). Facts only for now: the moves are
//! started by the traversal rule (`logic/player/traversal.rs`) from the context jump, not by orders.

use bevy::prelude::*;

/// Which move carried the body over a ledge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MantleKind {
    /// 0.3-0.6 m: walking into it steps up.
    StepUp,
    /// 0.6-1.2 m: Jump mantles with the hands.
    Low,
    /// 1.2-2.2 m: Jump mantles high (heavy, slower).
    High,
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
