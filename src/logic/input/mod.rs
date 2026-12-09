//! Input rules: the one handler of `RebindRequested` (contract C7). The profile, its rules and
//! the binding entities are `sdk::input` (`rebind.rs`, `apply.rs`); this module turns the order
//! into a profile change, applies it to the live actions and reports `BindingsChanged`, or
//! refuses it with `RebindRefused { reason }`.

#[cfg(test)]
mod tests;

use bevy::prelude::*;

use crate::events::messages::input::{BindingsChanged, RebindRefused, RebindRequested};
use crate::sdk::input::prelude::Bindings;
use crate::sdk::input::rebind::{BindingProfile, parse_change};
use crate::sdk::input::{InputActionId, apply_action};
use crate::sdk::schedule::GameSet;

/// Adds the rebind order handler.
pub fn plugin(app: &mut App) {
    app.add_systems(Update, handle_rebind_requests.in_set(GameSet::Logic).run_if(on_message::<RebindRequested>));
}

/// The single handler of `RebindRequested`. Requests of one frame apply in order to the profile;
/// every touched action is then rebound once (so two requests for one action never despawn the
/// same binding entities twice).
fn handle_rebind_requests(
    mut commands: Commands,
    mut requests: MessageReader<RebindRequested>,
    mut profile: ResMut<BindingProfile>,
    actions: Query<(Entity, &InputActionId, Option<&Bindings>)>,
    mut changed: MessageWriter<BindingsChanged>,
    mut refused: MessageWriter<RebindRefused>,
) {
    let mut touched: Vec<String> = Vec::new();
    for request in requests.read() {
        // A rebind result is always re-validated as a whole profile (defence in depth).
        let result = parse_change(&request.binding)
            .and_then(|change| profile.rebind(&request.action, change))
            .and_then(|next| next.validate().map(|()| next));
        match result {
            Ok(next) => {
                info!("rebind {}: {}", request.action, request.binding);
                *profile = next;
                if !touched.contains(&request.action) {
                    touched.push(request.action.clone());
                }
            }
            Err(reason) => {
                warn!("rebind {} to {} refused: {reason}", request.action, request.binding);
                refused.write(RebindRefused { action: request.action.clone(), binding: request.binding.clone(), reason });
            }
        }
    }
    if touched.is_empty() {
        return;
    }
    for action in &touched {
        apply_action(&mut commands, &profile, action, &actions);
    }
    changed.write(BindingsChanged);
}
