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
