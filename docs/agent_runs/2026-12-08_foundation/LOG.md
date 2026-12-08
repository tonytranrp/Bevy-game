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
