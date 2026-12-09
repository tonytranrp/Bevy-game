//! Chemistry data, from `assets/config/recipes.ron` (embedded): items and their stack limits, resource node
//! kinds, refining station kinds, recipes and the gather range. Rules live in `logic/chemistry`.
//! Fallback: no items, nodes or recipes (every gather and refine order is refused).

use std::collections::HashSet;

use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::ids::{ItemId, NodeKindId, RecipeId, StationKindId};
use crate::sdk::world::validate::{WorldDataError, check_ascii, check_positive, check_unique};

const RECIPES_RON: &str = include_str!("../../../../assets/config/recipes.ron");

/// An amount of one item.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ItemAmount {
    pub item: ItemId,
    pub amount: u32,
}

/// Everything about gathering and refining.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct ChemistryConfig {
    /// Schema version (1).
    pub version: u32,
    /// Largest distance between the gatherer and a node (m).
    pub gather_range_m: f32,
    pub items: Vec<ItemSpec>,
    pub node_kinds: Vec<NodeKindSpec>,
    pub station_kinds: Vec<StationKindSpec>,
    pub recipes: Vec<RecipeSpec>,
}

/// An inventory item.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ItemSpec {
    pub id: ItemId,
    /// Printable ASCII.
    pub display_name: String,
    /// Chemical formula for the UI, e.g. `SiO2` (printable ASCII, may be empty).
    #[serde(default)]
    pub formula: String,
    /// Most of this item the inventory can hold.
    pub max_stack: u32,
}

/// A kind of gatherable node.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NodeKindSpec {
    pub id: NodeKindId,
    /// Printable ASCII.
    pub display_name: String,
    /// What gathering yields.
    pub item: ItemId,
    /// Units in a full node.
    pub capacity: u32,
    /// Units taken per gather order (the last gather takes what is left).
    pub per_gather: u32,
    /// Game seconds from depletion until the node is full again.
    pub respawn_secs: f32,
}

/// A kind of refining station.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct StationKindSpec {
    pub id: StationKindId,
    /// Printable ASCII.
    pub display_name: String,
}

/// A refining recipe.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RecipeSpec {
    pub id: RecipeId,
    /// Printable ASCII.
    pub display_name: String,
    /// The reaction for the UI, e.g. "2 H2O -> 2 H2 + O2". Printable ASCII.
    pub equation: String,
    /// The station kind that runs it.
    pub station: StationKindId,
    pub inputs: Vec<ItemAmount>,
    pub outputs: Vec<ItemAmount>,
    /// Game seconds the job takes.
    pub duration_secs: f32,
}

impl ChemistryConfig {
    /// An item by id.
    pub fn item(&self, id: &ItemId) -> Option<&ItemSpec> {
        self.items.iter().find(|item| item.id == *id)
    }

    /// A node kind by id.
    pub fn node_kind(&self, id: &NodeKindId) -> Option<&NodeKindSpec> {
        self.node_kinds.iter().find(|kind| kind.id == *id)
    }

    /// A station kind by id.
    pub fn station_kind(&self, id: &StationKindId) -> Option<&StationKindSpec> {
        self.station_kinds.iter().find(|kind| kind.id == *id)
    }

    /// A recipe by id.
    pub fn recipe(&self, id: &RecipeId) -> Option<&RecipeSpec> {
        self.recipes.iter().find(|recipe| recipe.id == *id)
    }

    /// Unknown item references in `amounts`, as errors from `from`.
    pub fn check_items(&self, amounts: &[ItemAmount], from: &str) -> Vec<WorldDataError> {
        amounts
            .iter()
            .filter(|amount| self.item(&amount.item).is_none())
            .map(|amount| WorldDataError::UnknownRef {
                what: "item",
                id: amount.item.to_string(),
                from: from.to_owned(),
            })
            .collect()
    }
}

impl EmbeddedData for ChemistryConfig {
    const NAME: &'static str = "chemistry config (assets/config/recipes.ron)";
    const VERSION: u32 = 1;

    fn embedded_text() -> &'static str {
        RECIPES_RON
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn validate(&self) -> Vec<WorldDataError> {
        let mut errors = Vec::new();
        check_positive(&mut errors, "gather_range_m", self.gather_range_m);
        check_unique(&mut errors, "item", self.items.iter().map(|item| item.id.as_str()));
        check_unique(&mut errors, "node kind", self.node_kinds.iter().map(|kind| kind.id.as_str()));
        check_unique(&mut errors, "station kind", self.station_kinds.iter().map(|kind| kind.id.as_str()));
        check_unique(&mut errors, "recipe", self.recipes.iter().map(|recipe| recipe.id.as_str()));

        for item in &self.items {
            check_ascii(&mut errors, &item.display_name, false);
            check_ascii(&mut errors, &item.formula, true);
            if item.max_stack == 0 {
                errors.push(WorldDataError::BadNumber { what: format!("item {} max_stack", item.id) });
            }
        }
        for kind in &self.node_kinds {
            let from = format!("node kind {}", kind.id);
            check_ascii(&mut errors, &kind.display_name, false);
            errors.extend(self.check_items(&[ItemAmount { item: kind.item.clone(), amount: 1 }], &from));
            if kind.capacity == 0 || kind.per_gather == 0 || kind.per_gather > kind.capacity {
                errors.push(WorldDataError::BadNumber { what: format!("{from} capacity / per_gather") });
            }
            check_positive(&mut errors, &format!("{from} respawn_secs"), kind.respawn_secs);
        }
        for kind in &self.station_kinds {
            check_ascii(&mut errors, &kind.display_name, false);
        }
        for recipe in &self.recipes {
            errors.extend(self.validate_recipe(recipe));
        }
        errors
    }

    fn fallback() -> Option<Self> {
        Some(Self {
            version: Self::VERSION,
            gather_range_m: 0.0,
            items: Vec::new(),
            node_kinds: Vec::new(),
            station_kinds: Vec::new(),
            recipes: Vec::new(),
        })
    }
}

impl ChemistryConfig {
    fn validate_recipe(&self, recipe: &RecipeSpec) -> Vec<WorldDataError> {
        let mut errors = Vec::new();
        let from = format!("recipe {}", recipe.id);
        check_ascii(&mut errors, &recipe.display_name, false);
        check_ascii(&mut errors, &recipe.equation, false);
        if self.station_kind(&recipe.station).is_none() {
            errors.push(WorldDataError::UnknownRef {
                what: "station kind",
                id: recipe.station.to_string(),
                from: from.clone(),
            });
        }
        if recipe.inputs.is_empty() || recipe.outputs.is_empty() {
            errors.push(WorldDataError::Empty { what: "recipe inputs / outputs" });
        }
        errors.extend(self.check_items(&recipe.inputs, &from));
        errors.extend(self.check_items(&recipe.outputs, &from));
        for list in [&recipe.inputs, &recipe.outputs] {
            let mut seen = HashSet::new();
            for amount in list {
                if amount.amount == 0 || !seen.insert(amount.item.as_str()) {
                    errors.push(WorldDataError::BadNumber { what: format!("{from} amount of {}", amount.item) });
                }
            }
        }
        // An output larger than its stack limit could never fit.
        for output in &recipe.outputs {
            if self.item(&output.item).is_some_and(|item| output.amount > item.max_stack) {
                errors.push(WorldDataError::BadNumber {
                    what: format!("{from} output {} exceeds max_stack", output.item),
                });
            }
        }
        check_positive(&mut errors, &format!("{from} duration_secs"), recipe.duration_secs);
        errors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> ChemistryConfig {
        ChemistryConfig::embedded().expect("shipped recipes.ron is valid")
    }

    #[test]
    fn shipped_recipes_parse_and_validate() {
        let config = shipped();
        for id in [
            "electrolysis",
            "calcination",
            "clinker",
            "cement_compound",
            "charcoal",
            "silicon",
            "copper_smelting",
            "copper_wire",
        ] {
            assert!(config.recipe(&RecipeId::new(id).expect("id")).is_some(), "recipe {id} missing");
        }
        let electrolysis = config.recipe(&RecipeId::new("electrolysis").expect("id")).expect("electrolysis");
        assert_eq!(electrolysis.equation, "2 H2O -> 2 H2 + O2");
        assert_eq!(electrolysis.inputs, vec![ItemAmount { item: ItemId::new("fresh_water").expect("id"), amount: 2 }]);
    }

    #[test]
    fn validation_catches_each_failure() {
        let mut duplicate = shipped();
        duplicate.items.push(duplicate.items[0].clone());
        assert!(duplicate.validate().iter().any(|e| matches!(e, WorldDataError::DuplicateId { what: "item", .. })));

        let mut unknown_item = shipped();
        unknown_item.recipes[0].outputs[0].item = ItemId::new("unobtainium").expect("id");
        assert!(unknown_item.validate().iter().any(|e| matches!(e, WorldDataError::UnknownRef { what: "item", .. })));

        let mut unknown_station = shipped();
        unknown_station.recipes[0].station = StationKindId::new("nowhere").expect("id");
        assert!(
            unknown_station
                .validate()
                .iter()
                .any(|e| matches!(e, WorldDataError::UnknownRef { what: "station kind", .. }))
        );

        let mut zero = shipped();
        zero.node_kinds[0].per_gather = zero.node_kinds[0].capacity + 1;
        assert!(zero.validate().iter().any(|e| matches!(e, WorldDataError::BadNumber { .. })));

        let mut negative = shipped();
        negative.recipes[0].duration_secs = -1.0;
        assert!(negative.validate().iter().any(|e| matches!(e, WorldDataError::BadNumber { .. })));

        let mut too_big = shipped();
        too_big.recipes[0].outputs[0].amount = 1_000_000;
        assert!(too_big.validate().iter().any(|e| matches!(e, WorldDataError::BadNumber { .. })));

        let mut text = shipped();
        text.items[0].display_name = "Wa\u{301}ter".to_owned();
        assert!(text.validate().iter().any(|e| matches!(e, WorldDataError::BadText { .. })));

        let mut empty = shipped();
        empty.recipes[0].inputs.clear();
        assert!(empty.validate().iter().any(|e| matches!(e, WorldDataError::Empty { .. })));

        assert!(matches!(
            ChemistryConfig::parse("(version: 2, gather_range_m: 1.0, items: [], node_kinds: [], station_kinds: [], recipes: [])"),
            Err(errors) if matches!(errors.0[0], WorldDataError::Version { found: 2, .. })
        ));
        assert!(ChemistryConfig::fallback().is_some_and(|fallback| fallback.recipes.is_empty()));
    }
}
