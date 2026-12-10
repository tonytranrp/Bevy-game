//! Player feedback for the world, save and settings areas (contract C3: B sends `ShowNotification`, the UI shows
//! it): every refusal fact of these areas becomes one short toast built from the reason's `Display` text, and
//! saves, loads and settings problems are confirmed. The text builders are pure; [`notify_refusals`] and
//! [`notify_persistence`] only read the facts and write the toasts.
//! How long a toast stays: `region_visuals.ron` `feedback.notification_secs`.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::events::messages::chemistry::{GatherRefused, RefineRefused};
use crate::events::messages::energy::SiteRequestRefused;
use crate::events::messages::save::{
    AutosaveRefused, GameLoaded, GameSaved, LoadRefused, NewGameRefused, NewGameStarted, SaveRefusal, SaveRefused,
};
use crate::events::messages::settings::{SettingRefused, SettingsChanged, SettingsFileProblem, SettingsSaveFailed};
use crate::events::messages::ui::ShowNotification;
use crate::events::messages::world::{LocalTeleportRefused, RegionTravelRefused};
use crate::logic::world::CurrentRegion;
use crate::sdk::world::{RegionCatalog, RegionManifest};

use super::regions::ground::region_name;
use crate::sdk::world::config::RegionVisuals;

/// Pure: the toast for a refused travel order.
pub fn travel_text(refused: &RegionTravelRefused, catalog: Option<&RegionCatalog>) -> String {
    format!("Cannot travel to {}: {}", region_name(catalog, &refused.region), refused.reason)
}

/// Pure: the toast for a refused local teleport.
pub fn local_teleport_text(refused: &LocalTeleportRefused) -> String {
    format!("Cannot teleport: {}", refused.reason)
}

/// Pure: the toast for a refused site order (the site's display name when the region knows it).
pub fn site_text(refused: &SiteRequestRefused, manifest: Option<&RegionManifest>) -> String {
    let name = manifest
        .and_then(|manifest| manifest.energy_sites.iter().find(|site| site.id == refused.site))
        .map_or_else(|| refused.site.to_string(), |site| site.display_name.clone());
    format!("{name}: {}", refused.reason)
}

/// Pure: the toast for a refused gather order.
pub fn gather_text(refused: &GatherRefused) -> String {
    format!("Cannot gather: {}", refused.reason)
}

/// Pure: the toast for a refused refine order.
pub fn refine_text(refused: &RefineRefused) -> String {
    format!("Cannot refine: {}", refused.reason)
}

/// Pure: the toast for a finished save.
pub fn saved_text(saved: &GameSaved) -> String {
    format!("Game saved (slot {})", saved.slot)
}

/// Pure: the toast for a refused or failed save.
pub fn save_refused_text(refused: &SaveRefused) -> String {
    format!("Cannot save slot {}: {}", refused.slot, refused.reason)
}

/// Pure: the toast for a refused autosave (no slot: the rules choose it).
pub fn autosave_refused_text(refused: &AutosaveRefused) -> String {
    format!("Autosave off: {}", refused.reason)
}

/// Pure: whether an autosave refusal is worth a toast: the first of its reason since the last successful save
/// (an interval autosave refused for a full disk would otherwise toast every few minutes).
pub fn autosave_refusal_is_new(last: &mut Option<SaveRefusal>, refused: &AutosaveRefused) -> bool {
    if last.as_ref() == Some(&refused.reason) {
        return false;
    }
    *last = Some(refused.reason.clone());
    true
}

/// Pure: the toast for a finished load.
pub fn loaded_text(loaded: &GameLoaded) -> String {
    match loaded.from_backup {
        Some(backup) => format!("Slot {} was damaged: loaded its backup {backup}", loaded.slot),
        None => format!("Game loaded (slot {})", loaded.slot),
    }
}

/// Pure: the toast for a refused or failed load.
pub fn load_refused_text(refused: &LoadRefused) -> String {
    format!("Cannot load slot {}: {}", refused.slot, refused.reason)
}

/// Pure: the toast for a started new game.
pub fn new_game_text() -> String {
    "New game: your saves stay where they are".to_owned()
}

/// Pure: the toast for a refused new game.
pub fn new_game_refused_text(refused: &NewGameRefused) -> String {
    format!("Cannot start a new game: {}", refused.reason)
}

/// Pure: the toast for a refused setting.
pub fn setting_refused_text(refused: &SettingRefused) -> String {
    format!("Cannot change {}: {}", refused.key, refused.reason)
}

/// Pure: the toast for a settings file problem at startup.
pub fn settings_problem_text(problem: &SettingsFileProblem) -> String {
    match &problem.section {
        Some(section) => format!("Saved {section} settings could not be used: defaults for now (the file keeps them)"),
        None => "Settings file was damaged: defaults restored".to_owned(),
    }
}

/// Pure: the toast for a failed settings write.
pub fn settings_save_failed_text(failed: &SettingsSaveFailed) -> String {
    format!("Settings not saved: {}", failed.reason)
}

/// The save and settings facts turned into toasts.
#[derive(SystemParam)]
pub(super) struct Persistence<'w, 's> {
    saved: MessageReader<'w, 's, GameSaved>,
    save_refused: MessageReader<'w, 's, SaveRefused>,
    autosave_refused: MessageReader<'w, 's, AutosaveRefused>,
    loaded: MessageReader<'w, 's, GameLoaded>,
    load_refused: MessageReader<'w, 's, LoadRefused>,
    new_game: MessageReader<'w, 's, NewGameStarted>,
    new_game_refused: MessageReader<'w, 's, NewGameRefused>,
    setting_refused: MessageReader<'w, 's, SettingRefused>,
    settings_problem: MessageReader<'w, 's, SettingsFileProblem>,
    settings_failed: MessageReader<'w, 's, SettingsSaveFailed>,
    settings_saved: MessageReader<'w, 's, SettingsChanged>,
}

/// One toast per save or settings fact.
pub(super) fn notify_persistence(
    mut facts: Persistence,
    visuals: Res<RegionVisuals>,
    mut notes: MessageWriter<ShowNotification>,
    mut last_autosave_refusal: Local<Option<SaveRefusal>>,
    mut settings_failure_shown: Local<bool>,
) {
    let seconds = visuals.feedback.notification_secs;
    let mut texts: Vec<String> = facts.saved.read().map(saved_text).collect();
    if !texts.is_empty() {
        *last_autosave_refusal = None;
    }
    texts.extend(facts.save_refused.read().map(save_refused_text));
    for refused in facts.autosave_refused.read() {
        if autosave_refusal_is_new(&mut last_autosave_refusal, refused) {
            texts.push(autosave_refused_text(refused));
        }
    }
    texts.extend(facts.loaded.read().map(loaded_text));
    texts.extend(facts.load_refused.read().map(load_refused_text));
    texts.extend(facts.new_game.read().map(|_| new_game_text()));
    texts.extend(facts.new_game_refused.read().map(new_game_refused_text));
    texts.extend(facts.setting_refused.read().map(setting_refused_text));
    texts.extend(facts.settings_problem.read().map(settings_problem_text));
    // A failed settings write is retried a few times (`logic/settings/watch.rs`): one toast until a write works.
    if facts.settings_saved.read().count() > 0 {
        *settings_failure_shown = false;
    }
    for failed in facts.settings_failed.read() {
        if !*settings_failure_shown {
            *settings_failure_shown = true;
            texts.push(settings_save_failed_text(failed));
        }
    }
    for text in texts {
        notes.write(ShowNotification { text, seconds });
    }
}

/// The refusal facts turned into toasts.
#[derive(SystemParam)]
pub(super) struct Refusals<'w, 's> {
    travel: MessageReader<'w, 's, RegionTravelRefused>,
    local: MessageReader<'w, 's, LocalTeleportRefused>,
    site: MessageReader<'w, 's, SiteRequestRefused>,
    gather: MessageReader<'w, 's, GatherRefused>,
    refine: MessageReader<'w, 's, RefineRefused>,
}

/// One toast per refusal fact.
pub(super) fn notify_refusals(
    mut refusals: Refusals,
    catalog: Option<Res<RegionCatalog>>,
    current: Res<CurrentRegion>,
    visuals: Res<RegionVisuals>,
    mut notes: MessageWriter<ShowNotification>,
) {
    let seconds = visuals.feedback.notification_secs;
    let manifest = current.visit().map(|visit| visit.manifest.as_ref());
    let mut texts: Vec<String> =
        refusals.travel.read().map(|refused| travel_text(refused, catalog.as_deref())).collect();
    texts.extend(refusals.local.read().map(local_teleport_text));
    texts.extend(refusals.site.read().map(|refused| site_text(refused, manifest)));
    texts.extend(refusals.gather.read().map(gather_text));
    texts.extend(refusals.refine.read().map(refine_text));
    for text in texts {
        notes.write(ShowNotification { text, seconds });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::messages::chemistry::{GatherRefusal, RefineRefusal};
    use crate::events::messages::energy::SiteRefusal;
    use crate::events::messages::save::{SaveRefusal, StorageError};
    use crate::events::messages::settings::{FieldError, SettingRefusal};
    use crate::events::messages::world::{LocalTeleportRefusal, TravelRefusal};
    use crate::logic::world::test_support::{id, test_region};
    use crate::sdk::assets::embedded::EmbeddedData;
    use crate::sdk::world::SiteState;

    #[test]
    #[expect(clippy::too_many_lines, reason = "one table row per refusal reason; splitting it would scatter the table")]
    fn every_reason_reads_as_a_short_sentence() {
        let catalog = RegionCatalog::embedded().expect("catalog");
        let travel = |reason| {
            travel_text(
                &RegionTravelRefused { region: id("test_region"), point: id("test_dam"), reason },
                Some(&catalog),
            )
        };
        assert_eq!(travel(TravelRefusal::RegionLocked), "Cannot travel to Test Region: this region is still locked");
        let unknown =
            RegionTravelRefused { region: id("atlantis"), point: id("gate"), reason: TravelRefusal::UnknownRegion };
        assert_eq!(travel_text(&unknown, Some(&catalog)), "Cannot travel to atlantis: there is no such region");
        assert_eq!(
            local_teleport_text(&LocalTeleportRefused {
                point: id("test_dam"),
                reason: LocalTeleportRefusal::PointLocked
            }),
            "Cannot teleport: this teleport point is still locked"
        );
        let manifest = test_region();
        let site = |reason| site_text(&SiteRequestRefused { site: id("test_dam"), reason }, Some(&manifest));
        assert_eq!(site(SiteRefusal::WrongState(SiteState::Broken)), "Test dam: the site is broken");
        assert_eq!(
            site_text(&SiteRequestRefused { site: id("other"), reason: SiteRefusal::UnknownSite }, None),
            "other: there is no such site here"
        );
        assert_eq!(
            gather_text(&GatherRefused { node: Entity::PLACEHOLDER, reason: GatherRefusal::OutOfRange }),
            "Cannot gather: it is too far away"
        );
        assert_eq!(
            refine_text(&RefineRefused {
                station: Entity::PLACEHOLDER,
                recipe: id("electrolysis"),
                reason: RefineRefusal::StationBusy
            }),
            "Cannot refine: the station is busy"
        );

        assert_eq!(saved_text(&GameSaved { slot: 2, bytes: 10 }), "Game saved (slot 2)");
        assert_eq!(
            loaded_text(&GameLoaded { slot: 0, from_backup: Some(1) }),
            "Slot 0 was damaged: loaded its backup 1"
        );
        assert_eq!(
            load_refused_text(&LoadRefused { slot: 3, reason: SaveRefusal::Storage(StorageError::NotFound) }),
            "Cannot load slot 3: there is no save there"
        );
        assert_eq!(
            new_game_refused_text(&NewGameRefused { reason: SaveRefusal::NotNow }),
            "Cannot start a new game: not possible right now"
        );
        assert!(new_game_text().starts_with("New game"));
        let full = AutosaveRefused { reason: SaveRefusal::NoFreeSlot };
        assert_eq!(autosave_refused_text(&full), "Autosave off: every slot holds another game");
        let mut last = None;
        assert!(autosave_refusal_is_new(&mut last, &full), "the first refusal toasts");
        assert!(!autosave_refusal_is_new(&mut last, &full), "the same reason again does not");
        assert!(autosave_refusal_is_new(&mut last, &AutosaveRefused { reason: SaveRefusal::NotNow }), "a new one does");
        assert_eq!(
            save_refused_text(&SaveRefused { slot: 9, reason: SaveRefusal::UnknownSlot }),
            "Cannot save slot 9: there is no such slot"
        );
        assert_eq!(
            setting_refused_text(&SettingRefused {
                key: "camera.fov_deg".to_owned(),
                reason: SettingRefusal::Field(FieldError::OutOfRange)
            }),
            "Cannot change camera.fov_deg: the value is out of range"
        );
        let whole = SettingsFileProblem { section: None, reason: "x".to_owned(), kept_as: None };
        assert_eq!(settings_problem_text(&whole), "Settings file was damaged: defaults restored");
        assert!(
            settings_save_failed_text(&SettingsSaveFailed { reason: StorageError::NoStorage })
                .starts_with("Settings not saved: ")
        );

        // Every reason: non-empty, no trailing period, starts lower-case (it follows a colon).
        let mut reasons: Vec<String> = [
            TravelRefusal::CatalogUnavailable,
            TravelRefusal::NotInRegion,
            TravelRefusal::SameRegion,
            TravelRefusal::UnknownRegion,
            TravelRefusal::RegionLocked,
            TravelRefusal::UnknownPoint,
            TravelRefusal::PointLocked,
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        reasons.extend(
            [LocalTeleportRefusal::NotInRegion, LocalTeleportRefusal::UnknownPoint, LocalTeleportRefusal::PointLocked]
                .iter()
                .map(ToString::to_string),
        );
        reasons.extend(
            [
                SiteRefusal::UnknownSite,
                SiteRefusal::NoTuning,
                SiteRefusal::WrongState(SiteState::Powered),
                SiteRefusal::MissingItems,
                SiteRefusal::NoFuel,
                SiteRefusal::NothingToRefuel,
            ]
            .iter()
            .map(ToString::to_string),
        );
        reasons.extend(
            [
                GatherRefusal::UnknownNode,
                GatherRefusal::NoTuning,
                GatherRefusal::Depleted,
                GatherRefusal::OutOfRange,
                GatherRefusal::InventoryFull,
            ]
            .iter()
            .map(ToString::to_string),
        );
        reasons.extend(
            [
                RefineRefusal::UnknownStation,
                RefineRefusal::UnknownRecipe,
                RefineRefusal::WrongStation,
                RefineRefusal::StationBusy,
                RefineRefusal::MissingInputs,
                RefineRefusal::NoSpace,
            ]
            .iter()
            .map(ToString::to_string),
        );
        reasons.extend(
            [
                SaveRefusal::UnknownSlot,
                SaveRefusal::NotNow,
                SaveRefusal::Busy,
                SaveRefusal::NoFreeSlot,
                SaveRefusal::OtherGame,
                SaveRefusal::UnknownRegion(id("gone")),
                SaveRefusal::Storage(StorageError::NotFound),
            ]
            .iter()
            .map(ToString::to_string),
        );
        reasons.extend(
            [SettingRefusal::BadKey, SettingRefusal::UnknownSection, SettingRefusal::Field(FieldError::UnknownField)]
                .iter()
                .map(ToString::to_string),
        );
        for reason in reasons {
            assert!(!reason.is_empty() && !reason.ends_with('.'), "{reason:?}");
            assert!(reason.chars().next().is_some_and(char::is_lowercase), "{reason:?}");
        }
    }
}
