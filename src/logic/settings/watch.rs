//! Debounced, crash-safe saving of the settings file.
//!
//! Every `poll_secs` (real time, so it works while paused) [`watch_settings`] composes the file text from the
//! live sections (plus the preserved unknown or newer ones). The first composition after startup is the
//! baseline (what is on disk, or the defaults). When the text differs from the baseline and has not changed for
//! `debounce_secs`, it is written on `IoTaskPool` with the crash-safe writer (tmp + sync + rename, `backups`
//! older versions); [`poll_settings_write`] then sends `SettingsChanged`, or `SettingsSaveFailed`. A failed write
//! keeps the old baseline (the change is still not on disk) and is retried after `retry_secs`, then twice that, ...
//! at most `max_retries` times (no write loop on a full or read-only disk); a new change starts over. Changes still
//! waiting when the app exits, failed ones included, are written synchronously by [`flush_on_exit`].

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use bevy::tasks::futures::check_ready;
use bevy::tasks::{IoTaskPool, Task, block_on};

use crate::events::messages::settings::{SettingsChanged, SettingsSaveFailed};
use crate::sdk::save::storage::file::write_atomic;
use crate::sdk::save::storage::{SettingsRoot, StorageError};
use crate::sdk::settings::SettingsPolicy;
use crate::sdk::settings::persist::{
    PreservedSections, RejectedSections, capture_sections, compose_keeping, parse_file,
};

/// The settings writer's state.
#[derive(Resource, Default)]
pub struct SettingsWriter {
    /// What the file holds (set by the startup load: the file's text, or the defaults on a first run; empty when
    /// the file must be rewritten, e.g. after a recovery from a backup).
    baseline: Option<String>,
    /// No writes this session (the file exists but could not be read: never overwrite what was not read).
    disabled: bool,
    /// The latest composed text and when it last changed (real seconds).
    observed: Option<(String, f64)>,
    /// Real seconds of the last poll.
    last_poll: f64,
    /// The write in flight and the text it writes.
    writing: Option<(String, Task<Result<(), StorageError>>)>,
    /// The last write that failed, waiting for its retry.
    failed: Option<FailedWrite>,
}

/// A failed write (see the module doc).
#[derive(Debug, Clone, PartialEq)]
struct FailedWrite {
    /// The text that could not be written.
    text: String,
    /// Retries already made.
    retries: u32,
    /// Real seconds after which the next retry may start.
    retry_at: f64,
}

impl FailedWrite {
    /// Whether `text` may be written at `now`: always when it is not the failed text (a new change), else once
    /// the back-off passed and retries are left.
    fn allows(failed: Option<&Self>, text: &str, now: f64, max_retries: u32) -> bool {
        failed.is_none_or(|failed| failed.text != text || (now >= failed.retry_at && failed.retries < max_retries))
    }
}

impl SettingsWriter {
    /// Sets what the file holds (the startup load).
    pub fn set_baseline(&mut self, text: String) {
        self.baseline = Some(text);
    }

    /// Stops writing for this session (see `disabled`).
    pub fn disable(&mut self) {
        self.disabled = true;
    }

    /// Whether everything live is on disk and nothing is being written (tests wait for this).
    #[cfg(test)]
    pub fn is_clean(&self) -> bool {
        self.writing.is_none() && self.observed.as_ref().is_none_or(|(text, _)| Some(text) == self.baseline.as_ref())
    }
}

/// Whether `text` is a usable settings file (the writer's check before keeping the old file as a backup).
fn valid_settings(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok_and(|text| parse_file(text).is_ok())
}

/// The live file text (`None` when it cannot be composed; logged). Refused sections the player left alone are
/// written back as stored; one the player changed is let go (its live values count from now on).
pub(super) fn compose(world: &mut World) -> Option<String> {
    let live = capture_sections(world);
    if let Some(mut rejected) = world.get_resource_mut::<RejectedSections>() {
        rejected.follow(&live);
    }
    let preserved = world.get_resource::<PreservedSections>().cloned().unwrap_or_default();
    let rejected = world.get_resource::<RejectedSections>().cloned().unwrap_or_default();
    compose_keeping(&live, &preserved, &rejected)
        .map_err(|error| error!("settings: cannot compose the file: {error}"))
        .ok()
}

/// Compares the live settings with the file and starts a write when they settled (see the module doc).
pub(super) fn watch_settings(world: &mut World) {
    let Some(now) = world.get_resource::<Time<Real>>().map(Time::elapsed_secs_f64) else { return };
    let Some(policy) = world.get_resource::<SettingsPolicy>().cloned() else { return };
    let Some(writer) = world.get_resource::<SettingsWriter>() else { return };
    if writer.disabled || (now - writer.last_poll < f64::from(policy.poll_secs) && writer.baseline.is_some()) {
        return;
    }
    let Some(text) = compose(world) else { return };
    let path = world.get_resource::<SettingsRoot>().and_then(SettingsRoot::file);
    let Some(mut writer) = world.get_resource_mut::<SettingsWriter>() else { return };
    writer.last_poll = now;
    if writer.baseline.is_none() {
        // The startup load did not run (no config folder): the first composition is what counts as stored.
        writer.baseline = Some(text);
        return;
    }
    let changed_at = match &writer.observed {
        Some((observed, at)) if *observed == text => *at,
        _ => {
            writer.observed = Some((text.clone(), now));
            now
        }
    };
    let settled = now - changed_at >= f64::from(policy.debounce_secs);
    if writer.writing.is_some()
        || !settled
        || writer.baseline.as_ref() == Some(&text)
        || !FailedWrite::allows(writer.failed.as_ref(), &text, now, policy.max_retries)
    {
        return;
    }
    let Some(path) = path else { return };
    let bytes = text.clone().into_bytes();
    let (max_bytes, backups) = (policy.max_file_bytes, policy.backups);
    let task = IoTaskPool::get().spawn(async move { write_atomic(&path, &bytes, valid_settings, max_bytes, backups) });
    writer.writing = Some((text, task));
}

/// Reports a finished write; a failure schedules its retry (see the module doc).
pub(super) fn poll_settings_write(
    time: Res<Time<Real>>,
    policy: Option<Res<SettingsPolicy>>,
    mut writer: ResMut<SettingsWriter>,
    mut changed: MessageWriter<SettingsChanged>,
    mut failed: MessageWriter<SettingsSaveFailed>,
) {
    let Some((_, task)) = writer.writing.as_mut() else { return };
    let Some(result) = check_ready(task) else { return };
    let Some((text, _)) = writer.writing.take() else { return };
    match result {
        Ok(()) => {
            info!("settings saved");
            writer.baseline = Some(text);
            writer.failed = None;
            changed.write(SettingsChanged);
        }
        Err(reason) => {
            // The baseline stays: the change is not on disk, so the exit flush still writes it.
            let retries =
                writer.failed.as_ref().filter(|failed| failed.text == text).map_or(0, |failed| failed.retries + 1);
            let first_delay = policy.map_or(0.0, |policy| f64::from(policy.retry_secs));
            let retry_at =
                time.elapsed_secs_f64() + first_delay * 2f64.powi(i32::try_from(retries).unwrap_or(i32::MAX));
            warn!("settings could not be saved: {reason} (failed attempts: {})", retries + 1);
            writer.failed = Some(FailedWrite { text, retries, retry_at });
            failed.write(SettingsSaveFailed { reason });
        }
    }
}

/// `Last`, in `OnAppExitSystems` (after the window's exit systems): on `AppExit`, writes changes that are still
/// waiting (synchronously: the app is about to close).
pub(super) fn flush_on_exit(world: &mut World, mut exits: Local<MessageCursor<AppExit>>) {
    let exiting = world.get_resource::<Messages<AppExit>>().is_some_and(|messages| exits.read(messages).count() > 0);
    if !exiting {
        return;
    }
    // A debounced write still running targets the same temporary file: let it finish first.
    let in_flight = world
        .get_resource_mut::<SettingsWriter>()
        .and_then(|mut writer| if writer.disabled { None } else { writer.writing.take() });
    if let Some((text, task)) = in_flight {
        match block_on(task) {
            Ok(()) => {
                if let Some(mut writer) = world.get_resource_mut::<SettingsWriter>() {
                    writer.baseline = Some(text);
                }
            }
            Err(reason) => warn!("settings could not be saved: {reason}"),
        }
    }
    if world.get_resource::<SettingsWriter>().is_none_or(|writer| writer.disabled) {
        return;
    }
    let (Some(text), Some(path), Some(policy)) = (
        compose(world),
        world.get_resource::<SettingsRoot>().and_then(SettingsRoot::file),
        world.get_resource::<SettingsPolicy>().cloned(),
    ) else {
        return;
    };
    let baseline = world.get_resource::<SettingsWriter>().and_then(|writer| writer.baseline.clone());
    if baseline.is_none() || baseline.as_ref() == Some(&text) {
        return;
    }
    match write_atomic(&path, text.as_bytes(), valid_settings, policy.max_file_bytes, policy.backups) {
        Ok(()) => info!("settings saved on exit"),
        Err(reason) => warn!("settings could not be saved on exit: {reason}"),
    }
}
