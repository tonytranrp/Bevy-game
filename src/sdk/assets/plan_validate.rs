//! The loading plan's rules: every check the loading runner relies on, as [`PlanError`]s.
//! Pure: no ECS access, nothing panics.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use super::plan::{LoadingPlan, LoadingScreenId, PresentationTuning, ScreenExit, ScreenPlan, StageKind, StagePlan};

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
