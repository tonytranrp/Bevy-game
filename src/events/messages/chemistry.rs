//! Gathering and refining.
//!
//! Orders (one handler each): `GatherRequested` -> `logic::chemistry::gather::handle_gather_requests`,
//! `RefineRequested` -> `logic::chemistry::refine::handle_refine_requests`.
//! Facts: everything else. Node depletion and respawn are entity triggers (`events/triggers/world.rs`).

use bevy::prelude::*;

pub use crate::sdk::world::config::ItemAmount;
pub use crate::sdk::world::{ItemId, NodeId, RecipeId, StationId};

/// Order: `gatherer` takes from the resource node entity `node`.
#[derive(Message, Debug, Clone, Copy)]
pub struct GatherRequested {
    pub node: Entity,
    pub gatherer: Entity,
}

/// Why a gather order was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GatherRefusal {
    /// `node` is not a resource node.
    UnknownNode,
    /// The node kind has no tuning (invalid `recipes.ron`).
    NoTuning,
    /// The node is empty and waits for its respawn.
    Depleted,
    /// The gatherer has no position or is further than the gather range.
    OutOfRange,
    /// The inventory cannot hold any more of the item.
    InventoryFull,
}

impl std::fmt::Display for GatherRefusal {
    /// Short player-facing text (sentence case, no trailing period).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::UnknownNode => "there is nothing to gather here",
            Self::NoTuning => "the node has no tuning data",
            Self::Depleted => "it is empty for now",
            Self::OutOfRange => "it is too far away",
            Self::InventoryFull => "the inventory is full",
        })
    }
}

/// Fact: a gather order was refused; nothing changed.
#[derive(Message, Debug, Clone, Copy)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct GatherRefused {
    pub node: Entity,
    pub reason: GatherRefusal,
}

/// Fact: items went from a node into the inventory.
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct ResourceGathered {
    pub node: NodeId,
    pub item: ItemId,
    pub amount: u32,
}

/// Order: run `recipe` on the refining station entity `station`.
#[derive(Message, Debug, Clone)]
pub struct RefineRequested {
    pub station: Entity,
    pub recipe: RecipeId,
}

/// Why a refine order was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefineRefusal {
    /// `station` is not a refining station.
    UnknownStation,
    /// No such recipe.
    UnknownRecipe,
    /// The recipe needs another station kind.
    WrongStation,
    /// The station is already running a job.
    StationBusy,
    /// The inventory lacks an input.
    MissingInputs,
    /// The outputs would not fit in the inventory.
    NoSpace,
}

impl std::fmt::Display for RefineRefusal {
    /// Short player-facing text (sentence case, no trailing period).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::UnknownStation => "there is no such station",
            Self::UnknownRecipe => "the recipe is unknown",
            Self::WrongStation => "this recipe needs another station",
            Self::StationBusy => "the station is busy",
            Self::MissingInputs => "the ingredients are missing",
            Self::NoSpace => "there is no room for the products",
        })
    }
}

/// Fact: a refine order was refused; nothing changed.
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct RefineRefused {
    pub station: Entity,
    pub recipe: RecipeId,
    pub reason: RefineRefusal,
}

/// Fact: a job started; its inputs are consumed and its outputs' space is reserved.
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct RefineStarted {
    pub station: StationId,
    pub recipe: RecipeId,
    pub secs: f32,
}

/// Fact: a job finished; its outputs are in the inventory.
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct RefineCompleted {
    pub station: StationId,
    pub recipe: RecipeId,
    pub outputs: Vec<ItemAmount>,
}

/// Fact: an item count changed (gather, refine, repair, refuel, load).
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct InventoryChanged {
    pub item: ItemId,
    /// The new count.
    pub count: u32,
    /// Signed change.
    pub delta: i64,
}
