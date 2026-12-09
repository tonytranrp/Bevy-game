//! The architecture rules as pure functions over [`SourceFile`]s. Each returns the list of
//! violations (empty = rule respected). `tests/architecture.rs` runs them on the real tree;
//! the unit tests below run them on synthetic files to prove every rule catches its violation.

use std::collections::{BTreeMap, BTreeSet};

use super::paths::{named_paths, resolve_crate_path};
use super::source::{SourceFile, attribute_texts_before, layer_rank};

/// One broken rule, printable as `file:line: message`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Violation {
    pub file: String,
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for Violation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.message)
    }
}

fn violation(file: &SourceFile, offset: usize, message: String) -> Violation {
    Violation { file: file.rel_path.clone(), line: file.line(offset), message }
}

/// Rule 1: a file may only import its own layer and the layers below it
/// (`utils <- sdk <- events <- logic <- scene`).
pub fn layer_imports(files: &[SourceFile]) -> Vec<Violation> {
    let mut out = BTreeSet::new();
    for file in files {
        let Some(layer) = file.layer() else { continue };
        let Some(rank) = layer_rank(layer) else { continue };
        for path in named_paths(file) {
            let module = file.module_at(path.offset);
            let Some(absolute) = resolve_crate_path(&path, &module) else { continue };
            let Some(target) = absolute.first() else { continue };
            let Some(target_rank) = layer_rank(target) else { continue };
            if target_rank > rank {
                out.insert(violation(
                    file,
                    path.offset,
                    format!("`{}` imports `crate::{}`: {layer} may not import {target}", path.display(), absolute.join("::")),
                ));
            }
        }
    }
    out.into_iter().collect()
}

/// Crate names (as Rust identifiers: `-` becomes `_`) of the `[dependencies]` table.
pub fn dependency_crates(cargo_toml: &str) -> Vec<String> {
    table_crates(cargo_toml, "[dependencies]")
}

/// Crate names of the `[dev-dependencies]` table (test-only crates).
pub fn dev_dependency_crates(cargo_toml: &str) -> Vec<String> {
    table_crates(cargo_toml, "[dev-dependencies]")
}

/// Crate names (as Rust identifiers: `-` becomes `_`) of one dependency table (`table` is
/// `[dependencies]` or `[dev-dependencies]`), also from its platform-specific form
/// `[target.'..'.dependencies]` and from `[dependencies.<crate>]` sub-tables.
fn table_crates(cargo_toml: &str, table: &str) -> Vec<String> {
    let name = table.trim_start_matches('[').trim_end_matches(']');
    let mut crates = Vec::new();
    let mut inside = false;
    for line in cargo_toml.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            let header = line.trim_start_matches('[').trim_end_matches(']');
            inside = header == name || (header.starts_with("target.") && header.ends_with(&format!(".{name}")));
            if let Some(krate) = header.strip_prefix(&format!("{name}.")) {
                crates.push(krate.trim_matches('"').replace('-', "_"));
            }
            continue;
        }
        if !inside || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, _)) = line.split_once('=') else { continue };
        let name = name.trim().split('.').next().unwrap_or_default().trim().trim_matches('"');
        if !name.is_empty() {
            crates.push(name.replace('-', "_"));
        }
    }
    crates
}

/// Where a third-party crate may be used outside `src/sdk/`.
pub struct CrateAllowance {
    /// Crate identifier (`_` form).
    pub krate: &'static str,
    /// Either a layer folder (`src/utils/`) or one file (`src/logic/player/input.rs`).
    pub path_prefix: &'static str,
    /// Why this is allowed.
    pub reason: &'static str,
}

/// Rule 2: third-party game crates are imported only inside `src/sdk/`. `bevy` is allowed
/// everywhere; test code may also use the crates of `[dev-dependencies]` (`dev_crates`, e.g.
/// `proptest`, `tempfile`) anywhere; `allowances` lists the documented exceptions.
pub fn crates_outside_sdk(
    files: &[SourceFile],
    crates: &[String],
    dev_crates: &[String],
    allowances: &[CrateAllowance],
) -> Vec<Violation> {
    let mut out = BTreeSet::new();
    for file in files {
        if file.rel_path.starts_with("src/sdk/") {
            continue;
        }
        for path in named_paths(file) {
            let Some(first) = path.first() else { continue };
            if first == "bevy" || !crates.iter().any(|krate| krate == first) {
                continue;
            }
            if file.is_test_at(path.offset) && dev_crates.iter().any(|krate| krate == first) {
                continue;
            }
            let allowed = allowances.iter().any(|a| a.krate == first && file.rel_path.starts_with(a.path_prefix));
            if !allowed {
                out.insert(violation(
                    file,
                    path.offset,
                    format!("uses third-party crate `{first}` (`{}`) outside src/sdk/: wrap it in an sdk module", path.display()),
                ));
            }
        }
    }
    out.into_iter().collect()
}

/// Allowances in `allowances` that no file needs any more (keeps the list exact).
pub fn unused_crate_allowances(files: &[SourceFile], allowances: &[CrateAllowance]) -> Vec<String> {
    allowances
        .iter()
        .filter(|a| {
            !files.iter().any(|file| {
                file.rel_path.starts_with(a.path_prefix) && named_paths(file).iter().any(|p| p.first() == Some(a.krate))
            })
        })
        .map(|a| format!("{} -> {}", a.path_prefix, a.krate))
        .collect()
}

/// A lint suppression found in the code: file, line, the attribute text and the item it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suppression {
    pub file: String,
    pub line: usize,
    /// `inner` for `#![...]` at the top of a module, or `mod <name>` for an attribute on a module.
    pub target: String,
}

/// Rule 3: blanket lint suppressions: every `#![allow(...)]`, every `#![expect(dead_code ...)]`
/// and every `expect(dead_code)` (also through `cfg_attr`) on a `mod` item.
pub fn blanket_suppressions(files: &[SourceFile]) -> Vec<Suppression> {
    let mut out = Vec::new();
    for file in files {
        let tokens = &file.tokens;
        for (i, token) in tokens.iter().enumerate() {
            // Inner attributes: `#` `!` `[` ...
            if token.is("#") && tokens.get(i + 1).is_some_and(|t| t.is("!")) && tokens.get(i + 2).is_some_and(|t| t.is("[")) {
                let text = inner_attribute_text(tokens, i + 2);
                let allow = text.starts_with("allow(") || (text.starts_with("cfg_attr(") && text.contains("allow("));
                let expect_dead_code = (text.starts_with("expect(") || text.starts_with("cfg_attr(")) && text.contains("expect(dead_code");
                if allow || expect_dead_code {
                    out.push(Suppression { file: file.rel_path.clone(), line: file.line(token.offset), target: "inner".to_owned() });
                }
                continue;
            }
            if !token.is("mod") {
                continue;
            }
            let Some(name) = tokens.get(i + 1).filter(|t| t.is_ident()) else { continue };
            for (hash, text) in attribute_texts_before(tokens, i) {
                let is_dead_code_expect = text.contains("expect(dead_code") || (text.starts_with("allow(") && text.contains("dead_code"));
                if is_dead_code_expect {
                    out.push(Suppression {
                        file: file.rel_path.clone(),
                        line: file.line(tokens[hash].offset),
                        target: format!("mod {}", name.text),
                    });
                }
            }
        }
    }
    out
}

/// Text inside `[...]` starting at the `[` token, without whitespace.
fn inner_attribute_text(tokens: &[super::lexer::Token], open: usize) -> String {
    let mut depth = 0usize;
    let mut text = String::new();
    for token in tokens.iter().skip(open) {
        if token.is("[") {
            depth += 1;
            if depth == 1 {
                continue;
            }
        } else if token.is("]") {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                break;
            }
        }
        text.push_str(&token.text);
    }
    text
}

/// Rule 4: every directory under `src/` has a `mod.rs`.
pub fn folders_without_mod_rs(dirs: &[String], files: &[SourceFile]) -> Vec<String> {
    dirs.iter()
        .filter(|dir| !files.iter().any(|f| f.rel_path == format!("{dir}/mod.rs")))
        .cloned()
        .collect()
}

/// System-only names that must not appear in `src/events/` (it holds types and registration).
pub const SYSTEM_TOKENS: [&str; 5] = ["MessageReader", "Query", "Commands", "Res", "ResMut"];

/// Rule 5: `src/events/` holds no systems. `allowed` lists `(file, token)` pairs for the
/// registration code (the dev message logger).
pub fn systems_in_events(files: &[SourceFile], allowed: &[(&str, &str)]) -> Vec<Violation> {
    let mut out = Vec::new();
    for file in files.iter().filter(|f| f.rel_path.starts_with("src/events/")) {
        for (i, token) in file.tokens.iter().enumerate() {
            let Some(&name) = SYSTEM_TOKENS.iter().find(|&&name| token.is(name)) else { continue };
            // `Res` / `Query` / `ResMut` / `MessageReader` only count as a type (`Name<`);
            // `Commands` counts anywhere.
            let is_type = file.tokens.get(i + 1).is_some_and(|t| t.is("<"));
            if name != "Commands" && !is_type {
                continue;
            }
            if allowed.iter().any(|&(f, t)| f == file.rel_path && t == name) {
                continue;
            }
            out.push(violation(file, token.offset, format!("`{name}` in src/events/: handlers and systems belong in logic/ or scene/")));
        }
    }
    out
}

/// Rule 6: source files longer than `max_lines` (an inline `mod tests` counts: move big test
/// modules to their own `tests.rs`); test-only files are not limited.
pub fn oversized_files(files: &[SourceFile], max_lines: usize) -> Vec<String> {
    files
        .iter()
        .filter_map(|file| {
            let lines = file.counted_lines();
            (lines > max_lines).then(|| format!("{}: {lines} lines (max {max_lines}): split it by responsibility", file.rel_path))
        })
        .collect()
}

/// Order types (`pub struct ...Requested`) declared in `src/events/messages/`, with their file.
pub fn declared_orders(files: &[SourceFile]) -> BTreeMap<String, String> {
    let mut orders = BTreeMap::new();
    for file in files.iter().filter(|f| f.rel_path.starts_with("src/events/messages/")) {
        for (i, token) in file.tokens.iter().enumerate() {
            if !token.is("struct") {
                continue;
            }
            let Some(name) = file.tokens.get(i + 1) else { continue };
            if name.text.ends_with("Requested") {
                orders.insert(name.text.clone(), file.rel_path.clone());
            }
        }
    }
    orders
}

/// Message types read with `MessageReader<..., T>` in non-test code under `src/logic/` and
/// `src/scene/`: the last generic argument's last path segment.
pub fn handled_messages(files: &[SourceFile]) -> BTreeSet<String> {
    let mut handled = BTreeSet::new();
    for file in files.iter().filter(|f| f.rel_path.starts_with("src/logic/") || f.rel_path.starts_with("src/scene/")) {
        let tokens = &file.tokens;
        for (i, token) in tokens.iter().enumerate() {
            if !token.is("MessageReader") || !tokens.get(i + 1).is_some_and(|t| t.is("<")) || file.is_test_at(token.offset) {
                continue;
            }
            // Collect the generic arguments up to the matching `>`; one slot per argument
            // holding its last top-level identifier (lifetimes, a trailing comma leave the
            // message type as the last filled slot).
            let mut depth = 0usize;
            let mut slots: Vec<Option<String>> = vec![None];
            for t in tokens.iter().skip(i + 1) {
                match t.text.as_str() {
                    "<" => depth += 1,
                    ">" => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            break;
                        }
                    }
                    "," if depth == 1 => slots.push(None),
                    _ if t.is_ident() && depth == 1 => {
                        if let Some(slot) = slots.last_mut() {
                            *slot = Some(t.text.clone());
                        }
                    }
                    _ => {}
                }
            }
            if let Some(name) = slots.into_iter().rev().flatten().next() {
                handled.insert(name);
            }
        }
    }
    handled
}

/// A planned order: declared now, handled later.
pub struct PlannedOrder {
    pub name: &'static str,
    pub owner: &'static str,
    pub reason: &'static str,
}

/// Rule 7: every declared order has a reader in logic/scene or is in the planned list; and
/// every planned entry is still declared and still unhandled (the list stays exact).
pub fn orders_without_handlers(files: &[SourceFile], planned: &[PlannedOrder]) -> Vec<String> {
    let orders = declared_orders(files);
    let handled = handled_messages(files);
    let mut out = Vec::new();
    for (order, file) in &orders {
        let is_planned = planned.iter().any(|p| p.name == order);
        let is_handled = handled.contains(order);
        if !is_handled && !is_planned {
            out.push(format!("{order} ({file}) has no MessageReader handler in logic/ or scene/ and is not in the planned list"));
        }
        if is_handled && is_planned {
            out.push(format!("{order} is handled now: remove it from the planned list"));
        }
    }
    for p in planned {
        if !orders.contains_key(p.name) {
            out.push(format!("planned order {} is not declared in src/events/messages/: remove it from the list", p.name));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, text: &str) -> SourceFile {
        SourceFile::new(path, text)
    }

    // --- rule 1 -------------------------------------------------------------------------

    #[test]
    fn layer_rule_passes_for_downward_imports() {
        let files = [
            file("src/scene/ui/x.rs", "use crate::{logic::a, events::b, sdk::c, utils::d, scene::e};"),
            file("src/logic/x.rs", "use crate::events::messages::app::PauseRequested; use super::y;"),
            file("src/utils/math/x.rs", "use bevy::prelude::*; use super::cast;"),
            file("src/main.rs", "mod scene; use crate::scene::ScenePlugin;"),
        ];
        assert_eq!(layer_imports(&files), []);
    }

    #[test]
    fn layer_rule_fails_for_upward_use() {
        let files = [file("src/logic/x.rs", "use bevy::prelude::*;\nuse crate::scene::ui::Theme;\n")];
        let violations = layer_imports(&files);
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].line, 2);
        assert!(violations[0].message.contains("logic may not import scene"), "{}", violations[0]);
    }

    #[test]
    fn layer_rule_fails_inside_groups_and_multi_line_uses() {
        let files = [file("src/sdk/x.rs", "use crate::{\n    utils::ok,\n    events::{\n        messages::app::X,\n    },\n};")];
        let violations = layer_imports(&files);
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(violations[0].message.contains("sdk may not import events"));
    }

    #[test]
    fn layer_rule_fails_for_qualified_paths_in_code() {
        let files = [file("src/utils/x.rs", "fn f() { let _ = crate::sdk::input::CursorLock::default(); }")];
        assert_eq!(layer_imports(&files).len(), 1);
    }

    #[test]
    fn layer_rule_fails_for_super_paths_that_climb_out_of_the_layer() {
        let files = [file("src/events/messages/app.rs", "use super::super::super::logic::x;")];
        let violations = layer_imports(&files);
        assert_eq!(violations.len(), 1, "{violations:?}");
    }

    #[test]
    fn layer_rule_ignores_comments_and_strings() {
        let files = [file("src/utils/x.rs", "// use crate::scene::x;\nconst S: &str = \"crate::scene::y\";")];
        assert_eq!(layer_imports(&files), []);
    }

    // --- rule 2 -------------------------------------------------------------------------

    const CARGO: &str = "[package]\nname = \"g\"\n\n[dependencies]\n# comment\nbevy = { version = \"0.20\" }\n\
                         bevy-tnua = \"0.33\"\nbevy_enhanced_input = { version = \"0.27\" }\nfastnoise-lite = \"1\"\n\
                         serde.workspace = true\ntempfile = { version = \"3\", optional = true }\n\n\
                         [dev-dependencies]\nproptest = \"1\"\ntempfile = \"3\"\n";

    #[test]
    fn dependency_list_reads_target_tables_and_sub_tables() {
        let cargo = "[dependencies]
bevy = \"1\"
[dependencies.serde-json]
version = \"1\"
                     [target.'cfg(windows)'.dependencies]
winapi = \"0.3\"
[target.'cfg(unix)'.dev-dependencies]
nix = \"1\"
";
        assert_eq!(dependency_crates(cargo), ["bevy", "serde_json", "winapi"]);
        assert_eq!(dev_dependency_crates(cargo), ["nix"]);
    }

    #[test]
    fn dependency_list_reads_only_the_dependencies_table() {
        assert_eq!(dependency_crates(CARGO), ["bevy", "bevy_tnua", "bevy_enhanced_input", "fastnoise_lite", "serde", "tempfile"]);
        assert_eq!(dev_dependency_crates(CARGO), ["proptest", "tempfile"]);
    }

    const ALLOW: [CrateAllowance; 2] = [
        CrateAllowance { krate: "fastnoise_lite", path_prefix: "src/utils/", reason: "pure maths" },
        CrateAllowance { krate: "bevy_enhanced_input", path_prefix: "src/logic/player/input.rs", reason: "final pass" },
    ];

    #[test]
    fn crate_rule_passes_for_sdk_bevy_and_allowances() {
        let crates = dependency_crates(CARGO);
        let files = [
            file("src/sdk/input/mod.rs", "use bevy_enhanced_input::prelude::*;"),
            file("src/logic/x.rs", "use bevy::prelude::*; use proptest::prelude::*;"),
            file("src/utils/math/noise.rs", "use fastnoise_lite::FastNoiseLite;"),
            file("src/logic/player/input.rs", "use bevy_enhanced_input::prelude::*;"),
        ];
        assert_eq!(crates_outside_sdk(&files, &crates, &dev_dependency_crates(CARGO), &ALLOW), []);
        assert!(unused_crate_allowances(&files, &ALLOW).is_empty());
    }

    #[test]
    fn crate_rule_fails_outside_sdk() {
        let crates = dependency_crates(CARGO);
        let files = [
            file("src/logic/lobby/mod.rs", "use bevy_enhanced_input::prelude::*;"),
            file("src/scene/x.rs", "fn f() { serde::de::Error::custom(1); }"),
            file("src/logic/y.rs", "use fastnoise_lite::FastNoiseLite;"),
        ];
        let violations = crates_outside_sdk(&files, &crates, &dev_dependency_crates(CARGO), &ALLOW);
        assert_eq!(violations.len(), 3, "{violations:?}");
    }

    #[test]
    fn dev_dependencies_are_allowed_in_test_code_only() {
        let crates = dependency_crates(CARGO);
        let dev = dev_dependency_crates(CARGO);
        let text = "fn real() { let _ = tempfile::tempdir(); }\n#[cfg(test)]\nmod tests {\n    fn t() { let _ = tempfile::tempdir(); }\n}\n";
        let violations = crates_outside_sdk(&[file("src/logic/save/mod.rs", text)], &crates, &dev, &ALLOW);
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert_eq!(violations[0].line, 1, "only the production use is reported");
    }

    #[test]
    fn unused_allowances_are_reported() {
        let files = [file("src/logic/player/input.rs", "use crate::sdk::input::prelude::*;")];
        assert_eq!(unused_crate_allowances(&files, &ALLOW).len(), 2);
    }

    // --- rule 3 -------------------------------------------------------------------------

    #[test]
    fn suppression_rule_finds_inner_allows_and_mod_level_dead_code() {
        let text = "#![allow(dead_code, reason = \"x\")]\n\
                    #[expect(dead_code, reason = \"y\")]\npub mod a;\n\
                    #[cfg_attr(not(test), expect(dead_code, reason = \"z\"))]\nmod b;\n\
                    #[expect(clippy::too_many_lines, reason = \"w\")]\nfn ok() {}\n\
                    #[expect(dead_code, reason = \"v\")]\nfn item_level_is_fine() {}\n";
        let found = blanket_suppressions(&[file("src/sdk/x.rs", text)]);
        let targets: Vec<&str> = found.iter().map(|s| s.target.as_str()).collect();
        assert_eq!(targets, ["inner", "mod a", "mod b"]);
        assert_eq!(found[1].line, 2);
    }

    #[test]
    fn suppression_rule_finds_cfg_attr_inner_allows() {
        let text = "#![cfg_attr(not(test), allow(unused_imports))]
#![cfg_attr(test, expect(dead_code, reason = \"x\"))]
fn f() {}
";
        assert_eq!(blanket_suppressions(&[file("src/sdk/x.rs", text)]).len(), 2);
    }

    #[test]
    fn suppression_rule_ignores_inner_expect_of_other_lints_and_inner_doc() {
        let text = "//! Doc.\n#![expect(clippy::cast_precision_loss, reason = \"x\")]\nfn f() {}\n";
        assert!(blanket_suppressions(&[file("src/sdk/x.rs", text)]).is_empty());
    }

    // --- rule 4 -------------------------------------------------------------------------

    #[test]
    fn folder_rule_reports_folders_without_mod_rs() {
        let files = [file("src/logic/mod.rs", ""), file("src/logic/a/b.rs", "")];
        let dirs = vec!["src/logic".to_owned(), "src/logic/a".to_owned()];
        assert_eq!(folders_without_mod_rs(&dirs, &files), ["src/logic/a"]);
    }

    // --- rule 5 -------------------------------------------------------------------------

    #[test]
    fn events_rule_fails_for_systems_and_allows_registration() {
        let allowed = [("src/events/mod.rs", "MessageReader")];
        let ok = [
            file("src/events/mod.rs", "fn log<M>(mut reader: MessageReader<M>) {}"),
            file("src/events/messages/app.rs", "#[derive(Message)] pub struct Res; pub struct Commands2;"),
        ];
        assert_eq!(systems_in_events(&ok, &allowed), []);
        let bad = [file("src/events/messages/app.rs", "fn handle(q: Query<&Transform>, mut commands: Commands, r: ResMut<X>) {}")];
        assert_eq!(systems_in_events(&bad, &allowed).len(), 3);
    }

    // --- rule 6 -------------------------------------------------------------------------

    #[test]
    fn size_rule_counts_every_line_of_non_test_files() {
        let code = "fn f() {}\n".repeat(3);
        let tests = "#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n";
        let files = [file("src/sdk/big.rs", &format!("{code}{tests}")), file("src/sdk/ok.rs", &code)];
        assert_eq!(oversized_files(&files, 6), ["src/sdk/big.rs: 7 lines (max 6): split it by responsibility"]);
        assert!(oversized_files(&files, 7).is_empty());
    }

    #[test]
    fn size_rule_skips_test_only_files() {
        let mut big = file("src/sdk/tests.rs", &"fn t() {}\n".repeat(10));
        big.test_only = true;
        assert!(oversized_files(&[big], 4).is_empty());
    }

    // --- rule 7 -------------------------------------------------------------------------

    const PLANNED: [PlannedOrder; 1] = [PlannedOrder { name: "LaterRequested", owner: "A", reason: "test" }];

    fn order_files(handler: &str) -> Vec<SourceFile> {
        vec![
            file("src/events/messages/app.rs", "#[derive(Message)]\npub struct PauseRequested;\npub struct LaterRequested { pub x: u8 }\n"),
            file("src/logic/state/pause.rs", handler),
        ]
    }

    #[test]
    fn order_rule_passes_with_a_handler_or_a_planned_entry() {
        let files = order_files("fn h(mut r: MessageReader<'_, '_, messages::app::PauseRequested>) {}");
        assert_eq!(orders_without_handlers(&files, &PLANNED), Vec::<String>::new());
    }

    #[test]
    fn order_rule_fails_without_a_handler() {
        let files = order_files("fn h() {}");
        let problems = orders_without_handlers(&files, &PLANNED);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("PauseRequested"));
    }

    #[test]
    fn order_rule_ignores_readers_in_test_code() {
        let files = order_files("#[cfg(test)]\nmod tests {\n    fn h(mut r: MessageReader<PauseRequested>) {}\n}\n");
        assert_eq!(orders_without_handlers(&files, &PLANNED).len(), 1);
    }

    #[test]
    fn order_rule_fails_for_stale_planned_entries() {
        let files = order_files("fn h(a: MessageReader<PauseRequested>, b: MessageReader<LaterRequested>) {}");
        let problems = orders_without_handlers(&files, &PLANNED);
        assert_eq!(problems, ["LaterRequested is handled now: remove it from the planned list"]);
        let missing = [PlannedOrder { name: "GoneRequested", owner: "A", reason: "test" }];
        let files = order_files("fn h(a: MessageReader<PauseRequested>, b: MessageReader<LaterRequested>) {}");
        assert_eq!(orders_without_handlers(&files, &missing).len(), 1);
    }

    #[test]
    fn multi_line_readers_count() {
        let files = order_files("fn h(\n    mut r: MessageReader<\n        PauseRequested,\n    >,\n) {}");
        assert_eq!(handled_messages(&files).into_iter().collect::<Vec<_>>(), ["PauseRequested"]);
    }
}
