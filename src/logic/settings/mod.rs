//! Settings persistence (contract C5) on top of the `sdk/settings` registry:
//!
//! - `load.rs`: the file is read once at startup, before the boot screen (`LoadSettings` schedule).
//! - `watch.rs`: debounced crash-safe writes (`SettingsChanged`), a final write on exit.
//! - `change.rs`: the `ChangeSettingRequested` order (`<section>.<field>` = RON literal).
//! - `dev.rs` (`dev` feature): `SENTINEL_CHANGE_SETTING=<key>=<value>` and a settings log for runtime checks.
//! - here: the `graphics` section is registered with an apply that goes through `CameraProfileRequested` (the
//!   camera's own order), so the camera code is not touched.
//!
//! Files: `SettingsRoot` (`sdk/save/storage/paths.rs`); policy: `assets/config/settings.ron`.

pub mod change;
#[cfg(feature = "dev")]
mod dev;
pub mod load;
pub mod watch;

#[cfg(test)]
mod tests;

use bevy::app::OnAppExitSystems;
use bevy::prelude::*;

use crate::events::messages::camera::CameraProfileRequested;
use crate::sdk::save::storage::SettingsRoot;
use crate::sdk::schedule::GameSet;
use crate::sdk::settings::sections::{GraphicsSection, GraphicsSectionV1};
use crate::sdk::settings::{CameraSettings, RegisterSettingsSection};

pub use watch::SettingsWriter;

/// The `graphics` apply: the profile through its order, the anti-aliasing override directly (no order exists).
fn apply_graphics(world: &mut World, data: GraphicsSectionV1) {
    let current = world.get_resource::<CameraSettings>().map(|settings| settings.graphics);
    if current.is_none_or(|graphics| graphics.profile != data.profile) {
        world.write_message(CameraProfileRequested { profile: data.profile });
    }
    if let Some(mut settings) = world.get_resource_mut::<CameraSettings>()
        && settings.graphics.aa_override != data.aa_override
    {
        settings.graphics.aa_override = data.aa_override;
    }
}

/// Loading, saving and changing settings.
pub struct SettingsPersistencePlugin;

impl Plugin for SettingsPersistencePlugin {
    fn build(&self, app: &mut App) {
        app.register_settings_section_with::<GraphicsSection>(apply_graphics)
            .init_resource::<SettingsRoot>()
            .init_resource::<SettingsWriter>()
            .init_resource::<change::PendingSettingChanges>();
        load::schedule_first(app);
        app.add_systems(load::LoadSettings, load::load_settings)
            .add_systems(
                Update,
                (
                    change::handle_change_setting,
                    change::apply_setting_changes,
                    watch::watch_settings,
                    watch::poll_settings_write,
                )
                    .chain()
                    .in_set(GameSet::Logic),
            )
            .add_systems(Last, watch::flush_on_exit.in_set(OnAppExitSystems));
        #[cfg(feature = "dev")]
        app.add_plugins(dev::plugin);
    }
}
