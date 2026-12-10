//! The loading plan (stages per loading screen), from `assets/config/loading_plan.ron`,
//! embedded at compile time.
//!
//! The plan is parsed and validated while the app is built: it is needed before the
//! asset system has loaded anything (it says how to load the fonts). A valid plan is
//! inserted as [`LoadingPlan`]; an invalid one as [`LoadingPlanError`] (never a panic).
//!
//! This file holds the schema; the rules are in `plan_validate.rs` ([`PlanError`]) and the
//! tests in `plan_tests.rs`.

use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::schedule::AppState;

use super::embedded::{EmbeddedConfig, install_config, parse_ron};
pub use super::plan_validate::{LoadingPlanError, PlanError};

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
    /// Build the target region's terrain behind the loading screen (`sdk::terrain::prebuild`): done when the
    /// ground is ready (a failed build also completes: the arrival shows the placeholder ground).
    TerrainBuild,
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
    /// `handles::sentinel_lod::SentinelLodAssets`: the Sentinel's LOD levels + shadow proxy (owner: agent P).
    SentinelLod,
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

impl LoadingPlan {
    /// Parses and validates a plan.
    pub fn parse(text: &str) -> Result<Self, PlanError> {
        let plan: Self = parse_ron(text).map_err(PlanError::Parse)?;
        plan.validate()?;
        Ok(plan)
    }

    /// The plan compiled into the binary (test fixture; the app installs it through the shared loader).
    #[cfg(test)]
    pub fn embedded() -> Result<Self, PlanError> {
        Self::parse(PLAN_RON)
    }

    /// The entry of one loading screen.
    pub fn screen(&self, id: LoadingScreenId) -> Option<&ScreenPlan> {
        self.screens.iter().find(|screen| screen.screen == id)
    }
}

impl EmbeddedConfig for LoadingPlan {
    const CONFIG_NAME: &'static str = "loading plan";
    type Error = PlanError;
    type ErrorResource = LoadingPlanError;

    fn config_text() -> &'static str {
        PLAN_RON
    }

    fn parse_config(text: &str) -> Result<Self, PlanError> {
        Self::parse(text)
    }

    /// No fallback: without a plan the loading screens go to their fatal path (Quit only).
    fn config_fallback() -> Option<Self> {
        None
    }

    fn error_resource(error: PlanError) -> LoadingPlanError {
        LoadingPlanError(error)
    }
}

/// Inserts [`LoadingPlan`], or [`LoadingPlanError`] when the embedded file is invalid.
pub fn plugin(app: &mut App) {
    install_config::<LoadingPlan>(app);
}
