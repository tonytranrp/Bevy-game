//! Architecture guard: scans the source text of `src/` and fails when a project rule from
//! `CLAUDE.md` is broken. The game is a binary crate, so these tests cannot import game code;
//! they read it as text with a small lexer (comments and strings never count).
//!
//! Rules:
//! 1. Layer imports: `utils <- sdk <- events <- logic <- scene` (a layer imports itself and below).
//! 2. Third-party game crates (the `[dependencies]` of `Cargo.toml`) only inside `src/sdk/`
//!    (test code may use the `[dev-dependencies]` anywhere).
//! 3. No blanket lint suppressions (`#![allow(..)]`; on a `mod` item: `allow(..)`, `expect(dead_code)`).
//! 4. Every folder under `src/` has a `mod.rs`.
//! 5. `src/events/` holds types and registration only, no systems.
//! 6. Source files stay at or under 600 lines (an inline test module counts; test-only files do not).
//! 7. Every declared event is sent, read or handled in non-test code outside `src/events/`, or
//!    listed as planned (the events audit, kept permanent). "Exactly one handler per order" needs
//!    the built schedules: `src/scene/order_handlers_tests.rs` checks it on the built game.
//!
//! Every exception list is exact: an entry that is no longer needed fails the test too, so the
//! lists only ever shrink. The parsers and rules are unit-tested on synthetic files in the
//! helper modules (`tests/architecture/*.rs`).

#[cfg(test)]
#[path = "architecture/lexer.rs"]
mod lexer;
#[cfg(test)]
#[path = "architecture/paths.rs"]
mod paths;
#[cfg(test)]
#[path = "architecture/rules.rs"]
mod rules;
#[cfg(test)]
#[path = "architecture/source.rs"]
mod source;

#[cfg(test)]
mod tree {
    use std::path::Path;

    use super::rules::{self, CrateAllowance, PlannedEvent};
    use super::source::{self, SourceFile};

    /// Rule 2 exceptions: where a third-party crate may be used outside `src/sdk/`.
    const CRATE_ALLOWANCES: &[CrateAllowance] = &[CrateAllowance {
        krate: "fastnoise_lite",
        path_prefix: "src/utils/",
        reason: "pure maths crate (noise); utils may use pure maths crates (CLAUDE.md layer table)",
    }];

    /// Rule 5 exception: the dev-feature message logger generic over every message type.
    const EVENTS_ALLOWED: &[(&str, &str)] = &[("src/events/mod.rs", "MessageReader")];

    /// Rule 6 limit.
    const MAX_FILE_LINES: usize = 600;

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
    }

    fn files() -> Vec<SourceFile> {
        let files = source::load_tree(root()).expect("read src/");
        assert!(files.len() > 50, "expected the whole source tree, found {} files", files.len());
        files
    }

    fn fail_if_any(rule: &str, problems: &[String]) {
        assert!(problems.is_empty(), "{rule}: {} problem(s):\n  {}", problems.len(), problems.join("\n  "));
    }

    #[test]
    fn layers_only_import_their_own_layer_and_below() {
        let problems: Vec<String> = rules::layer_imports(&files()).iter().map(ToString::to_string).collect();
        fail_if_any("layer imports (utils <- sdk <- events <- logic <- scene)", &problems);
    }

    #[test]
    fn third_party_crates_are_only_used_inside_sdk() {
        let cargo = std::fs::read_to_string(root().join("Cargo.toml")).expect("read Cargo.toml");
        let crates = rules::dependency_crates(&cargo);
        assert!(crates.iter().any(|c| c == "bevy_enhanced_input"), "Cargo.toml [dependencies] not parsed: {crates:?}");
        let dev_crates = rules::dev_dependency_crates(&cargo);
        assert!(dev_crates.iter().any(|c| c == "proptest"), "Cargo.toml [dev-dependencies] not parsed: {dev_crates:?}");
        let files = files();
        let mut problems: Vec<String> = rules::crates_outside_sdk(&files, &crates, &dev_crates, CRATE_ALLOWANCES)
            .iter()
            .map(ToString::to_string)
            .collect();
        problems.extend(
            rules::unused_crate_allowances(&files, CRATE_ALLOWANCES)
                .into_iter()
                .map(|entry| format!("allowance {entry} is not needed any more: remove it")),
        );
        fail_if_any("third-party crates outside src/sdk/", &problems);
    }

    #[test]
    fn crate_allowances_have_reasons() {
        for allowance in CRATE_ALLOWANCES {
            assert!(!allowance.reason.is_empty(), "{} needs a reason", allowance.path_prefix);
        }
    }

    #[test]
    fn no_blanket_lint_suppressions() {
        let problems: Vec<String> = rules::blanket_suppressions(&files())
            .iter()
            .map(|s| {
                format!(
                    "{}:{}: blanket suppression on {} (use a per-item #[expect(lint, reason)])",
                    s.file, s.line, s.target
                )
            })
            .collect();
        fail_if_any("blanket lint suppressions", &problems);
    }

    #[test]
    fn every_source_folder_has_a_mod_rs() {
        let dirs = source::source_dirs(root()).expect("list src/");
        fail_if_any("folders without mod.rs", &rules::folders_without_mod_rs(&dirs, &files()));
    }

    #[test]
    fn events_folder_holds_no_systems() {
        let problems: Vec<String> =
            rules::systems_in_events(&files(), EVENTS_ALLOWED).iter().map(ToString::to_string).collect();
        fail_if_any("systems in src/events/", &problems);
    }

    #[test]
    fn source_files_stay_under_the_size_limit() {
        fail_if_any("oversized files", &rules::oversized_files(&files(), MAX_FILE_LINES));
    }

    /// Rule 7: events declared ahead of their first sender / reader.
    const PLANNED_EVENTS: &[PlannedEvent] = &[
        PlannedEvent { name: "DealDamageRequested", reason: "combat is not built yet (combat area frozen)" },
        PlannedEvent { name: "HealthChanged", reason: "combat is not built yet" },
        PlannedEvent { name: "EntityDied", reason: "combat is not built yet" },
        PlannedEvent { name: "Damage", reason: "combat trigger, not built yet" },
        PlannedEvent {
            name: "CameraInteractionFinished",
            reason: "Design/GAME-Camera.md phase 2: sent when the interaction camera exists (its order is refused today)",
        },
        PlannedEvent {
            name: "CinematicFinished",
            reason: "Design/GAME-Camera.md phase 3: sent when cinematics exist (their order is refused today)",
        },
    ];

    #[test]
    fn every_event_is_used_or_planned() {
        let files = files();
        assert!(rules::declared_events(&files).contains_key("Footstep"), "events not found in src/events/");
        for event in PLANNED_EVENTS {
            assert!(!event.reason.is_empty(), "{} needs a reason", event.name);
        }
        fail_if_any("unused events", &rules::unused_events(&files, PLANNED_EVENTS));
    }
}
