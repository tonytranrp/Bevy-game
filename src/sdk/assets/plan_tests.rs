//! Tests of the loading plan: the embedded file, the schema and every validation rule.

use super::plan::*;
use crate::sdk::schedule::AppState;

#[test]
fn shared_loader_installs_the_plan_or_only_the_error() {
    use crate::sdk::assets::embedded::testing::{
        assert_broken_text_installs_error_and_fallback, assert_embedded_is_valid,
    };
    assert_eq!(assert_embedded_is_valid::<LoadingPlan>().version, 1);
    let message = assert_broken_text_installs_error_and_fallback::<LoadingPlan>();
    assert!(message.starts_with("cannot parse loading plan"), "{message}");
}

fn embedded() -> LoadingPlan {
    LoadingPlan::embedded().expect("embedded plan is valid")
}

fn boot_mut(plan: &mut LoadingPlan) -> &mut ScreenPlan {
    plan.screens.iter_mut().find(|screen| screen.screen == LoadingScreenId::Boot).expect("boot screen")
}

fn stage_mut<'a>(plan: &'a mut LoadingPlan, id: &str) -> &'a mut StagePlan {
    boot_mut(plan).stages.iter_mut().find(|stage| stage.id == id).expect("stage exists")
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
        [
            "fonts",
            "manifests",
            "armour_parts",
            "cape_cloth",
            "visor_glow",
            "valley_scene",
            "settings",
            "audio_banks",
            "pipelines"
        ]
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
    assert_eq!(pipelines.kind, StageKind::PipelineWarmup { confirm_frames: 5, max_wait_secs: 20.0 });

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
    if let Some(screen) =
        waiting_world.screens.iter_mut().find(|screen| screen.screen == LoadingScreenId::EnteringWorld)
    {
        screen.exit = ScreenExit::AwaitContinue;
    }
    assert_eq!(waiting_world.validate(), Err(PlanError::UnsupportedExit(LoadingScreenId::EnteringWorld)));
}

#[test]
fn region_screens_load_catalog_then_manifest() {
    let plan = embedded();
    let region = plan.screen(LoadingScreenId::EnteringRegion).expect("entering region");
    assert_eq!(region.exit, ScreenExit::Fade);
    let kind_of = |screen: &ScreenPlan, id: &str| {
        screen
            .stages
            .iter()
            .find(|stage| stage.id == id)
            .map(|stage| (stage.kind.clone(), stage.enabled, stage.after.clone()))
    };
    assert_eq!(
        kind_of(region, "catalog"),
        Some((StageKind::Collections(vec![CollectionKey::RegionCatalog]), true, Vec::new()))
    );
    assert_eq!(
        kind_of(region, "manifest"),
        Some((StageKind::Collections(vec![CollectionKey::RegionManifest]), true, vec!["catalog".to_owned()]))
    );
    assert_eq!(kind_of(region, "terrain"), Some((StageKind::TerrainBuild, true, vec!["manifest".to_owned()])));
    for planned in ["foliage", "zones"] {
        assert_eq!(
            kind_of(region, planned).map(|(_, enabled, _)| enabled),
            Some(false),
            "{planned} is a disabled extension point"
        );
    }
    assert!(region.stages.iter().any(|stage| stage.headline.contains(SUBJECT_PLACEHOLDER)));
    assert!(!region.stages.iter().any(|stage| stage.failure.skippable && stage.enabled), "a region cannot load half");

    // The first entry establishes the start region the same way.
    let world = plan.screen(LoadingScreenId::EnteringWorld).expect("entering world");
    assert_eq!(
        kind_of(world, "region_terrain"),
        Some((StageKind::TerrainBuild, true, vec!["region_manifest".to_owned()])),
        "the start region's ground builds behind the first loading screen"
    );
    assert!(kind_of(world, "region_catalog").is_some_and(|(_, enabled, _)| enabled));
    assert!(
        kind_of(world, "region_manifest").is_some_and(|(_, enabled, after)| enabled && after == ["region_catalog"])
    );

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
