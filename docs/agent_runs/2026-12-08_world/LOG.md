# Agent B (World and persistence) log, 2026-12-08

## 12:15 Reading

- Board: BOARD.md, CONTRACTS.md, MESSAGES.md, STATUS_A/C.
- CLAUDE.md (whole; World, Terrain and sky, States and pause, Loading twice), README.md (tree, world/save/settings).
- Skills read fully: bevy (router), bevy-save-load (+ 3 references), bevy-testing (+ messages/async and
  visual-regression references), bevy-core-concepts, bevy-ecs-systems, bevy-ecs-components; gotchas of
  bevy-ecs-queries, bevy-assets, bevy-custom-assets, bevy-pbr-materials, bevy-rendering. Skimmed the rest
  (names/descriptions).
- Design: 05_living_world, 06_tech_plan, 08_roadmap read; 01/02/03/07 skimmed (regions, valley layout, pipeline).
- Code read: all of src/sdk/world, src/sdk/save, src/sdk/settings, src/logic/{world,time_weather,energy,chemistry}
  (tests skimmed), src/scene/world/**, src/sdk/terrain/{mod,desc,heightmap,query,build,tests(harness)},
  src/sdk/sky/{mod,atmosphere,sun,fog}, src/sdk/assets/handles/region.rs, src/sdk/assets/loaders/region_manifest.rs,
  src/scene/camera/spawn.rs, src/scene/characters/player/spawn.rs, src/logic/player/{mod,components}.rs,
  src/logic/state/pause.rs, src/logic/camera/orders.rs (profile handler), src/events/{mod.rs, messages/{world,
  energy,chemistry,settings,player,ui}.rs, triggers/world.rs}, assets/config/{regions,terrain}.ron,
  assets/Regions/{TestRegion,VerdantValley}/region.ron.
- Crate sources checked: ron 0.12.3 (`ron::value::RawValue` exists: keeps a sub-value's RON text; `ron::Value`
  cannot hold enums), bevy_app 0.20.1 MainScheduleOrder (StateTransition runs BEFORE PreStartup: the initial
  OnEnter(Boot) runs before any Startup system), bevy_state 0.20.1.

Facts that shape the design:
- Heightmap samples - 1 must be a multiple of `chunk_cells` (128).
- `TerrainData` (queries) exists from the build start; the collider arrives later (`TerrainBuildProgress.collider_ready`).
- A missing heightmap file already ends in `TerrainFailed` (begin_terrain_builds checks `load_state.is_failed()`).
- `leave_game` (A) unpauses `Time<Virtual>` on OnExit(InGame): a load from the pause menu does not stay frozen.
- `tempfile` is a normal dependency today, unused by code: asked A to keep it (tests only).
- `src/utils/**` is A's: the checksum goes into `src/sdk/save/storage/` (brief said utils; contracts win on ownership).

## 12:25 B1 design

- `sdk/world/ground.rs`: `RegionGround { placeholder }` marker on the region's walkable ground root.
- `sdk/world/manifest.rs`: terrain section gains optional `collider` (default true) and `lod_distances_m`.
- `scene/world/regions/`: on `RegionEntered` spawn the terrain root (`TerrainDesc` from the manifest, size override
  = manifest size, `RegionGround`, `RegionScoped`) and a `Sky` (`RegionScoped`). If the terrain fails (missing
  file = not baked, or bad data) it is replaced by a placeholder ground: a generated `Heightmap` (`Assets::add`)
  that passes through every manifest content height (inverse distance weighting), so pads, sites, nodes and
  stations stand on it and the gather range rule still works; `warn!` + `ShowNotification`. Placeholder visuals
  (child mesh per data entity, `On<Add<T>>`), state-driven materials (site state, node depleted, pad unlocked),
  sizes and colours from `assets/config/region_visuals.ron`. Pad sensor (pure horizontal distance + height band
  with re-arm margin) -> `TeleportPadEntered`. Refusal facts -> `ShowNotification` (Display on every reason).
- `logic/world/placement.rs` (rules, so saves can see a pending placement): `RegionEntered` /
  `LocalTeleportCompleted` (and later a save load) queue a placement; it is sent as `PlacePlayerRequested` once a
  `Player` exists AND the region ground has its collider (or after `arrival.ground_wait_secs` real seconds), with y
  snapped to the ground (+ clearance). Tuning: `regions.ron` `arrival` section. Proposed to C on the board (C1
  refinement: send side only).
- Demo level + point light become the "no region" fallback only (InGame without a region): never an empty screen.
- Dev `SENTINEL_TERRAIN_TEST=1`: inserts `ResumeRegion(test_region at its entry point)` so "Entering the world"
  goes to TestRegion through the normal region path; diagnostics and perf log stay.
- Tests: placeholder heightmap (unit + proptest), pad sensor hysteresis (unit + proptest), refusal text mapping,
  placement (once with right at, pending until spawn, replaced by a later entry, snap, timeout), visuals (add ->
  visual, state change -> material), headless end to end (enter, travel, scoped despawn).
- Risks: terrain build is async (a 1537^2 map takes seconds); IDW bull's-eye flats around points (placeholder only).

## 12:35-13:05 Implementation B1-B6 (one pass, gates queued behind A and C on the shared target)

- B1 first test run (cargo test, default features): 332 passed, 2 failed:
  - toasts read too late (messages live two frames): the test app now copies every `ShowNotification` into a
    resource in `Last`;
  - pad sensor saw no movement: it read `GlobalTransform`, which the headless world app never propagates. Pads and
    the player are root entities (same convention as gather.rs), so the sensor reads `Transform` (no frame lag).
- Layer fix found by reading A's 12:28 answer: config structs with `serde` derives may not live in logic/scene.
  `RegionVisuals` -> `sdk/world/config/visuals.rs`, `SavePolicy` -> `sdk/save/policy.rs`, `SettingsPolicy` ->
  `sdk/settings/policy.rs`, `FallbackSceneConfig` -> `sdk/world/config/lighting.rs`. A confirmed (12:51) that test
  code may use dev-dependencies (proptest, tempfile) anywhere.
- Decision (B1): grounding. The manifest heights are estimates; with baked terrain a pad 5 m above the ground would
  never fire the pad sensor (height band) and a node 5 m off would fail the 3D gather range. `logic/world/grounding.rs`
  moves every region data entity onto the ground once the ground collider exists (once per entry). Placement snaps
  the player the same way (C ACKed the C1 refinement at 12:53; C holds the body still until ground is under it,
  timeout 8 s; asked C for >= 20 s to match `arrival.ground_wait_secs`).
- Decision (B2): `TimeOfDayOverride` replaces the old fixed dev arc (`sun_state_for_hour`, removed with its test:
  the feature it tested no longer exists; the override is tested in `logic/time_weather/sky.rs`). The override
  feeds `SunSample` too, so solar output agrees with the sky.
- Decision (B3): `std::fs::rename` on Windows (Rust 1.97.1 std source, `sys/fs/windows.rs`) = `MoveFileExW(
  MOVEFILE_REPLACE_EXISTING)`, falling back to `FileRenameInfoEx` with POSIX semantics on access denied: a
  same-volume replace in one call. Backups rotate before the rename; a damaged or newer current file is never made
  a backup (it could push out the good one) but set aside as `.corrupt-<n>`; a newer file is never replaced by an
  older backup on load (UnsupportedVersion, no fallback).
- Decision (B3): a load in game always re-enters the saved region (even the current one) through the normal life
  cycle, so region entities are rebuilt from the restored ledgers; the saved spot reaches the player through
  `ArrivalOverride` -> placement.
- Decision (B4): the settings file is plain RON (no checksum envelope) because players edit it by hand; a checksum
  would turn every hand edit into "damaged". Sections are kept as `ron::value::RawValue`, so unknown and newer
  sections survive byte for byte. `ChangeSetting` refuses out-of-range values instead of clamping (the caller
  learns why). The `graphics` profile applies through `CameraProfileRequested` (camera code untouched).
- Decision (B4): settings load synchronously in a `LoadSettings` schedule inserted before `StateTransition` in the
  startup labels: `OnEnter(Boot)` runs before `PreStartup` (bevy_app 0.20.1 main_schedule.rs), so a `Startup`
  system would be too late for the boot screen.
- Decision (B6): `scene/world/frontend` (stage lights) and `levels/hub.rs` (pedestal) are the frozen front end
  (CONTRACTS section 1); only the fallback level and its light moved to `lighting.ron`.

## 13:05-14:02 Gates, round 1 (shared target: every run queues behind A and C)

- `cargo clippy --all-targets -- -D warnings` (13:05): 11 errors: dead code of test-only helpers (`SaveJobs::is_idle`,
  `SettingsWriter::is_clean`, `game::decode`, `fnv1a64`, `roots_in`, `SettingsRegistry::keys` -> `#[cfg(test)]` or a
  per-item `cfg_attr(..., expect(dead_code))`), two `expect(dead_code)` in `logic/chemistry/inventory.rs` now
  unfulfilled (the save system uses `stacks` / `set_count` for real: removed), `single_match_else`,
  `struct_excessive_bools` on the flat camera settings DTO (per-item `expect` with reason), a doc backtick,
  `unnecessary_wraps` on a test migration step (must match the fn signature: `expect`). Then one more: a test-only
  import (`envelope::open` in game.rs). Before: E0106 (lifetime on `envelope::open`), a misplaced test block,
  unused re-exports.
- Found while waiting (not by a gate): a load and an autosave of the same slot in one frame could race (write
  renames over the file the load is reading, or the load reads a fresh autosave instead of the saved game). Now one
  slot is never read and written at once: loads first, a save of the slot being loaded waits, a load waits for the
  slot's write (`SaveJobs::pending_load`, `start_loads`); test `one_slot_is_never_read_and_written_at_once`.
- Found while waiting: a save captured during a region transit (after a load in game) recorded the stale resume
  point. `persist::capture` now prefers `PendingRegion` (the destination) over `ResumeRegion`, and `capture_game`
  prefers a waiting `ArrivalOverride` spot.
- `clippy --features dev`: exit 0 (13:37). `cargo test`: 369 passed, 2 failed (13:51): the settings test helper
  `settle` returned before the first poll (is_clean was true until the writer polled); now it waits one poll +
  debounce period first. `cargo test --features dev`: 371 passed, 1 failed (14:01): a text assertion expected
  `reduced_motion: true`, the raw section text is compact (`reduced_motion:true`). Fixed.

## 14:07 Commit d525146 (B1-B6, one commit: the items share files such as events/mod.rs, logic/mod.rs,
feedback.rs, CLAUDE.md; gates ran on the whole tree: clippy -D warnings clean, cargo test 371 passed)

## 14:12-14:22 B7 runtime checks (dev build of d525146, copied to target/b7/bevy_game_world_dev.exe, run with
BEVY_ASSET_ROOT = this worktree; game lock taken per run; nothing typed or clicked into the window)

Script: `scratchpad/worldB/run.sh <name> ENV=..`; logs and PNGs in `target/b7/`. All runs:
`SENTINEL_AUTO_CONTINUE_SECS=1 SENTINEL_AUTO_READY_SECS=1`, data under `target/b7/<data dir>`.
1. `valley_noon`: Verdant Valley, `SENTINEL_TIME_OF_DAY=12 SENTINEL_CAMERA_SPOT=0`. Log: heightmap "Path not
   found" -> `TerrainFailed` -> "using the placeholder ground" -> toast "Terrain of Verdant Valley is not baked
   yet: placeholder ground" -> placeholder 4 chunks x 4 LODs ready in ~0.1 s -> `PlacePlayerRequested` at
   (92, 40.09, 722) (ground 40.04 + 0.05). Picture: the placeholder ground (rolling surface with height/slope
   bands, bowls and plateaus around content points), overcast haze (the drawn weather was Overcast), noon sky.
2. `test_noon`: TestRegion via `SENTINEL_TERRAIN_TEST=1`, noon, spot 0. 144 chunks x 4 LODs, collider (placement
   sent) 0.49 s after entry, all meshes 3.5 s; perf lines ~17-24 ms/frame, GPU ~6 ms. Picture: the baked valley
   and ridges, heavy haze (drawn weather: Storm), a yellow glowing dot = a placeholder resource node near spawn.
3. `test_dusk`: `SENTINEL_TIME_OF_DAY=19.8`. Picture: orange horizon, sun low in the west lighting the left
   ridges, long shadows, darker valley: the sky follows the override.
4. `test_fast`: `SENTINEL_TIME_SCALE=240`, no override. Clock 0.34 -> 0.79 in 4.5 s; `DayPhaseChanged` Dusk then
   Night; weather Storm -> Cloudy (roll 2). Picture: evening light, warm low sun on the right peaks, valley in
   shadow, less haze than the storm (the blend moves the fog).
5. `persist_run1`: `SENTINEL_TIME_SCALE=60 SENTINEL_UNLOCK_ALL=1 SENTINEL_AUTO_SAVE_SLOT=1 SENTINEL_AUTO_SAVE_SECS=5
   SENTINEL_CHANGE_SETTING=camera.fov_deg=75.0`. Slot 1 written (1371 bytes), clock fraction in the file
   0.458718575; the setting applied in memory but settings.ron was NOT written (bug, see below). Also the
   arrival autosave wrote slot 0 (review item 1).
6. `persist_run2`: `SENTINEL_AUTO_LOAD_SLOT=1`. "game loaded from slot 1", region left and re-entered, clock
   0.4587, weather Overcast seed/rolls equal, site states equal, `PlacePlayerRequested` at the saved spot snapped
   to the ground (0, 105.11, 0). Settings: fov 60 (the run 1 change had not been written).
   Note: on this branch nothing handles `PlacePlayerRequested` (C's handler), so the saved player spot is the
   unplaced body at the origin; the round trip of the spot is exact either way.

Bug found by run 5: the settings writer took its baseline from the first poll, AFTER a change made in the first
frame, so that change counted as "already stored". Fix (with review item 10): the startup load gives the writer
the file's own text (or the defaults' text on a first run) as the baseline.

## 14:10-14:15 Independent review (general-purpose subagent, read-only, given the diff and the rules, not my
conclusions): 15 findings, none high. Handled:
- 1 (medium-high) arrival autosave overwrote the last session's autosave at every launch: no arrival autosave on
  the first arrival of a session that did not load a save (`AutosaveGate`); the dev auto-load now runs before the
  save orders. Remaining limit (documented): a new game's interval autosave still rotates the old autosave into
  backups; a new-game/continue menu choice should settle it (suggestion for COORD).
- 2, 9: the "may become a backup" check of a slot file now decodes the payload (newer payload versions and
  undecodable payloads are kept aside, not rotated); loads fall back to backups when the payload does not decode
  (`read_first_valid`).
- 3: saves running or queued at `AppExit` are finished synchronously (`finish_saves_on_exit`, `OnAppExitSystems`).
- 4: `write_atomic` refuses bytes over the size limit.
- 5, 8: write order is now stage -> rename -> rotate; a failed rename leaves backups untouched; a damaged main is
  COPIED aside before the rename; an unreadable current file (locked) stops the write.
- 6: `flush_on_exit` first finishes an in-flight debounced write (same tmp file).
- 7, 8: settings load falls back to the newest good backup (rewritten as main); an unreadable file is never
  moved, and writing is disabled for the session.
- 10: spurious settings write each launch: fixed by the file-text baseline.
- 12: a duplicate `register_settings_section_with` no longer replaces the first apply.
- 14: `ArrivalOverride` is used or dropped by the next arrival.
- doc path in save.ron; tests: wall-clock-bounded waits (120 s) instead of update counts, autosaves off in the save
  test app, `SettingsChanged` counted by a collector system. New tests: exit save + newer payload kept aside,
  menu load, stale override, settings exit flush, backup restore, unreadable settings file, failed commit,
  undecodable payload fallback, oversized write.
Not changed: 11 (two profile changes in one frame: the queued order of the first wins; rare, noted), 13 (the
player waits at the spawn transform until the ground collider exists: C holds the body still, measured 0.5 s;
a manifest with `collider: false` would snap onto ground without collider: manifest choice, noted), 15 (sky
drivers in sdk/sky read last frame's SunState: one frame of lag, sdk/sky is not mine; moon declination is an
approximation, documented).

## 14:26-15:18 Gates, round 3 (after the review fixes)

- clippy default: test code only: `duration_suboptimal_units` (`from_secs(120)` -> `from_mins(2)`), fixed.
  clippy --features dev: exit 0 (with that fix).
- cargo test (15:01): an internal compiler error while writing `target/debug/incremental/...` (A and C deleted the
  shared incremental folder at the disk floor at 15:01, per BOARD.md); not a code problem, re-run.
- cargo test --features dev (15:17): 375 passed, 4 failed, all test mistakes:
  - `camera.fov_deg = 80.0` is out of range (camera.ron `fov.max_deg` 75): the order was refused, nothing to
    flush; the test now uses 71.0;
  - `NextState::set` to the state the app is already in does not re-run `OnEnter(InGame)` here, so a second
    `enter_region` from `InGame` did not arrive again (autosave and stale-override tests); new test helper
    `reenter_region` goes through `LoadingRegion` like real travel;
  - a storage test expected a backup that, by construction, never existed (the test overwrote the only file).

## 15:18-16:15 Gates, round 4

- clippy default: clean (15:52). clippy dev: clean (15:59). cargo test: 378 passed, 0 failed (16:05).
- cargo test --features dev (16:15): 378 passed, 1 failed: the proptest `a_flipped_byte_is_always_caught` found a real
  hole in the envelope: the checksum line is not covered by the checksum, and `u64::from_str_radix` accepts upper
  case hex (and a leading '+'), so flipping bit 5 of a checksum letter ('a' <-> 'A') was accepted. Fix: the
  checksum must be exactly 16 lower-case hex digits; a deterministic regression assertion was added next to the
  other envelope failure cases. Round 5 runs all four gates again.

## 16:15-17:37 Gates, round 5 (final code)

- `cargo clippy --all-targets -- -D warnings`: exit 0 (16:33).
- `cargo clippy --all-targets --features dev -- -D warnings`: exit 0 (16:46).
- `cargo test`: 378 passed, 0 failed (17:23).
- `cargo test --features dev`: 379 passed, 0 failed (17:37).
(At f1d4de2 the tree had 319 `#[test]` functions; now 379: 60 new, one dev-only test removed with the fixed
time-of-day arc it tested.)

## 17:49 B7 re-check on a dev build of efbb2f4 (game lock per run)

- `settings_run1`: `SENTINEL_CHANGE_SETTING=camera.fov_deg=72.0 SENTINEL_TIME_SCALE=60 SENTINEL_AUTO_SAVE_SLOT=1
  SENTINEL_AUTO_SAVE_SECS=4 SENTINEL_AUTO_EXIT_SECS=6`, data `target/b7/persist2`. "setting camera.fov_deg = 72.0",
  "settings saved" 1.2 s later (debounce), slot 1 saved. Folder after the run: `settings.ron` + `saves/slot_1.sav`
  only: no slot 0, so the first arrival of the fresh session did not autosave (review item 1 fixed).
- `settings_run2`: `SENTINEL_AUTO_LOAD_SLOT=1`. "settings loaded from ...settings.ron: [accessibility, camera,
  graphics]", camera fov_deg 72.0 at start (persisted across the restart); "game loaded from slot 1", clock
  0.4334 / weather / sites restored, `PlacePlayerRequested` at the saved spot snapped to the ground; the arrival
  after the load autosaved slot 0 (allowed: the session loaded a save).
