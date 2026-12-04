//! The player's inventory: one count per item, capped by the item's `max_stack` (`recipes.ron`).
//!
//! Space reserved by running refining jobs counts as taken, so a gather can never fill the room a job's
//! outputs will need. Every change returns the `(item, new count, delta)` lines the caller reports as
//! `InventoryChanged`.

use std::collections::BTreeMap;

use bevy::prelude::*;

use crate::events::messages::chemistry::InventoryChanged;
use crate::sdk::world::ItemId;
use crate::sdk::world::config::{ChemistryConfig, ItemAmount};

/// Item counts and reservations.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventory {
    counts: BTreeMap<ItemId, u32>,
    reserved: BTreeMap<ItemId, u32>,
}

/// One changed item, ready to be sent as `InventoryChanged`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemChange {
    pub item: ItemId,
    pub count: u32,
    pub delta: i64,
}

impl ItemChange {
    /// The message for this change.
    pub fn message(&self) -> InventoryChanged {
        InventoryChanged { item: self.item.clone(), count: self.count, delta: self.delta }
    }
}

impl Inventory {
    /// How many of `item` are held.
    pub fn count(&self, item: &ItemId) -> u32 {
        self.counts.get(item).copied().unwrap_or(0)
    }

    /// Space reserved for running jobs.
    pub fn reserved(&self, item: &ItemId) -> u32 {
        self.reserved.get(item).copied().unwrap_or(0)
    }

    /// Every held item with its count, sorted by id.
    #[cfg_attr(not(test), expect(dead_code, reason = "used by the save conversion (logic/world/persist.rs)"))]
    pub fn stacks(&self) -> impl Iterator<Item = (&ItemId, u32)> {
        self.counts.iter().map(|(item, count)| (item, *count))
    }

    /// How many more of `item` fit (0 for items the config does not know).
    pub fn space_for(&self, item: &ItemId, config: &ChemistryConfig) -> u32 {
        let Some(spec) = config.item(item) else {
            return 0;
        };
        spec.max_stack.saturating_sub(self.count(item)).saturating_sub(self.reserved(item))
    }

    /// Whether every amount is held.
    pub fn has_all(&self, amounts: &[ItemAmount]) -> bool {
        amounts.iter().all(|amount| self.count(&amount.item) >= amount.amount)
    }

    /// Adds up to `amount` (capped by the free space); returns the change, `None` when nothing fit.
    pub fn add(&mut self, item: &ItemId, amount: u32, config: &ChemistryConfig) -> Option<ItemChange> {
        let added = amount.min(self.space_for(item, config));
        if added == 0 {
            return None;
        }
        let count = self.counts.entry(item.clone()).or_insert(0);
        *count = count.saturating_add(added);
        Some(ItemChange { item: item.clone(), count: *count, delta: i64::from(added) })
    }

    /// Removes every amount, or nothing when one is missing. Returns the changes.
    pub fn take_all(&mut self, amounts: &[ItemAmount]) -> Option<Vec<ItemChange>> {
        // Duplicate lines for one item must be summed before checking.
        let mut needed: BTreeMap<&ItemId, u32> = BTreeMap::new();
        for amount in amounts {
            let entry = needed.entry(&amount.item).or_insert(0);
            *entry = entry.saturating_add(amount.amount);
        }
        if needed.iter().any(|(item, amount)| self.count(item) < *amount) {
            return None;
        }
        let mut changes = Vec::new();
        for (item, amount) in needed {
            if amount == 0 {
                continue;
            }
            let left = self.count(item).saturating_sub(amount);
            if left == 0 {
                self.counts.remove(item);
            } else {
                self.counts.insert(item.clone(), left);
            }
            changes.push(ItemChange { item: item.clone(), count: left, delta: -i64::from(amount) });
        }
        Some(changes)
    }

    /// Whether `outputs` fit once `inputs` are taken (space reserved for jobs stays taken).
    pub fn fits_after(&self, inputs: &[ItemAmount], outputs: &[ItemAmount], config: &ChemistryConfig) -> bool {
        let freed = |item: &ItemId| -> u32 {
            inputs.iter().filter(|input| input.item == *item).map(|input| input.amount).sum()
        };
        let mut wanted: BTreeMap<&ItemId, u32> = BTreeMap::new();
        for output in outputs {
            let entry = wanted.entry(&output.item).or_insert(0);
            *entry = entry.saturating_add(output.amount);
        }
        wanted.into_iter().all(|(item, amount)| {
            config.item(item).is_some_and(|spec| {
                let held = self.count(item).saturating_sub(freed(item));
                spec.max_stack.saturating_sub(held).saturating_sub(self.reserved(item)) >= amount
            })
        })
    }

    /// Reserves space for `outputs`.
    pub fn reserve(&mut self, outputs: &[ItemAmount]) {
        for output in outputs {
            let entry = self.reserved.entry(output.item.clone()).or_insert(0);
            *entry = entry.saturating_add(output.amount);
        }
    }

    /// Releases space reserved for `outputs`.
    pub fn release(&mut self, outputs: &[ItemAmount]) {
        for output in outputs {
            if let Some(entry) = self.reserved.get_mut(&output.item) {
                *entry = entry.saturating_sub(output.amount);
                if *entry == 0 {
                    self.reserved.remove(&output.item);
                }
            }
        }
    }

    /// Sets a count directly (save restore), capped by `max_stack`; unknown items are dropped.
    #[cfg_attr(not(test), expect(dead_code, reason = "used by the save conversion (logic/world/persist.rs)"))]
    pub fn set_count(&mut self, item: &ItemId, count: u32, config: &ChemistryConfig) {
        let Some(spec) = config.item(item) else {
            warn!("inventory: unknown item {item} dropped");
            return;
        };
        let count = count.min(spec.max_stack);
        if count == 0 {
            self.counts.remove(item);
        } else {
            self.counts.insert(item.clone(), count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::world::embedded::EmbeddedData;

    fn item(id: &str) -> ItemId {
        ItemId::new(id).expect("id")
    }

    fn amount(id: &str, amount: u32) -> ItemAmount {
        ItemAmount { item: item(id), amount }
    }

    #[test]
    fn stack_limits_reservations_and_atomic_takes() {
        let config = ChemistryConfig::embedded().expect("recipes");
        let max = config.item(&item("quartz")).expect("quartz").max_stack;
        let mut inventory = Inventory::default();

        let change = inventory.add(&item("quartz"), max + 50, &config).expect("added");
        assert_eq!((change.count, change.delta), (max, i64::from(max)), "capped at max_stack");
        assert_eq!(inventory.add(&item("quartz"), 1, &config), None, "full");
        assert_eq!(inventory.add(&item("unobtainium"), 1, &config), None, "unknown items never fit");

        assert_eq!(inventory.take_all(&[amount("quartz", 2), amount("limestone", 1)]), None, "all or nothing");
        assert_eq!(inventory.count(&item("quartz")), max);
        let changes = inventory.take_all(&[amount("quartz", 2), amount("quartz", 3)]).expect("taken");
        assert_eq!(changes, vec![ItemChange { item: item("quartz"), count: max - 5, delta: -5 }]);

        inventory.reserve(&[amount("quartz", 4)]);
        assert_eq!(inventory.space_for(&item("quartz"), &config), 1, "reserved space is taken");
        assert!(inventory.fits_after(&[amount("quartz", 3)], &[amount("quartz", 4)], &config), "inputs free space");
        assert!(!inventory.fits_after(&[], &[amount("quartz", 2)], &config));
        inventory.release(&[amount("quartz", 4)]);
        assert_eq!(inventory.space_for(&item("quartz"), &config), 5);

        let all = inventory.take_all(&[amount("quartz", max - 5)]).expect("emptied");
        assert_eq!(all[0].count, 0);
        assert_eq!(inventory.stacks().count(), 0, "empty stacks are removed");
    }
}
