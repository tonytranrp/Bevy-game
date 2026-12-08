//! Architecture guard: scans the source text of `src/` and fails when a project rule from
//! `CLAUDE.md` is broken. The game is a binary crate, so these tests cannot import game code;
//! they read it as text with a small lexer (comments and strings never count).
//!
//! Rules:
//! 1. Layer imports: `utils <- sdk <- events <- logic <- scene` (a layer imports itself and below).
//! 2. Third-party game crates (the `[dependencies]` of `Cargo.toml`) only inside `src/sdk/`
//!    (test code may use the `[dev-dependencies]` anywhere).
//! 3. No blanket lint suppressions (`#![allow(..)]`, module-level `expect(dead_code)`).
//! 4. Every folder under `src/` has a `mod.rs`.
//! 5. `src/events/` holds types and registration only, no systems.
//! 6. Non-test source files stay under 600 lines (lines outside `#[cfg(test)]` items).
//! 7. Every order (`...Requested` in `src/events/messages/`) has a `MessageReader` handler in
//!    `src/logic/` or `src/scene/`, or is listed as planned below.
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

    use super::rules::{self, CrateAllowance, PlannedOrder};
    use super::source::{self, SourceFile};

    /// Rule 2 exceptions: where a third-party crate may be used outside `src/sdk/`.
    const CRATE_ALLOWANCES: &[CrateAllowance] = &[
        CrateAllowance {
            krate: "fastnoise_lite",
            path_prefix: "src/utils/",
            reason: "pure maths crate (noise); utils may use pure maths crates (CLAUDE.md layer table)",
        },
        CrateAllowance {
            krate: "bevy_enhanced_input",
            path_prefix: "src/logic/player/input.rs",
            reason: "agent C's file during the infra run; converted to sdk::input::prelude in the final pass",
        },
        // Converted to `sdk::input::prelude` by work item A3 (these entries go with it).
        CrateAllowance { krate: "bevy_enhanced_input", path_prefix: "src/logic/frontend/input.rs", reason: "until A3" },
        CrateAllowance { krate: "bevy_enhanced_input", path_prefix: "src/logic/loading/input.rs", reason: "until A3" },
        CrateAllowance { krate: "bevy_enhanced_input", path_prefix: "src/logic/lobby/mod.rs", reason: "until A3" },
        CrateAllowance { krate: "bevy_enhanced_input", path_prefix: "src/logic/state/pause.rs", reason: "until A3" },
        CrateAllowance { krate: "bevy_enhanced_input", path_prefix: "src/scene/ui/hud/controls_hint.rs", reason: "until A3" },
    ];

    /// Rule 3 exceptions: the blanket suppressions that exist today, as `(file, target)` where
    /// target is `inner` (`#![...]`) or `mod <name>`. The final pass removes them and empties
    /// this list; nothing may be added.
    const SUPPRESSION_ALLOWLIST: &[(&str, &str)] = &[
        ("src/events/mod.rs", "mod messages"),
        ("src/events/mod.rs", "mod triggers"),
        ("src/logic/camera/mod.rs", "mod zones"),
        ("src/logic/world/mod.rs", "mod persist"),
        ("src/sdk/camera/modes/mod.rs", "mod stubs"),
        ("src/sdk/camera/modifiers/mod.rs", "mod stubs"),
        ("src/sdk/save/dto/mod.rs", "mod world"),
        ("src/sdk/sky/mod.rs", "inner"),
        ("src/sdk/terrain/mod.rs", "inner"),
        ("src/utils/math/heightfield.rs", "inner"),
        ("src/utils/math/noise.rs", "inner"),
        ("src/utils/math/sun.rs", "inner"),
    ];

    /// Rule 5 exception: the dev-feature message logger generic over every message type.
    const EVENTS_ALLOWED: &[(&str, &str)] = &[("src/events/mod.rs", "MessageReader")];

    /// Rule 6 limit.
    const MAX_FILE_LINES: usize = 600;

    /// Rule 7: orders declared ahead of their handler.
    const PLANNED_ORDERS: &[PlannedOrder] = &[
        PlannedOrder {
            name: "DealDamageRequested",
            owner: "final pass (combat area is frozen in phase 1)",
            reason: "combat is not built yet",
        },
        PlannedOrder {
            name: "SpawnPlayerRequested",
            owner: "C / final pass events audit",
            reason: "the player is spawned on state entry today; the order is unused",
        },
        PlannedOrder {
            name: "PlacePlayerRequested",
            owner: "C",
            reason: "handled on infra/sentinel (contract C1); remove this entry when that branch merges",
        },
        PlannedOrder { name: "RebindRequested", owner: "A", reason: "handled by work item A8 (input rebinding)" },
    ];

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
        for order in PLANNED_ORDERS {
            assert!(!order.reason.is_empty() && !order.owner.is_empty(), "{} needs an owner and a reason", order.name);
        }
    }

    #[test]
    fn no_new_blanket_lint_suppressions() {
        let found = rules::blanket_suppressions(&files());
        let mut problems: Vec<String> = found
            .iter()
            .filter(|s| !SUPPRESSION_ALLOWLIST.contains(&(s.file.as_str(), s.target.as_str())))
            .map(|s| format!("{}:{}: blanket suppression on {} (use a per-item #[expect(lint, reason)])", s.file, s.line, s.target))
            .collect();
        for &(file, target) in SUPPRESSION_ALLOWLIST {
            if !found.iter().any(|s| s.file == file && s.target == target) {
                problems.push(format!("allow-list entry ({file}, {target}) is gone from the code: remove it from the list"));
            }
        }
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

    #[test]
    fn every_order_has_a_handler_or_is_planned() {
        let files = files();
        assert!(rules::declared_orders(&files).contains_key("PauseRequested"), "orders not found in src/events/messages/");
        fail_if_any("orders without handlers", &rules::orders_without_handlers(&files, PLANNED_ORDERS));
    }
}
