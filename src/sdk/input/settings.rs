//! The `input_bindings` settings section (contract C5): the player's rebinds survive a restart.
//!
//! Stored: only the actions whose bindings differ from the defaults ([`InputBindingsV1`]), so a later
//! build's new default bindings still reach players who never rebound that action. Loading rebuilds the
//! profile (defaults + stored rebinds) and checks it with [`BindingProfile::validate`]: an unknown action
//! id, a non-button binding, a conflict or an empty required action refuses the section as stored (the
//! settings loader logs a warning and sends `SettingsFileProblem`), but the rebinds that still fit are used
//! ([`InputBindingsV1::salvage`]: each added in turn, kept if the profile stays valid), so one conflict with a
//! new default binding costs only that action; the stored section stays in the file until the player rebinds
//! something (`sdk/settings/persist.rs`). Applying replaces
//! the [`BindingProfile`] resource and rebinds the live action entities (new ones pick it up when they
//! spawn, `apply.rs`).
//!
//! Rebinding in game goes through `RebindRequested` (`logic/input`); the settings writer then notices the
//! changed profile and saves it. `ChangeSettingRequested { key: "input_bindings.<action id>", value }`
//! also works, with `value` a RON list of bindings.

use std::collections::BTreeMap;

use bevy::prelude::*;
use bevy_enhanced_input::prelude::Binding;
use serde::{Deserialize, Serialize};

use crate::sdk::settings::registry::{FieldError, SettingsSection, parse_field};

use super::apply::apply_profile_to_all_actions;
use super::bindings::button_actions;
use super::rebind::BindingProfile;

/// The same bindings in any order (a rebind back to the default may list them in another order; that is
/// still the default and must not be stored).
fn same_bindings(a: &[Binding], b: &[Binding]) -> bool {
    a.len() == b.len() && a.iter().all(|binding| b.contains(binding)) && b.iter().all(|binding| a.contains(binding))
}

/// The persisted rebinds.
pub struct InputBindingsSection;

/// Stored form of the `input_bindings` section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputBindingsV1 {
    /// Action id -> its bindings, for the actions that differ from the defaults.
    pub rebound: BTreeMap<String, Vec<Binding>>,
}

impl InputBindingsV1 {
    /// The actions of `profile` that differ from the defaults.
    pub fn from_profile(profile: &BindingProfile) -> Self {
        let defaults = BindingProfile::default();
        let rebound = profile
            .actions
            .iter()
            .filter(|(id, bindings)| {
                defaults.actions.get(id.as_str()).is_none_or(|default| !same_bindings(default, bindings))
            })
            .map(|(id, bindings)| (id.clone(), bindings.clone()))
            .collect();
        Self { rebound }
    }

    /// The rebinds that fit this build (each added in turn, kept if the profile stays valid) and the ids left
    /// out (unknown, not a button binding, or a conflict).
    pub fn salvage(&self) -> (Self, Vec<String>) {
        let mut kept = Self { rebound: BTreeMap::new() };
        let mut left_out = Vec::new();
        for (id, bindings) in &self.rebound {
            let mut trial = kept.clone();
            trial.rebound.insert(id.clone(), bindings.clone());
            if trial.to_profile().validate().is_ok() {
                kept = trial;
            } else {
                left_out.push(id.clone());
            }
        }
        (kept, left_out)
    }

    /// The section's stored RON text (tests write settings files with it; `ron` stays inside `sdk`).
    #[cfg(test)]
    pub fn to_ron(&self) -> String {
        ron::to_string(self).unwrap_or_default()
    }

    /// The defaults with these rebinds (not validated).
    pub fn to_profile(&self) -> BindingProfile {
        let mut profile = BindingProfile::default();
        profile.actions.extend(self.rebound.iter().map(|(id, bindings)| (id.clone(), bindings.clone())));
        profile
    }
}

/// A list of bindings as the RON value `ChangeSettingRequested { key: "input_bindings.<action>" }` takes (tests;
/// `ron` stays inside `sdk`).
#[cfg(test)]
pub fn bindings_ron(bindings: &[Binding]) -> String {
    ron::to_string(bindings).unwrap_or_default()
}

impl SettingsSection for InputBindingsSection {
    const KEY: &'static str = "input_bindings";
    const VERSION: u32 = 1;
    type Data = InputBindingsV1;

    fn capture(world: &World) -> Option<Self::Data> {
        world.get_resource::<BindingProfile>().map(InputBindingsV1::from_profile)
    }

    fn validate(data: Self::Data, _world: &World) -> Result<Self::Data, String> {
        data.to_profile().validate().map(|()| data).map_err(|refusal| refusal.to_string())
    }

    /// Keeps the rebinds that still fit (see the module doc); `None` when none does.
    fn salvage(data: Self::Data, _world: &World) -> Option<(Self::Data, String)> {
        let (kept, left_out) = data.salvage();
        (!kept.rebound.is_empty()).then(|| (kept, left_out.join(", ")))
    }

    fn apply(world: &mut World, data: Self::Data) {
        world.insert_resource(data.to_profile());
        if let Err(error) = world.run_system_cached(apply_profile_to_all_actions) {
            warn!("input bindings: the live actions were not rebound ({error})");
        }
    }

    /// `<action id>` = a RON list of bindings (the whole list of that action).
    fn set_field(data: &mut Self::Data, field: &str, value: &str) -> Result<(), FieldError> {
        if !button_actions().iter().any(|action| action.id == field) {
            return Err(FieldError::UnknownField);
        }
        let bindings: Vec<Binding> = parse_field(value)?;
        data.rebound.insert(field.to_owned(), bindings);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::input::rebind::parse_change;

    #[test]
    fn only_rebound_actions_are_stored_and_they_round_trip() {
        let defaults = BindingProfile::default();
        assert!(InputBindingsV1::from_profile(&defaults).rebound.is_empty());
        let change = parse_change("key:KeyF").expect("valid");
        let rebound = defaults.rebind("gameplay.jump", change).expect("allowed");
        let stored = InputBindingsV1::from_profile(&rebound);
        assert_eq!(stored.rebound.keys().collect::<Vec<_>>(), ["gameplay.jump"]);
        // The defaults in another order are still the defaults: nothing to store.
        let mut reordered = defaults.clone();
        if let Some(bindings) = reordered.actions.get_mut("gameplay.jump") {
            bindings.reverse();
        }
        assert!(InputBindingsV1::from_profile(&reordered).rebound.is_empty());
        let text = ron::to_string(&stored).expect("serialises");
        let back: InputBindingsV1 = ron::from_str(&text).expect("parses");
        assert_eq!(back.to_profile(), rebound);
    }

    #[test]
    fn unknown_ids_and_conflicts_are_refused() {
        let world = World::new();
        let unknown = InputBindingsV1 {
            rebound: BTreeMap::from([("gameplay.teleport".to_owned(), vec![Binding::from(KeyCode::KeyF)])]),
        };
        assert!(InputBindingsSection::validate(unknown, &world).is_err());
        // W moves the player: a gameplay button on it conflicts.
        let conflict = InputBindingsV1 {
            rebound: BTreeMap::from([("gameplay.jump".to_owned(), vec![Binding::from(KeyCode::KeyW)])]),
        };
        assert!(InputBindingsSection::validate(conflict, &world).is_err());
        let fine = InputBindingsV1 {
            rebound: BTreeMap::from([("gameplay.jump".to_owned(), vec![Binding::from(KeyCode::KeyF)])]),
        };
        assert!(InputBindingsSection::validate(fine, &world).is_ok());
    }

    #[test]
    fn salvage_keeps_the_rebinds_that_still_fit() {
        let stored = InputBindingsV1 {
            rebound: BTreeMap::from([
                ("gameplay.jump".to_owned(), vec![Binding::from(KeyCode::KeyF)]),
                ("gameplay.crouch".to_owned(), vec![Binding::from(KeyCode::KeyW)]),
                ("gameplay.teleport".to_owned(), vec![Binding::from(KeyCode::KeyT)]),
            ]),
        };
        let world = World::new();
        assert!(InputBindingsSection::validate(stored.clone(), &world).is_err(), "refused as stored");
        let (kept, text) = InputBindingsSection::salvage(stored, &world).expect("something fits");
        assert_eq!(kept.rebound.keys().collect::<Vec<_>>(), ["gameplay.jump"]);
        assert_eq!(text, "gameplay.crouch, gameplay.teleport");
        assert!(InputBindingsSection::validate(kept, &world).is_ok());
        let nothing = InputBindingsV1 {
            rebound: BTreeMap::from([("gameplay.crouch".to_owned(), vec![Binding::from(KeyCode::KeyW)])]),
        };
        assert_eq!(InputBindingsSection::salvage(nothing, &world), None);
    }

    #[test]
    fn a_field_is_one_action_and_unknown_actions_are_refused() {
        let mut data = InputBindingsV1 { rebound: BTreeMap::new() };
        let value = ron::to_string(&vec![Binding::from(KeyCode::KeyF)]).expect("serialises");
        InputBindingsSection::set_field(&mut data, "gameplay.jump", &value).expect("known action");
        assert_eq!(data.rebound.get("gameplay.jump"), Some(&vec![Binding::from(KeyCode::KeyF)]));
        assert_eq!(InputBindingsSection::set_field(&mut data, "gameplay.move", &value), Err(FieldError::UnknownField));
        assert!(matches!(
            InputBindingsSection::set_field(&mut data, "gameplay.jump", "nonsense"),
            Err(FieldError::BadValue(_))
        ));
    }
}
