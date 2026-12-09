# Agent A (Foundation) log, infra run 2026-12-08

Branch `infra/foundation`, worktree `C:\Users\Tonyt\Documents\GitHub\Bevy game-worktrees\foundation`, base `f1d4de2`.
Shared build folder `C:/Users/Tonyt/Documents/GitHub/Bevy game/target`, `CARGO_BUILD_JOBS=4`.

## Reading (start of run)

- Board: `BOARD.md`, `CONTRACTS.md` (C1-C10, final-pass list), `MESSAGES.md`, `STATUS_B.md`, `STATUS_C.md`.
- `CLAUDE.md` (whole, identical to the main checkout), `README.md` (file tree), `Cargo.toml`, `clippy.toml`,
  `rust-toolchain.toml`, `.gitattributes`, `.gitignore`.
- Skills read fully: `bevy` (router), `bevy-core-concepts`, `bevy-ecs-systems` (+ `references/state-schedules.md`),
  `bevy-ecs-components`, `bevy-ecs-queries`, `bevy-testing` (+ all 3 references), `bevy-input-actions`
  (+ `references/action-model-and-rebinding.md`), `bevy-ui` (+ `gotchas.md`, `text.md`), `bevy-diagnostics-profiling`
  (+ all 3 references), `bevy-assets`, `bevy-custom-assets`, `bevy-cargo-features`, `bevy-migration-0-19-to-0-20`.
- Skills skimmed (front matter / description): `bevy-a11y`, `bevy-animation`, `bevy-audio`, `bevy-cameras`, `bevy-capture`,
  `bevy-fluent`, `bevy-pbr-materials`, `bevy-physics`, `bevy-porting`, `bevy-rendering`, `bevy-save-load`, `bevy-vfx`,
  `bevy-voxel-*`, `bevy-wasm-webgpu`, `similarity-rs`, `bevy-migration-0-17-to-0-18`, `bevy-migration-0-18-to-0-19`.
- Design: `Environment Design/06_tech_plan.md` (budget table: GPU 16.6 ms split shadows 3.0 / terrain 1.5 /
  grass+trees+rocks 4.5 / structures+props+characters 2.5 / water 1.0 / sky+fog+volumetrics 1.5 / post+UI 1.5 /
  headroom 1.1; CPU main thread < 8 ms; environment VRAM < ~5 GB; measured at fixed camera spots per region),
  `08_roadmap.md`, `GAME-Camera.md` sections 8-12, `Design/README.md` (menus).
- Code: `main.rs`, `events/mod.rs` + messages/triggers lists, `utils/**`, layer plugins, sky/terrain module heads.

## Baseline (f1d4de2)

- `cargo test --no-run`: builds in 4 m 39 s (dependencies already cached in the shared target folder).
- Third-party crates used outside `src/sdk/` on the base commit (`git grep -l "\b<crate>::" f1d4de2 -- src tools`):
  only `bevy_enhanced_input` (6 files: `logic/{frontend/input, loading/input, lobby/mod, player/input, state/pause}.rs`,
  `scene/ui/hud/controls_hint.rs`) and `fastnoise_lite` (`utils/math/noise.rs`, pure maths, allowed in utils).
- Orders without a `MessageReader` in logic/scene: `DealDamageRequested`, `PlacePlayerRequested`, `RebindRequested`,
  `SpawnPlayerRequested`.
- Blanket suppressions today: `#![allow(dead_code, unused_imports)]` in `sdk/sky/mod.rs`, `sdk/terrain/mod.rs`;
  `#![allow(dead_code)]` in `utils/math/{heightfield,noise,sun}.rs`; `#[expect(dead_code)]` on `mod messages` /
  `mod triggers` (`events/mod.rs`), `mod world` (`sdk/save/dto/mod.rs`); `#[cfg_attr(not(test), expect(dead_code))]`
  on `mod zones` (`logic/camera/mod.rs`), `mod persist` (`logic/world/mod.rs`), `mod stubs`
  (`sdk/camera/modes/mod.rs`, `sdk/camera/modifiers/mod.rs`).
- Only file over 600 lines: `sdk/assets/plan.rs` (649).

## A1. Architecture guard tests

Design (2026-12-08):
- `tests/architecture.rs` (integration test, binary crate so it reads source text) + helper modules under
  `tests/architecture/` pulled in with `#[cfg(test)] #[path = ...] mod` (so clippy's test allowances apply).
- `lexer.rs`: blanks comments (line, nested block, doc) and string / raw-string / byte-string / char literal
  contents while keeping byte offsets and newlines; tokenizer (idents incl. `$crate`, `::`, punctuation).
- `source.rs`: `SourceFile` (rel path, module path from the file layout, tokens, `#[cfg(test)]` item ranges,
  inline `mod x { }` ranges so `super::` resolves right inside `mod tests`), `mark_test_only` (files declared
  with `#[cfg(test)] mod x;`, recursively).
- `paths.rs`: expands `use` trees (groups, nesting, multi-line, `self`, `as`, `*`, leading `::`) and finds
  qualified paths in code (path starts only: not after `::` or `.`); resolves `crate`/`$crate`/`self`/`super`.
- `rules.rs`: one pure function per rule returning violations, with unit tests on synthetic files that prove each
  rule fails when broken and passes when respected.
- Every exception list is exact (a stale entry fails), so the lists only shrink.
- Rule 6 counts lines outside `#[cfg(test)]` items (a test module at the bottom of a file does not count); test-only
  files do not count at all.
- Rule 7 counts a reader only in non-test code (`#[cfg(test)]` items and test-only files are skipped); the reader's
  last generic argument (after lifetimes) is the message type.
- First run: all 56 tests (48 parser/rule unit tests + 8 tree checks) passed. Then the size rule was changed to
  count every line of non-test files (an inline `mod tests` counts; only test-only files are exempt), as the brief
  expects `plan.rs` (649) to fail; `sdk/assets/plan.rs` was split by responsibility:
  `plan.rs` (schema, parse, plugin; `CollectionKey` untouched in place for C6), `plan_validate.rs`
  (`PlanError`, `LoadingPlanError`, every rule; re-exported from `plan`, so all `plan::X` paths still resolve),
  `plan_tests.rs` (`#[cfg(test)]`, the tests unchanged).
- clippy found 4 issues in the new test helpers (too_many_lines in the lexer -> split into a `Stripper` cursor
  with one method per construct; ptr_arg; format_collect; match_same_arms): fixed.
- Note for later edits: Python `open(.., 'w')` on Windows writes CRLF and expands escapes inside heredocs; the
  working tree is CRLF anyway (core.autocrlf), `.gitattributes` `text=auto` normalises on commit. Use the Edit tool
  or binary-mode Python for exact text.

## A2. Continuous integration

Design: `.github/workflows/ci.yml`, ubuntu-latest, checkout `lfs: false`; Linux deps from Bevy 0.20.1
`docs/linux_dependencies.md` (registry copy): `g++ pkg-config libx11-dev libasound2-dev libudev-dev
libxkbcommon-x11-0` + `libwayland-dev libxkbcommon-dev` (wayland is on through `default_platform`). Toolchain:
`rustup toolchain install` with no argument installs the `rust-toolchain.toml` toolchain and its components (rustup
1.28 stopped auto-installing; this is the documented replacement: blog.rust-lang.org/2025/03/02/Rustup-1.28.0,
rust-lang/rustup#4212). Matrix job `game` (default / `--features dev`): clippy all targets -D warnings, then tests;
job `tools`: clippy + test for mesh_lod, visor_mask, terrain_bake. `Swatinem/rust-cache@v2` keyed per leg,
`concurrency` cancel-in-progress, `--locked`, `CARGO_PROFILE_{DEV,TEST}_DEBUG=0` and a "free disk space" step (the
runner has ~14 GB free; Bevy with opt-level 3 deps twice would not fit with full debug info).
YAML validated with Python `yaml.safe_load` (jobs/steps listed as expected).

LFS audit (git lfs ls-files: 19 files: `*.blend`, `assets/Rig/export/*.glb`, TestRegion `heightmap.r16`,
`normal.png`, `slope.png`): grep over `src/`, `tools/`, `tests/` for every test that opens a file:
- `sdk/assets/stages.rs` test reads `assets/Arms/textures/Image_0.jpg` (NOT LFS: `git check-attr` = unspecified).
- `tools/visor_mask` `committed_mask_matches_regenerated` reads `Image_0.jpg` + `Image_0_visor_mask.png` (not LFS).
- `sdk/terrain/loader.rs` tests write their own 3x3 `.r16` under `target/`; `sdk/world/tests.rs` writes fixtures to a
  temp dir; `sdk/assets/handles/{region,visor}.rs`, `scene/characters/sentinel/frontend.rs` load non-LFS assets
  (RON / JSON manifests / jpg / png outside `Regions/**/terrain`).
- Result: no test on f1d4de2 needs LFS data. Agent C's planned `tests/rig_golden` will read
  `Sentinel_Rig.glb` (LFS): helper `utils::testing::{is_lfs_pointer, is_lfs_pointer_bytes, lfs_asset_available}`
  added with unit tests (pointer text, real bytes, missing file) for that.
- B asked (12:48) whether test code may use proptest / tempfile outside sdk: rule 2 now also parses
  `[dev-dependencies]`; a dev-dependency crate is allowed in test code (`#[cfg(test)]` items, test-only files)
  anywhere, never in production code (unit test `dev_dependencies_are_allowed_in_test_code_only`).
- Build-lock note: the shared target folder serialises the three agents' builds; a gate run waited ~40 min on
  "Blocking waiting for file lock on build directory" (partly my own earlier background test run). While waiting,
  later items were drafted OUTSIDE the tree (scratchpad), because the architecture test scans every file under
  `src/` (an undeclared draft file would be checked and a draft folder without `mod.rs` would fail rule 4).

## Design notes for the next items (written while the A1 gates ran)

- A3: `sdk/input/prelude.rs` re-exports `Start Fire Ongoing Complete Cancel`, `Action ActionEvents`,
  `ActionOf Actions Binding BindingOf Bindings`, `ContextActivity`, `TriggerState` (tests build `Start<A>` events),
  plus the game's contexts/actions, `binding_label`, `CursorLock`.
- A4: `sdk/assets/embedded.rs`: generic `EmbeddedConfig` (own error type + error resource, optional fallback),
  `install_config`, `install_config_from_text` (tests), `parse_ron`; the world-flavoured `EmbeddedData` /
  `DataError<T>` / `install` moved unchanged in signature, with a blanket `impl<T: EmbeddedData> EmbeddedConfig`.
  Test helpers `embedded::testing::{assert_embedded_is_valid, assert_broken_text_installs_error_and_fallback}`.
  Sky / terrain / frontend / plan implement `EmbeddedConfig` with their existing error enums and resources.
  Only intended difference: the error log line is now uniform ("<name> is invalid, using the fallback: ..." or
  "... (no fallback)").
- Layer consequence: tuning structs need serde, so they live in `sdk/assets` (`ui_tuning.rs`, `lobby_tuning.rs`,
  `perf_budget.rs`), not in `scene`/`logic` (rule 2).
- A7: toast stack = pure `scene/ui/notifications/stack.rs` (queue, ages, fades, overflow policy, proptest) +
  ECS mirror; shown in `MainMenu` and `InGame` (playing and paused), queued during loading screens; real time;
  nodes `DespawnOnExit` of the state they were shown in.
- A8: button actions only (axis actions with per-binding modifiers refused as `NotRebindable`); stable ids
  `gameplay.jump`, `menu.back`, ...; `BindingProfile` (serde RON, version 1) + `rebind`/`validate` (pure,
  proptest); `InputActionId` on action entities; handler in new `logic/input` (sdk cannot read events);
  `RebindRefused { action, binding, reason: RebindRefusal }` new fact.
- A9: pure stats/budget in `utils/diagnostics` (nearest-rank percentiles, verdicts PASS/FAIL/N/A, GPU span sums
  over top-level render spans); config `sdk/assets/perf_budget.rs`; runner `scene/diagnostics/perf.rs` (dev).
  The plan's terrain / foliage / structures / water GPU items have no render pass of their own: reported N/A.

## Gate results for A1 + A2 (combined tree, 12:53-13:40)

- `cargo clippy --all-targets -- -D warnings`: exit 0.
- `cargo clippy --all-targets --features dev -- -D warnings`: exit 0.
- `cargo test`: 374 passed, 1 failed (2 binaries): the new architecture test caught `tempfile::tempdir` in the
  test-only `src/utils/testing.rs` (tempfile was not yet in `[dev-dependencies]`). Fixed by adding
  `tempfile` to `[dev-dependencies]` (it is a real finding of rule 2, not a test bug).
- `cargo test --features dev`: 376 passed, 1 failed (same).
- tools: `clippy -p mesh_lod`: exit 0, `test -p mesh_lod`: 0 tests; visor_mask clippy exit 0 (rest ran after my
  Cargo.toml edits; re-run at the end).
- Commits: A1 `0d34112`, A2 `be872d5`. They were committed before the re-run with the dev-dependency fix because the
  shared build lock made every gate run take 15-40 min; the fix is verified by the next full gate run (A3-A5).

## A3. Input prelude

- `sdk/input/prelude.rs`: only what code outside `sdk` uses (a binary crate rejects unused `pub use`):
  `Start`, `ActionOf`, `Binding`, `Bindings` (+ `BindingOf`, `ContextActivity`, `TriggerState` under `cfg(test)`),
  the game contexts / actions those files use, `binding_label`, `CursorLock`. The final pass adds `Action`,
  `ActionEvents`, `Actions` when converting `logic/player/input.rs`.
- Converted: `logic/{frontend/input, loading/input, lobby/mod, state/pause}.rs`, `scene/ui/hud/controls_hint.rs`.
  The architecture allowance list now has exactly one `bevy_enhanced_input` entry (`logic/player/input.rs`, C).
- `sdk/input/mod.rs` keeps the re-exports C's `logic/player/input.rs` and `scene/characters/player/spawn.rs` use
  (`Aim Look Move Recenter Sprint SwitchShoulder Zoom GameplayInput gameplay_context`, ...).

## A4. Shared embedded loader

- `sdk/assets/embedded.rs` (moved from `sdk/world/embedded.rs`, which is now a one-line `pub use` shim).
  `EmbeddedData` / `DataError` / `install` keep their exact signatures. New: `EmbeddedConfig` (own error type +
  error resource + optional fallback), `install_config`, `install_config_from_text`, `parse_ron`, and test
  helpers in `embedded::testing`.
- Ported: sky (`SkyTuningError`), terrain (`TerrainTuningErrorResource`), frontend (`FrontEndTuningError`), loading
  plan (`LoadingPlanError`, no fallback). Same error enums and resources, same fallbacks; RON formats unchanged.
  Intended differences: the log line is uniform ("<name> is invalid, using the fallback: <error>" or
  "<name> is invalid (no fallback): <error>"); the frontend line no longer says "instant" (the fallback doc does).
- New tests per config: `shared_loader_installs_the_file_or_error_and_fallback` (sky, terrain, frontend) and
  `shared_loader_installs_the_plan_or_only_the_error`; the existing out-of-range tests stay.
- Dev live reload: not added for these four (camera already has one; cheap only where a dev panel edits values).

## A5. Dependencies

- Proof of non-use (`git grep -n "\b<crate>::" f1d4de2 -- src tools`, and again on the branch): `bevy_rand`,
  `bevy_mod_outline`, `vleue_navigator`, `smallvec`, `bitflags`, `criterion` have no hit; `bevy_seedling` and
  `bevy_hanabi` only appear in doc comments of the stubs (`sdk/audio/cues.rs`, `sdk/render/vfx.rs`);
  `bevy_inspector_egui`, `bevy_mod_debugdump`: no hit (dev optionals never wired).
- Kept on purpose: `serde_json` (C reported production use in sdk on its branch, 12:53), `tempfile` as an optional
  dependency enabled by `dev` (`sdk/camera/dev_reload.rs` writes the RON atomically) plus `[dev-dependencies]`.
- HEADS-UP posted to ALL at 13:26 before the commit.
- `tools/mesh_lod`: its unused `meshopt`, `gltf`, `glam`, `serde_json` dependencies are removed too (A10: the stub
  now says "not implemented" on stderr and exits 2).

## A6-A10 (implemented together while the build lock queued; details)

- A6 tests: `logic/lobby/tests.rs` (11: open/close, ready -> countdown ticks [2,1,0] -> MatchStarting + PlayRequested once,
  configured length, cancel, toggle twice, same-frame toggles, unknown seats, intro gate, input observers,
  fallback without tuning, helpers); `logic/state/tests.rs` (9: pause freezes Time<Virtual> + releases the mouse +
  facts, resume, wrong-state requests, focus loss, quit from all 5 states, gameplay context off / menu context on
  while paused (real `sdk::input::InputPlugin` + Bevy input), main menu from pause, play/return flow + facts,
  region loading); `logic/loading/tests.rs` (9 + proptest: `after` order incl. disabled deps, progress monotonic and
  in 0..=1, non-skippable skip refused, skip finishes, retry restarts / completes once input exists, retry/skip of a
  non-blocked stage or a non-stage ignored, missing plan fatal, `{region}` headline, stage entities scoped);
  `sdk/schedule/tests.rs` (5: FrontEnd compute, no exit between Boot and MainMenu, sub-states only under their
  parent and reset on re-entry, intro set with the parent, GameSet order); `sdk/input/cursor.rs` (3: wanted lock,
  focus loss releases and focus gain does not re-lock, only a left click re-locks and only when wanted).
  Tuning moved to RON: `assets/config/lobby.ron` (`LobbyTuning`, replaces `LobbySettings`), `assets/config/ui.ron`
  (`UiTuning`: pause menu + HUD text sizes, notifications).
  `cargo llvm-cov`: not installed (not installed on purpose, per brief); no coverage numbers.
- A7: `scene/ui/notifications/{mod,stack,tests}.rs` (pure stack + proptest; ECS tests: shows and expires on time,
  max visible + newest on top, loading screens queue, leaving the state removes its toasts, fade). Menus:
  `scene/ui/menus::report_closed(MenuId)` replaces the four identical OnExit systems; the error panel reports
  `MenuClosed` from an `On<Despawn<ErrorPanel>>` observer, which also fixes two missing reports (a panel replaced by
  another stage's panel, and a panel removed when its loading state ends).
  `OpenMenu` / `CloseMenu`: NOT implemented (menus follow states; a stack would duplicate the state machine). Kept
  (C10). Recommendation for the final pass: implement them with the first menu that is not a state (Settings,
  `MenuId::Settings`) as a small stack inside `GameState::Paused` / `HubIntro::Ready`, or delete them.
- A8: see the CLAUDE.md "Input" section. 1 new fact `RebindRefused`; `RebindRequested` gained docs (fields
  unchanged). Prompts on "Entering the world" and the error panel read `Res<BindingProfile>`.
- A9: harness written; run results below.
- A10: `sdk/audio`, `sdk/render/vfx.rs`, `post/`, `utils/debug` docs say "planned, not a dependency yet";
  `tools/mesh_lod` has no dependencies, prints "not implemented yet" to stderr and exits 2.

## Independent review (general-purpose subagent, read-only, no cargo) and answers

1. Rebind conflicts ignored the axis actions (Jump -> W accepted): FIXED (`bindings::reserved_inputs`, test).
2. Possible default-build dead code in `perf_budget` / tuning error fields: FIXED (`perf_budget` dev-only; the two
   error-resource fields use a plain `#[expect(dead_code, reason)]` like `FrontEndTuningError`).
3. Perf harness restarted on region travel: FIXED (begin only when no run exists).
4. GPU totals may mix frames: ANSWERED: each sample sums the spans with a NEW measurement that frame; render
   diagnostics arrive with a delay but per frame together; the CSV lets this be checked (left as is, noted).
5. New actions act on defaults for a frame: FIXED (applied in `PreUpdate` before `EnhancedInputSystems::Prepare`).
6. Dev-only `gameplay.free_camera` would fail validation of a saved profile in release: FIXED (ignored, kept).
7. `title.continue` reported as unknown: FIXED (`NotRebindable`, docs).
8. Empty "Crouch: " hint line: FIXED (no line without a keyboard/mouse binding, like the prompts).
9. Hard-coded toast padding/border/radius: FIXED (ui.ron); `ui.ron` header path fixed. z-index stays a named const.
10. Missing docs on some public items: added for the plugins and `RebindRefused` fields.
Architecture guard: rule 7 is "at least one" (documented; the final pass replaces it with a schedule check);
`cfg(all(test, ..))` now counts as test-only; `[dependencies.x]` and `[target.'..'.dependencies]` are parsed;
`#![cfg_attr(.., allow(..))]` / `expect(dead_code)` are caught; counters saturate; `cr"..."` raw strings are lexed;
the rule-6 doc fixed. `#[path]` modules keep file-based module paths (only `utils/math/cast.rs` uses `#[path]`,
same layer; noted as a known limit). CI: `cache-on-failure: true` added.
Untested paths: error-panel close reporting, lobby fallback, quit from all states: tests added.

## Gate run 2 (whole A3-A10 tree, 14:19-14:55) and fixes

- clippy default: exit 0; clippy dev: exit 0.
- `cargo test`: 388 passed, 14 failed (all in the new tests). Causes and fixes:
  - test bugs: messages read more than two updates after they were written (Bevy keeps a message two updates):
    lobby cancel, loading skip, rebind refusals now drain after every update;
  - `logic/state/tests.rs`: `App::update` does not run `Plugin::finish`; `bevy_enhanced_input` registers its
    context instances there ("Resource does not exist" in its `register` observer). The harness now calls
    `app.finish(); app.cleanup();` like `App::run`;
  - REAL BUG found by `ready_starts_the_countdown_which_ticks_then_starts_the_match`: after the countdown sent
    `PlayRequested`, the still-ready lobby started a second countdown (ticks 2, 1, 0, 2, 1, ...) if the state did not
    change at once. `Lobby` gains `started: bool`: once the match starts, ready changes are ignored and no new
    countdown starts until the next hub visit (the resource is rebuilt on `OnEnter(MainMenu)`);
  - REAL BUG in my rebind grammar: `clear:keyboard_mouse` was refused (`_` not allowed); fixed + test;
  - the live HUD hint read "Move: D A W S" (binding spawn order); the WASD bindings now spawn in prompt order.

## Final gate run (16:00-16:55, whole tree, after the review fixes)

- `cargo clippy --all-targets -- -D warnings`: exit 0 (0 warnings).
- `cargo clippy --all-targets --features dev -- -D warnings`: exit 0.
- `cargo test --features dev`: bevy_game 410 passed, 0 failed; architecture 60 passed, 0 failed.
- `cargo test`: bevy_game 401 passed, 1 failed: `sdk::assets::stages::tests::retry_reloads_failed_dependency`
  (pre-existing test, unchanged by me; "Path not found .../tex.jpg" right after the test wrote the file, under
  heavy machine load; it passed in the two earlier runs today). Re-run + 5 isolated runs below.
- tools: clippy mesh_lod / visor_mask / terrain_bake exit 0; tests 0 / 5 / 28 passed, 0 failed.
- A5 numbers: Cargo.lock 795 -> 692 packages (-103). Commit `64f1b0b`.
- `cargo test` re-run on the same tree (`1536952`): bevy_game 402 passed, 0 failed; architecture 60 passed, 0 failed.
  So `retry_reloads_failed_dependency` is flaky under machine load (failed 1 of 4 full runs today, all others
  passed); 5 isolated re-runs below. Not changed by me; recorded as a follow-up.

## A9 perf harness run 1 (TestRegion, game lock 17:18-17:20, dev profile = our crate opt-level 1, deps opt-level 3)

Command: `BEVY_ASSET_ROOT=<worktree> SENTINEL_AUTO_CONTINUE_SECS=1 SENTINEL_AUTO_READY_SECS=1 SENTINEL_TERRAIN_TEST=1
SENTINEL_PERF_RUN=1` on a private copy of `target/debug/bevy_game.exe` (so other agents' link steps are not blocked).
Flow seen in the log: boot -> lobby -> game, terrain built (144 chunks x 4 LODs) and ready in 5 s, then spots 0-3 of
camera.ron with 120 warm-up + 600 sampled frames each, summary written to
`<shared target>/perf/1796786433/{perf.csv,summary.ron}`, AppExit (exit code 0). Player = capsule (C's Sentinel not
on this branch). Results (p95):

| spot | frame ms | CPU main ms | GPU total ms | shadows | sky/fog | post+UI | entities | meshes |
|---|---|---|---|---|---|---|---|---|
| 0 valley overview | 63.2 FAIL | 8.73 FAIL | 13.25 PASS | 0.10* | 2.04 FAIL | 1.65 FAIL | 1552 | 726 |
| 1 plateau rim | 55.2 FAIL | 9.11 FAIL | 10.17 PASS | 0.10* | 2.07 FAIL | 1.54 FAIL | 1552 | 726 |
| 2 valley floor | 65.6 FAIL | 9.11 FAIL | 11.67 PASS | 0.11* | 2.32 FAIL | 1.59 FAIL | 1552 | 726 |
| 3 high ridge | 73.7 FAIL | 9.46 FAIL | 14.49 PASS | 0.11* | 2.77 FAIL | 1.82 FAIL | 1552 | 726 |

40 lines: 16 FAIL, 16 N/A (terrain / foliage / structures / water have no pass of their own), 8 PASS.
(*) The shadow figure was implausibly low next to B's dev log (`per_view_shadow_pass` 1-2 ms): the harness read only
the LATEST measurement of each span path per frame, but a pass recorded several times per frame (cascades / views)
adds several measurements with the same path. Fixed (sum every new measurement of a path); re-run below.
Frame time (40-75 ms) is far above GPU (10-15 ms) + main-thread CPU (5-9 ms): the rest is render-world CPU
(extraction / prepare / graph encoding) and present, in a non-release build; a release-profile run is the real gate.

## A9 perf harness run 2 (after the per-path measurement fix; game lock 17:32-17:34; exit 0)

Output `<shared target>/perf/1796787292/{perf.csv,summary.ron}`. p95 values (ms):

| spot | frame | CPU main | GPU total | shadows (3.0) | sky/fog (1.5) | post+UI (1.5) | entities | meshes |
|---|---|---|---|---|---|---|---|---|
| 0 valley overview | 69.7 FAIL | 9.63 FAIL | 16.84 FAIL | 1.95 PASS | 2.32 FAIL | 1.77 FAIL | 1552 | 726 |
| 1 plateau rim | 55.8 FAIL | 9.38 FAIL | 13.53 PASS | 2.47 PASS | 2.16 FAIL | 1.63 FAIL | 1552 | 726 |
| 2 valley floor | 68.5 FAIL | 10.02 FAIL | 17.15 FAIL | 3.56 FAIL | 2.67 FAIL | 1.70 FAIL | 1552 | 726 |
| 3 high ridge | 64.7 FAIL | 9.13 FAIL | 15.85 PASS | 1.72 PASS | 2.56 FAIL | 1.74 FAIL | 1552 | 726 |

40 lines: 19 FAIL, 5 PASS, 16 N/A. Shadows now 1.7-3.6 ms (matches the 1-2 ms+ of B's per-pass dev log; run 1 was the
bug). Caveats: a dev-profile build (our crate opt-level 1) with `--features dev` (egui, event logging, physics debug
render), the shared machine busy with two other agents' builds, vsync/present unknown, the GPU of this machine is not
necessarily the plan's RTX 3060 class. The numbers show the harness works end to end; they are not the budget verdict
for the game (that needs a release build on the target PC, after the merge, with the Sentinel).

## Final state

- Commits: A1 `0d34112`, A2 `be872d5`, A5 + A10 `64f1b0b`, A3/A4/A6/A7/A8/A9 + review fixes `1536952`,
  perf measurement fix `8ddc015`, this log.
- Gates on `1536952` (`8ddc015` only changes the dev-only `scene/diagnostics/perf.rs`):
  clippy default exit 0; clippy dev exit 0 (also on `8ddc015`); `cargo test` 402 + 60 passed (second run; the first
  run had the one flaky pre-existing test); `cargo test --features dev` 410 + 60 passed (also on `8ddc015`);
  tools clippy exit 0 and tests 0 / 5 / 28 passed.
- Flaky `sdk::assets::stages::tests::retry_reloads_failed_dependency`: 4 isolated runs after the failure all passed.
- REPORT.md: the harness does not let a sub-agent write report files, so the report is my final reply to COORD
  (COORD may save it as `docs/agent_runs/2026-12-08_foundation/REPORT.md`).

## Final pass (whole tree, after the merge at 470e572)

- Item 4 `6d6eb16`: `logic/player/input.rs` reads `Action` / `ActionEvents` / `Actions` and the gameplay actions from
  `sdk::input::prelude`; the last `bevy_enhanced_input` allowance outside `src/sdk` is gone.
- Item 5 `0ca39a7`: `sdk/world/embedded.rs` shim removed; every import names `sdk::assets::embedded`.
- Item 7 `e872918`: the flaky `retry_reloads_failed_dependency` was the Bevy file watcher (on with `--features dev`)
  reloading `tex.jpg` on its own thread while the test wrote it, racing the retry. The retry tests' `AssetPlugin` now
  sets `watch_for_changes_override: Some(false)`. 20/20 isolated dev runs + 2 full dev suites passed.
- Item 6 `44af543`: settings section `input_bindings` (`sdk/input/settings.rs`): rebinds only, validated on load
  (bad id / binding / conflict -> warn + `SettingsFileProblem`, defaults stay), apply rebinds live actions.
- Item 3 `19d16b9`: `src/scene/order_handlers_tests.rs` builds the whole game headless and checks, from each system's
  access to `Messages<T>`, that every `...Requested` has exactly one reader (planned: `DealDamageRequested`; dev-only:
  `RegionUnlockRequested`). The settings order handler is now a normal reader + an exclusive apply step.
- Item 2 `634b866`: deleted `SpawnPlayerRequested`, `OpenMenu`, `CloseMenu`, `Interacted`, `FocusGained`, `FocusLost`;
  renamed `ChangeSetting` -> `ChangeSettingRequested`; wired `InputDeviceChanged` (`sdk/input/devices`). Architecture
  rule 7 is now "every event is used or planned"; the old text "order has a reader" rule is gone.
- Item 1 `7aced20`: no blanket suppressions left (allow-list removed); dead code deleted, made test-only, moved to its
  only user (`tools/terrain_bake/src/bake_noise.rs`) or given an item-level `expect(dead_code, reason)`.
- Gates on `7aced20`: clippy `--all-targets -D warnings` default + dev exit 0; `cargo test` 530 + architecture 56;
  `cargo test --features dev` 538 + 56; tools clippy clean, tests 0 / 5 / 31.
- Smoke run (game lock, dev build, auto env vars, TestRegion, 120 s): Boot -> MainMenu -> LoadingGame -> InGame,
  "the rigged Sentinel is bound", 0 ERROR, 0 panics, 4 known WARN (VerdantValley files not made yet); the
  `input_bindings` section is read at start (`rebound:{}`).
