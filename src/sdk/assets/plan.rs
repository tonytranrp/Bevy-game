//! The loading plan (stages per loading screen), from `assets/config/loading_plan.ron`,
//! embedded at compile time.
//!
//! The plan is parsed and validated while the app is built: it is needed before the
//! asset system has loaded anything (it says how to load the fonts). A valid plan is
//! inserted as [`LoadingPlan`]; an invalid one as [`LoadingPlanError`] (never a panic).

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::schedule::AppState;

const PLAN_RON: &str = include_str!("../../../assets/config/loading_plan.ron");

/// Which loading screen a plan entry, stage or message belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum LoadingScreenId {
    /// `AppState::Boot` -> `AppState::MainMenu`.
    Boot,
    /// `AppState::LoadingGame` -> `AppState::InGame` ("Entering the world").
    EnteringWorld,
    /// `AppState::LoadingRegion` -> `AppState::InGame` ("Entering <region>": travel between regions).
    EnteringRegion,
}

impl LoadingScreenId {
    /// Every loading screen, in flow order.
    pub const ALL: [Self; 3] = [Self::Boot, Self::EnteringWorld, Self::EnteringRegion];

    /// The app state this screen is shown in.
    pub fn loading_state(self) -> AppState {
        match self {
            Self::Boot => AppState::Boot,
            Self::EnteringWorld => AppState::LoadingGame,
            Self::EnteringRegion => AppState::LoadingRegion,
        }
    }

    /// The app state entered when this screen finishes.
    pub fn next_state(self) -> AppState {
        match self {
            Self::Boot => AppState::MainMenu,
            Self::EnteringWorld | Self::EnteringRegion => AppState::InGame,
        }
    }
}

/// Written in a stage headline, replaced by the [`LoadingSubject`] text ("Entering {region}").
pub const SUBJECT_PLACEHOLDER: &str = "{region}";

/// What a loading screen is loading, for headlines: the display name of the region being entered.
/// Written by `logic::world`; `logic::loading` puts it in place of [`SUBJECT_PLACEHOLDER`].
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadingSubject(pub String);

impl LoadingSubject {
    /// `headline` with the placeholder replaced (the placeholder is removed when there is no subject).
    pub fn fill(subject: Option<&Self>, headline: &str) -> String {
        if !headline.contains(SUBJECT_PLACEHOLDER) {
            return headline.to_owned();
        }
        let text = subject.map_or("", |subject| subject.0.as_str());
        headline.replace(SUBJECT_PLACEHOLDER, text).trim().to_owned()
    }
}

/// The whole loading configuration (one file, embedded at compile time).
#[derive(Resource, Debug, Clone, Deserialize)]
pub struct LoadingPlan {
    /// Schema version of the file (1).
    #[cfg_attr(not(test), expect(dead_code, reason = "read by a planned plan migration; checked by tests"))]
    pub version: u32,
    /// Numbers shared by the loading UIs.
    pub presentation: PresentationTuning,
    /// One entry per loading screen; both screens must be present.
    pub screens: Vec<ScreenPlan>,
}

/// One loading screen: its stages and timings.
#[derive(Debug, Clone, Deserialize)]
pub struct ScreenPlan {
    /// Which screen this entry configures.
    pub screen: LoadingScreenId,
    /// The screen stays at least this long (real seconds), so a fast load does not flash.
    pub min_display_secs: f32,
    /// Fade-in of the next screen from the veil (real seconds).
    pub fade_in_secs: f32,
    /// Fade-out of this screen to the veil (real seconds). Only used by `ScreenExit::Fade`.
    pub fade_out_secs: f32,
    /// How the screen is left once loaded (and its minimum display time has passed).
    pub exit: ScreenExit,
    /// Stages in checklist order.
    pub stages: Vec<StagePlan>,
}

/// How a loading screen is left once everything is loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum ScreenExit {
    /// Fade to the veil, then change state ("Entering the world").
    Fade,
    /// Hand off to the next screen: show the title moment and wait for a `ContinueRequested`
    /// (any key). No veil: the shared front-end elements carry over (Boot only).
    AwaitContinue,
}

/// One stage as written in the plan.
#[derive(Debug, Clone, Deserialize)]
pub struct StagePlan {
    /// Stable id, unique within the screen (used by `after` and in messages).
    pub id: String,
    /// Checklist text, e.g. "Armour parts". Default font: ASCII only.
    pub label: String,
    /// Line above the bar while this stage runs, e.g. "Loading armour parts".
    pub headline: String,
    /// What the stage loads or waits for.
    pub kind: StageKind,
    /// Share of the bar, relative to the other enabled stages of the screen.
    pub weight: f32,
    /// Ids of stages that must be completed or skipped first.
    #[serde(default)]
    pub after: Vec<String>,
    /// Disabled stages are not spawned; as a dependency they count as resolved.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Whether the stage has a row in the checklist.
    #[serde(default = "default_true")]
    pub show_in_checklist: bool,
    /// Show "N / M parts - file" for this stage.
    #[serde(default)]
    pub show_item_counts: bool,
    /// Retries, stall timeout and whether the player may skip it.
    pub failure: FailurePolicy,
}

/// What a stage loads or waits for.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum StageKind {
    /// Load these asset collections; insert them as resources when done.
    Collections(Vec<CollectionKey>),
    /// Every static armour part listed in the loaded manifests.
    CharacterParts,
    /// Wait until no render pipeline is compiling for `confirm_frames` frames.
    PipelineWarmup {
        /// New render-world samples with nothing compiling needed to finish.
        confirm_frames: u32,
        /// Give up waiting (and complete with a warning) after this many seconds.
        max_wait_secs: f32,
    },
    /// Planned stage with nothing to do yet: completes immediately.
    Stub,
}

/// Typed names of the asset collections a plan may load.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum CollectionKey {
    /// `handles::ui::UiFonts`.
    UiFonts,
    /// `handles::character::CharacterManifests`.
    CharacterManifests,
    /// `handles::cloth::ClothAssets`.
    CapeCloth,
    /// `handles::menu::MenuSceneAssets`.
    MenuScene,
    /// `handles::game::GameAssets`.
    GameAssets,
    /// `handles::visor::VisorMask`.
    VisorMask,
    /// `handles::region::check_region_catalog`: the region catalog is valid and lists the target region.
    RegionCatalog,
    /// `handles::region::LoadedRegion`: the target region's manifest.
    RegionManifest,
    /// `handles::sentinel_rig::SentinelRigAssets`: the rigged Sentinel glb + leg rules (owner: agent C, C6).
    SentinelRig,
}

/// What to do when a stage's assets fail or stop progressing.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct FailurePolicy {
    /// Automatic retries before the player is asked.
    pub auto_retries: u32,
    /// Real seconds between a failure and its automatic retry.
    pub retry_delay_secs: f32,
    /// Seconds without any asset finishing or failing before the stage counts as stalled.
    pub stall_timeout_secs: f32,
    /// Whether the player may skip the stage after it fails.
    pub skippable: bool,
}

/// Presentation numbers shared by the loading UIs.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PresentationTuning {
    /// How fast the shown bar catches up with real progress (1 / seconds).
    pub bar_ease_per_sec: f32,
    /// Rotation speed of the active checklist icon (turns per second).
    pub spinner_turns_per_sec: f32,
    /// Fade time of changing texts (seconds).
    pub text_fade_secs: f32,
    /// The parts are modelled with the feet below y = 0; lift by this much.
    pub character_feet_offset_m: f32,
    /// Extra height above the reveal line in which loaded parts already show.
    pub reveal_margin_m: f32,
    /// How fast the reveal height follows progress (1 / seconds).
    pub reveal_ease_per_sec: f32,
}

fn default_true() -> bool {
    true
}

/// Why the plan file was rejected.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PlanError {
    /// The RON text does not match the schema.
    #[error("cannot parse loading plan: {0}")]
    Parse(String),
    /// A loading screen has no entry.
    #[error("loading plan has no screen {0:?}")]
    MissingScreen(LoadingScreenId),
    /// Two stages of one screen share an id.
    #[error("duplicate stage id {0:?}")]
    DuplicateStage(String),
    /// `after` names a stage that is not on the same screen.
    #[error("stage {stage:?} waits for unknown stage {after:?}")]
    UnknownDependency {
        /// The stage with the bad `after` entry.
        stage: String,
        /// The unknown id.
        after: String,
    },
    /// The `after` edges form a cycle.
    #[error("stage dependencies form a cycle through {0:?}")]
    Cycle(String),
    /// A weight or time is negative, NaN or infinite (or a screen's weights sum to 0).
    #[error("invalid number in stage or screen {0:?}")]
    BadNumber(String),
    /// A label or headline holds characters the default UI font cannot draw.
    #[error("text must be printable ASCII: {0:?}")]
    NonAsciiText(String),
    /// More than one stage of a screen sets `show_item_counts`.
    #[error("more than one stage shows item counts on {0:?}")]
    TwoCountStages(LoadingScreenId),
    /// `exit: AwaitContinue` on a screen that has no title moment (only Boot hands off).
    #[error("screen {0:?} cannot wait for a continue order")]
    UnsupportedExit(LoadingScreenId),
}

/// Present instead of [`LoadingPlan`] when the plan file is invalid.
#[derive(Resource, Debug, Clone)]
pub struct LoadingPlanError(pub PlanError);

impl LoadingPlan {
    /// Parses and validates a plan.
    pub fn parse(text: &str) -> Result<Self, PlanError> {
        let plan: Self = ron::from_str(text).map_err(|error| PlanError::Parse(error.to_string()))?;
        plan.validate()?;
        Ok(plan)
    }

    /// The plan compiled into the binary.
    pub fn embedded() -> Result<Self, PlanError> {
        Self::parse(PLAN_RON)
    }

    /// The entry of one loading screen.
    pub fn screen(&self, id: LoadingScreenId) -> Option<&ScreenPlan> {
        self.screens.iter().find(|screen| screen.screen == id)
    }

    /// Checks the rules the runner relies on (see `PlanError`). Pure.
    pub fn validate(&self) -> Result<(), PlanError> {
        if !self.presentation.all_finite() {
            return Err(PlanError::BadNumber("presentation".to_owned()));
        }
        for id in LoadingScreenId::ALL {
            let Some(screen) = self.screen(id) else {
                return Err(PlanError::MissingScreen(id));
            };
            screen.validate()?;
        }
        Ok(())
    }
}

impl PresentationTuning {
    fn all_finite(&self) -> bool {
        let scalars = [
            self.bar_ease_per_sec,
            self.spinner_turns_per_sec,
            self.text_fade_secs,
            self.character_feet_offset_m,
            self.reveal_margin_m,
            self.reveal_ease_per_sec,
        ];
        scalars.iter().all(|value| value.is_finite())
    }
}

impl ScreenPlan {
    fn validate(&self) -> Result<(), PlanError> {
        let screen_name = format!("{:?}", self.screen);
        if ![self.min_display_secs, self.fade_in_secs, self.fade_out_secs]
            .into_iter()
            .all(is_time)
        {
            return Err(PlanError::BadNumber(screen_name));
        }
        if self.exit == ScreenExit::AwaitContinue && self.screen != LoadingScreenId::Boot {
            return Err(PlanError::UnsupportedExit(self.screen));
        }

        let mut ids = HashSet::new();
        for stage in &self.stages {
            if !ids.insert(stage.id.as_str()) {
                return Err(PlanError::DuplicateStage(stage.id.clone()));
            }
        }

        for stage in &self.stages {
            if let Some(after) = stage.after.iter().find(|after| !ids.contains(after.as_str())) {
                return Err(PlanError::UnknownDependency {
                    stage: stage.id.clone(),
                    after: after.clone(),
                });
            }
            if !stage.numbers_valid() {
                return Err(PlanError::BadNumber(stage.id.clone()));
            }
            for text in [&stage.label, &stage.headline] {
                if !is_printable_ascii(text) {
                    return Err(PlanError::NonAsciiText(text.clone()));
                }
            }
        }

        if self.stages.iter().filter(|stage| stage.show_item_counts).count() > 1 {
            return Err(PlanError::TwoCountStages(self.screen));
        }

        let enabled_weight: f32 = self
            .stages
            .iter()
            .filter(|stage| stage.enabled)
            .map(|stage| stage.weight)
            .sum();
        if !(enabled_weight.is_finite() && enabled_weight > 0.0) {
            return Err(PlanError::BadNumber(screen_name));
        }

        self.check_acyclic()
    }

    /// Kahn's algorithm over the `after` edges; leftover stages are on a cycle.
    fn check_acyclic(&self) -> Result<(), PlanError> {
        let mut in_degree: HashMap<&str, usize> = self
            .stages
            .iter()
            .map(|stage| (stage.id.as_str(), stage.after.len()))
            .collect();
        let mut ready: Vec<&str> = in_degree
            .iter()
            .filter(|(_, degree)| **degree == 0)
            .map(|(id, _)| *id)
            .collect();
        let mut visited = 0usize;
        while let Some(done) = ready.pop() {
            visited += 1;
            for stage in self.stages.iter().filter(|stage| stage.after.iter().any(|after| after == done)) {
                let waits_on_done = stage.after.iter().filter(|after| *after == done).count();
                if let Some(degree) = in_degree.get_mut(stage.id.as_str()) {
                    *degree = degree.saturating_sub(waits_on_done);
                    if *degree == 0 {
                        ready.push(stage.id.as_str());
                    }
                }
            }
        }
        if visited == self.stages.len() {
            return Ok(());
        }
        let on_cycle = self
            .stages
            .iter()
            .find(|stage| in_degree.get(stage.id.as_str()).is_some_and(|degree| *degree > 0))
            .map(|stage| stage.id.clone())
            .unwrap_or_default();
        Err(PlanError::Cycle(on_cycle))
    }
}

impl StagePlan {
    fn numbers_valid(&self) -> bool {
        let wait_ok = match self.kind {
            StageKind::PipelineWarmup { max_wait_secs, .. } => is_time(max_wait_secs),
            _ => true,
        };
        wait_ok
            && is_time(self.weight)
            && is_time(self.failure.retry_delay_secs)
            && is_time(self.failure.stall_timeout_secs)
    }
}

/// Finite and not negative.
fn is_time(value: f32) -> bool {
    value.is_finite() && value >= 0.0
}

/// Only characters the built-in default font can draw.
fn is_printable_ascii(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_graphic() || c == ' ')
}

/// Inserts [`LoadingPlan`], or [`LoadingPlanError`] when the embedded file is invalid.
pub fn plugin(app: &mut App) {
    match LoadingPlan::embedded() {
        Ok(plan) => {
            app.insert_resource(plan);
        }
        Err(error) => {
            error!("loading plan is invalid: {error}");
            app.insert_resource(LoadingPlanError(error));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn embedded() -> LoadingPlan {
        LoadingPlan::embedded().expect("embedded plan is valid")
    }

    fn boot_mut(plan: &mut LoadingPlan) -> &mut ScreenPlan {
        plan.screens
            .iter_mut()
            .find(|screen| screen.screen == LoadingScreenId::Boot)
            .expect("boot screen")
    }

    fn stage_mut<'a>(plan: &'a mut LoadingPlan, id: &str) -> &'a mut StagePlan {
        boot_mut(plan)
            .stages
            .iter_mut()
            .find(|stage| stage.id == id)
            .expect("stage exists")
    }

    /// A small plan in RON: `boot_stages` is the inner text of Boot's `stages: [...]`.
    fn inline_plan(boot_stages: &str) -> String {
        const FAILURE: &str = "failure: (auto_retries: 0, retry_delay_secs: 0.0, stall_timeout_secs: 1.0, skippable: true)";
        format!(
            "(version: 1,
              presentation: (bar_ease_per_sec: 1.0, spinner_turns_per_sec: 1.0, text_fade_secs: 0.1,
                  character_feet_offset_m: 0.9, reveal_margin_m: 0.05, reveal_ease_per_sec: 4.0),
              screens: [
                (screen: Boot, min_display_secs: 0.0, fade_in_secs: 0.0, fade_out_secs: 0.0, exit: AwaitContinue,
                 stages: [{boot_stages}]),
                (screen: EnteringWorld, min_display_secs: 0.0, fade_in_secs: 0.0, fade_out_secs: 0.0, exit: Fade, stages: [
                    (id: \"world\", label: \"World\", headline: \"World\", kind: Stub, weight: 1.0, {FAILURE}),
                ]),
                (screen: EnteringRegion, min_display_secs: 0.0, fade_in_secs: 0.0, fade_out_secs: 0.0, exit: Fade, stages: [
                    (id: \"region\", label: \"Region\", headline: \"Region\", kind: Stub, weight: 1.0, {FAILURE}),
                ]),
              ])"
        )
    }

    fn stub(id: &str, after: &str) -> String {
        format!(
            "(id: \"{id}\", label: \"{id}\", headline: \"{id}\", kind: Stub, weight: 1.0, after: [{after}],
              failure: (auto_retries: 0, retry_delay_secs: 0.0, stall_timeout_secs: 1.0, skippable: true)),"
        )
    }

    #[test]
    fn embedded_plan_parses_and_validates() {
        let plan = embedded();
        assert_eq!(plan.version, 1);
        for id in LoadingScreenId::ALL {
            assert!(plan.screen(id).is_some(), "screen {id:?} missing");
        }
        assert!((plan.presentation.character_feet_offset_m - 0.9514).abs() < 1e-6);

        let boot = plan.screen(LoadingScreenId::Boot).expect("boot");
        assert!((boot.min_display_secs - 1.2).abs() < 1e-6);
        assert_eq!(boot.exit, ScreenExit::AwaitContinue, "boot hands off to the lobby");
        let ids: Vec<&str> = boot.stages.iter().map(|stage| stage.id.as_str()).collect();
        assert_eq!(
            ids,
            ["fonts", "manifests", "armour_parts", "cape_cloth", "visor_glow", "valley_scene", "settings", "audio_banks", "pipelines"]
        );
        let parts = &boot.stages[2];
        assert_eq!(parts.kind, StageKind::CharacterParts);
        assert!(parts.show_item_counts && parts.enabled && parts.show_in_checklist);
        assert_eq!(boot.stages[0].kind, StageKind::Collections(vec![CollectionKey::UiFonts]));
        let visor = &boot.stages[4];
        assert_eq!(visor.kind, StageKind::Collections(vec![CollectionKey::VisorMask]));
        assert!(visor.enabled && !visor.show_in_checklist && visor.failure.skippable, "cosmetic: hidden, skippable");
        let pipelines = &boot.stages[8];
        assert!(!pipelines.enabled);
        assert_eq!(
            pipelines.kind,
            StageKind::PipelineWarmup { confirm_frames: 5, max_wait_secs: 20.0 }
        );

        let entering = plan.screen(LoadingScreenId::EnteringWorld).expect("entering");
        assert!((entering.min_display_secs - 0.8).abs() < 1e-6);
        assert_eq!(entering.exit, ScreenExit::Fade, "entering the world keeps its veil fade");
        assert_eq!(entering.stages[0].kind, StageKind::Collections(vec![CollectionKey::GameAssets]));

        assert_eq!(LoadingScreenId::Boot.loading_state(), AppState::Boot);
        assert_eq!(LoadingScreenId::Boot.next_state(), AppState::MainMenu);
        assert_eq!(LoadingScreenId::EnteringWorld.loading_state(), AppState::LoadingGame);
        assert_eq!(LoadingScreenId::EnteringWorld.next_state(), AppState::InGame);
    }

    #[test]
    fn validate_rejects_duplicates_unknown_deps_and_cycles() {
        // The inline template itself is valid.
        let valid = inline_plan(&format!("{}{}", stub("a", ""), stub("b", "\"a\"")));
        assert!(LoadingPlan::parse(&valid).is_ok());

        assert!(matches!(LoadingPlan::parse("(version: 1"), Err(PlanError::Parse(_))));

        let duplicate = inline_plan(&format!("{}{}", stub("a", ""), stub("a", "")));
        assert_eq!(LoadingPlan::parse(&duplicate).err(), Some(PlanError::DuplicateStage("a".into())));

        let unknown = inline_plan(&stub("a", "\"ghost\""));
        assert_eq!(
            LoadingPlan::parse(&unknown).err(),
            Some(PlanError::UnknownDependency { stage: "a".into(), after: "ghost".into() })
        );

        let cycle = inline_plan(&format!("{}{}{}", stub("a", "\"c\""), stub("b", "\"a\""), stub("c", "\"b\"")));
        assert!(matches!(LoadingPlan::parse(&cycle), Err(PlanError::Cycle(_))));

        let self_cycle = inline_plan(&stub("a", "\"a\""));
        assert_eq!(LoadingPlan::parse(&self_cycle).err(), Some(PlanError::Cycle("a".into())));

        let mut missing = embedded();
        missing.screens.retain(|screen| screen.screen != LoadingScreenId::EnteringWorld);
        assert_eq!(missing.validate(), Err(PlanError::MissingScreen(LoadingScreenId::EnteringWorld)));

        let mut negative = embedded();
        stage_mut(&mut negative, "fonts").weight = -1.0;
        assert_eq!(negative.validate(), Err(PlanError::BadNumber("fonts".into())));

        let mut nan = embedded();
        stage_mut(&mut nan, "cape_cloth").failure.stall_timeout_secs = f32::NAN;
        assert_eq!(nan.validate(), Err(PlanError::BadNumber("cape_cloth".into())));

        let mut bad_time = embedded();
        boot_mut(&mut bad_time).min_display_secs = f32::INFINITY;
        assert_eq!(bad_time.validate(), Err(PlanError::BadNumber("Boot".into())));

        let mut zero_sum = embedded();
        for stage in &mut boot_mut(&mut zero_sum).stages {
            stage.weight = 0.0;
        }
        assert_eq!(zero_sum.validate(), Err(PlanError::BadNumber("Boot".into())));

        let mut two_counts = embedded();
        stage_mut(&mut two_counts, "fonts").show_item_counts = true;
        assert_eq!(two_counts.validate(), Err(PlanError::TwoCountStages(LoadingScreenId::Boot)));

        let mut bad_presentation = embedded();
        bad_presentation.presentation.reveal_margin_m = f32::NAN;
        assert_eq!(bad_presentation.validate(), Err(PlanError::BadNumber("presentation".into())));
    }

    #[test]
    fn exit_policy_parses_and_only_boot_may_wait() {
        let valid = inline_plan(&stub("a", ""));
        let plan = LoadingPlan::parse(&valid).expect("valid inline plan");
        assert_eq!(plan.screen(LoadingScreenId::Boot).map(|screen| screen.exit), Some(ScreenExit::AwaitContinue));
        assert_eq!(plan.screen(LoadingScreenId::EnteringWorld).map(|screen| screen.exit), Some(ScreenExit::Fade));

        let missing = valid.replacen("exit: AwaitContinue,", "", 1);
        assert!(matches!(LoadingPlan::parse(&missing), Err(PlanError::Parse(_))), "exit is required");

        let mut waiting_world = embedded();
        if let Some(screen) = waiting_world
            .screens
            .iter_mut()
            .find(|screen| screen.screen == LoadingScreenId::EnteringWorld)
        {
            screen.exit = ScreenExit::AwaitContinue;
        }
        assert_eq!(
            waiting_world.validate(),
            Err(PlanError::UnsupportedExit(LoadingScreenId::EnteringWorld))
        );
    }

    #[test]
    fn region_screens_load_catalog_then_manifest() {
        let plan = embedded();
        let region = plan.screen(LoadingScreenId::EnteringRegion).expect("entering region");
        assert_eq!(region.exit, ScreenExit::Fade);
        let kind_of = |screen: &ScreenPlan, id: &str| {
            screen.stages.iter().find(|stage| stage.id == id).map(|stage| (stage.kind.clone(), stage.enabled, stage.after.clone()))
        };
        assert_eq!(
            kind_of(region, "catalog"),
            Some((StageKind::Collections(vec![CollectionKey::RegionCatalog]), true, Vec::new()))
        );
        assert_eq!(
            kind_of(region, "manifest"),
            Some((StageKind::Collections(vec![CollectionKey::RegionManifest]), true, vec!["catalog".to_owned()]))
        );
        for planned in ["terrain", "foliage", "zones"] {
            assert_eq!(kind_of(region, planned).map(|(_, enabled, _)| enabled), Some(false), "{planned} is a disabled extension point");
        }
        assert!(region.stages.iter().any(|stage| stage.headline.contains(SUBJECT_PLACEHOLDER)));
        assert!(!region.stages.iter().any(|stage| stage.failure.skippable && stage.enabled), "a region cannot load half");

        // The first entry establishes the start region the same way.
        let world = plan.screen(LoadingScreenId::EnteringWorld).expect("entering world");
        assert!(kind_of(world, "region_catalog").is_some_and(|(_, enabled, _)| enabled));
        assert!(kind_of(world, "region_manifest").is_some_and(|(_, enabled, after)| enabled && after == ["region_catalog"]));

        assert_eq!(LoadingScreenId::EnteringRegion.loading_state(), AppState::LoadingRegion);
        assert_eq!(LoadingScreenId::EnteringRegion.next_state(), AppState::InGame);
    }

    #[test]
    fn subject_fills_the_placeholder() {
        let subject = LoadingSubject("Verdant Valley".to_owned());
        assert_eq!(LoadingSubject::fill(Some(&subject), "Entering {region}"), "Entering Verdant Valley");
        assert_eq!(LoadingSubject::fill(None, "Entering {region}"), "Entering");
        assert_eq!(LoadingSubject::fill(Some(&subject), "Building the level"), "Building the level");
    }

    #[test]
    fn validate_rejects_non_ascii_labels() {
        let mut plan = embedded();
        stage_mut(&mut plan, "fonts").label = "Fonts \u{b7} interface".to_owned();
        assert!(matches!(plan.validate(), Err(PlanError::NonAsciiText(_))));

        let mut headline = embedded();
        stage_mut(&mut headline, "manifests").headline = "Reading\tmanifests".to_owned();
        assert!(matches!(headline.validate(), Err(PlanError::NonAsciiText(_))));

        let mut ok = embedded();
        stage_mut(&mut ok, "fonts").label = "Fonts - interface (1/2)".to_owned();
        assert!(ok.validate().is_ok());
    }
}
