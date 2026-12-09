//! Applying a [`BindingProfile`] to the live binding entities: bindings are entities
//! (`BindingOf` an action), and `Binding` is immutable, so a rebind despawns the action's binding
//! entities and spawns the new ones. Action entities carry [`InputActionId`] (set by the spawn
//! helpers in `bindings.rs`), the stable id the profile uses.

use bevy::prelude::*;
use bevy_enhanced_input::prelude::{Binding, BindingOf, Bindings};

use super::bindings::button_actions;
use super::rebind::BindingProfile;

/// Stable id of an action entity, e.g. `gameplay.jump` (profile key, save key).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputActionId(pub &'static str);

/// Replaces every binding entity of `action` with `bindings`.
pub fn replace_bindings(commands: &mut Commands, action: Entity, current: Option<&Bindings>, bindings: &[Binding]) {
    for binding in current.into_iter().flatten() {
        commands.entity(binding).despawn();
    }
    for binding in bindings {
        commands.spawn((BindingOf(action), *binding));
    }
}

/// Applies the profile's bindings of `id` to every live action entity with that id. Returns how
/// many action entities were rebound (0 when that action does not exist right now, e.g. the
/// player is not spawned: the profile is applied when it spawns).
pub fn apply_action(
    commands: &mut Commands,
    profile: &BindingProfile,
    id: &str,
    actions: &Query<(Entity, &InputActionId, Option<&Bindings>)>,
) -> usize {
    let bindings = profile.bindings(id);
    let mut count = 0;
    for (entity, _, current) in actions.iter().filter(|(_, action_id, _)| action_id.0 == id) {
        replace_bindings(commands, entity, current, &bindings);
        count += 1;
    }
    count
}

/// Newly spawned actions (a context was just spawned with its default bindings): when the
/// active profile differs from the defaults for that action, put the profile's bindings in.
pub(crate) fn apply_profile_to_new_actions(
    mut commands: Commands,
    profile: Res<BindingProfile>,
    defaults: Local<DefaultProfile>,
    added: Query<(Entity, &InputActionId, Option<&Bindings>), Added<InputActionId>>,
) {
    for (entity, id, current) in &added {
        let wanted = profile.bindings(id.0);
        if wanted != defaults.0.bindings(id.0) {
            replace_bindings(&mut commands, entity, current, &wanted);
        }
    }
}

/// Every live rebindable action gets the profile's bindings (after the profile was replaced, e.g. loaded
/// from the settings file). Axis actions and `AnyKey` are not in the profile and stay as spawned.
pub(crate) fn apply_profile_to_all_actions(
    mut commands: Commands,
    profile: Res<BindingProfile>,
    actions: Query<(Entity, &InputActionId, Option<&Bindings>)>,
) {
    for (entity, id, current) in &actions {
        if button_actions().iter().any(|action| action.id == id.0) {
            replace_bindings(&mut commands, entity, current, &profile.bindings(id.0));
        }
    }
}

/// The default profile, built once per system.
#[derive(Default)]
pub(crate) struct DefaultProfile(BindingProfile);
