# Phase 3 review (0f02828 phase2/perf, d3fe68e phase2/motion)

Read-only review of agent P's commit 0f02828 (terrain prebuild behind the loading screen, grass, R2-1/4/5 fixes)
and agent M's commit d3fe68e (foot IK, gaze, gaits, cycles, camera comfort); no cargo was run, nothing was edited.
Line numbers are those of each commit's own version of the file (`git show <commit>:<path>`). Library behaviour
was checked in the crate sources in `~/.cargo/registry` (bevy_grass 0.20.6, bevy_image 0.20).

---

## R3-1 The new `TerrainBuild` stages cannot finish without a loaded region: "Entering the world" blocks again (R12 regression on merge) and the integration e2e tests fail

- Severity: high (merge blocker).
- Commit + owner: 0f02828, P (interaction with infra/integration feb7632 + c98c815, which phase2/perf does not
  contain).
- Where: `assets/config/loading_plan.ron:148-157` (`region_terrain`, `after: ["region_manifest"]`,
  `skippable: false`); `src/scene/world/regions/ground.rs:95-103` (`prebuild_ground` returns early while
  there is no `LoadedRegion` / manifest and leaves `GroundPrebuildRequested` in place);
  `src/sdk/terrain/prebuild.rs:59` (no prebuilt root = `GateState::Waiting`, forever);
  `src/logic/loading/stages.rs:344-369` (`follow_terrain`: `Waiting` only ends by the stall timeout).
- Defect: the stage only completes when a prebuilt root reports `TerrainReady` / `TerrainFailed`. When there is
  no region to load, nobody ever spawns one. `StageStatus::is_resolved` treats a skipped stage as resolved
  (`stages.rs:72-74`), so the terrain stage still starts after a skipped `region_manifest`.
- Failure scenario 1 (game): feb7632 made `region_catalog` / `region_manifest` skippable so an invalid
  `regions.ron` reaches the fallback level (R12). After merging 0f02828: the player skips both region stages,
  `region_terrain` starts, waits with no `LoadedRegion`, stalls after 30 s, retries twice (31 s each) and is then
  Blocked, unskippable: Quit only, the exact R12 symptom, after ~1.5 minutes.
- Failure scenario 2 (tests): `src/logic/save/e2e_tests.rs` (integration, c98c815/feb7632) builds its app from
  the shipped plan with only the Boot screen filtered and without the region scene plugin, so no system ever
  answers `GroundPrebuildRequested`. Every e2e flow through "Entering the world" or `EnteringRegion` stalls and
  blocks; `an_invalid_catalog_can_be_skipped_into_the_fallback_level` fails on its `skippable` assert. P filtered
  `TerrainBuild` stages only in `logic/world/tests.rs`, which is the only such helper on P's branch.
- Suggested fix: make the stage complete at once (with an info log) when there is nothing to build: at start, or
  in `follow_terrain`, when `LoadedRegion` is absent or its manifest is not loaded after its dependencies
  resolved (no region = fallback level, as the skip already means). Also mark `region_terrain` skippable like
  the other EnteringWorld region stages (skip = arrive and let the normal arrival path build or replace the
  ground). Add the same `retain(kind != TerrainBuild)` filter to `flow_save_app` in `e2e_tests.rs` when merging,
  plus one loading test "skipped manifest -> terrain stage completes".

## R3-2 Velocity shaping is frame-rate dependent: above 60 fps the player accelerates, brakes and turns more slowly

- Severity: high (game feel changes with the monitor refresh rate).
- Commit + owner: d3fe68e, M.
- Where: `src/logic/player/movement.rs:210` (`dt = time.delta_secs()`, the Update frame) and `:231`
  (`shape_velocity(motion.velocity, wanted, &tuning, dt)`); `motion.velocity` is written only in `FixedUpdate`
  by `sdk/physics/controller.rs::track_bodies` (`:340` in d3fe68e), at `physics.hz` = 60.
- Defect: each Update frame commands `body velocity + accel x frame dt`. The body velocity only changes on fixed
  steps, and Tnua (`walk.acceleration_mps2: 40`, 0.67 m/s per step) reaches the command within one step. So per
  fixed step (1/60 s) the velocity changes by `accel x dt_frame`, i.e. the effective acceleration is
  `accel x min(1, 60 / fps)`. Below 60 fps it is right (two steps reach the same command), above it is too low.
  The same holds for the decelerations and `turn_accel_mps2`, and for the free-heading branch.
- Failure scenario: on a 144 Hz display with vsync, 0 -> 4.0 m/s takes ~2.7 s instead of 1.11 s, a stop from a
  run ~2.3 s instead of 0.95 s, and turns are 2.4x wider; at 240 fps everything is 4x slower. The pure tests
  (`shaping_takes_the_research_times`, `turning_is_limited_across_the_velocity`) step at exactly 1/60 s, so they
  cannot see it.
- Suggested fix: shape in `FixedUpdate` with the fixed dt (e.g. in `feed_controllers`, the movement rule only
  writing the wanted velocity and gait into `CharacterCommand`), or keep the last commanded velocity and shape
  from it with the Update dt, re-basing on the body velocity only when they diverge (wall hit). Add an app test
  that runs the same 1 s input at 30 / 60 / 144 Update fps (`TimeUpdateStrategy::ManualDuration`) and compares
  the reached speed.

## R3-3 Grass ground is offset by up to half a cell from the terrain (texel-centre vs vertex sampling)

- Severity: low.
- Commit + owner: 0f02828, P.
- Where: `src/sdk/foliage/grass.rs:75-95` (`height_image`: one texel per heightmap sample) and `:114-119`
  (`size: Vec2::splat(map.size_m())`).
- Defect: bevy_grass samples its heightmap at texel centres (`shaders/generate.wesl` `ground_height`:
  `p = local / extent * size - 0.5`), so texel `i` sits at `(i + 0.5) * size_m / N`, while terrain sample `i`
  (the mesh and the collider) sits at `i * size_m / (N - 1)`. The horizontal mismatch grows linearly from 0 at
  the centre to half a cell (0.5 m for Verdant Valley, 1537 samples over 1536 m) at the borders; the density mask
  is shifted the same way.
- Failure scenario: on the steep border ridges (P5 recipe: 14 % of cells > 45 deg) blades are placed up to
  ~0.5 m above or below the visible surface: floating tufts and buried patches along the region edges.
- Suggested fix: make the field cover the texel footprint: `size = Vec2::splat(map.spacing() * samples)` (same
  centre), which puts texel centres exactly on the samples; or resample the heights to texel centres. A unit test
  can compare `height_at` with the grass formula at a few points.

## R3-4 Footstep dust puffs are not scoped to the game or the region

- Severity: low (rule violation; infra already mentioned it to M in feb7632, recorded here so it is tracked).
- Commit + owner: d3fe68e, M.
- Where: `src/scene/characters/player/footsteps.rs:136-143` (spawn without `DespawnOnExit` / `RegionScoped`) and
  `:55` (`age_puffs` in `Update`, no state condition).
- Defect: CLAUDE.md requires spawned gameplay entities to be scoped. The puffs rely on their 0.7 s life only.
- Failure scenario: a contact right before "Main menu" in the pause menu or before a pad teleport: the puffs
  survive the `OnExit(InGame)` cleanup and are drawn in the lobby / at the old spot during the next loading screen
  until they age out (and while paused they hang frozen in the air over the pause menu).
- Suggested fix: add `DespawnOnExit(AppState::InGame)` (or `RegionScoped` of the current region) to the puff
  bundle; gate `age_puffs` with the presentation set's state condition.

## R3-5 Hard-coded tuning numbers in the new movement and gaze rules

- Severity: low (rule violation).
- Commit + owner: d3fe68e, M.
- Where: `src/logic/character/gaze.rs:134` (aim point 30 m ahead), `:155` (follow-aim point 10 m), `:160`
  (moving above 0.5 m/s), `:167` (glance point 5 m); `src/logic/player/movement.rs:29`
  (`SLOPE_SAMPLE_SPACING_M`), `:126` (`FREE_HEADING_MPS`).
- Defect: CLAUDE.md: "no hard-coded tuning numbers in systems"; tuning goes to `assets/config/*.ron` through the
  sdk embedded configs. `GazeTuning` and `ControllerTuning` already exist and are validated, the rest of the gaze
  distances (`walk_fixation_m`, `poi_range_m`) are in `character.ron`.
- Failure scenario: tuning the look-ahead or the moving threshold needs a code change and a rebuild; the 0.5 m/s
  "moving" threshold also disagrees with `locomotion.idle_to_walk_mps` in `character.ron`, so the head can switch
  to "ahead" while the body still plays idle.
- Suggested fix: move them into `GazeTuning` (`aim_point_m`, `follow_aim_point_m`, `glance_point_m`, reuse
  `idle_to_walk_mps` for the moving test) and `ControllerTuning` (`shaping.free_heading_mps`,
  `slope.sample_spacing_m`), with validation.

---

## Checked and found sound

- P, R2-1: `settle_textures` / `texture_state` (waits on every texture, a failed splat map drops both, arrays
  dropped one by one), the `TerrainTextureFallback` toast (its `Added` filter still sees roots marked during a
  loading screen, the system's last run predates it).
- P, R2-4: `chunk_ranges` on `AsyncComputeTaskPool`, uploads gated on the ranges, `idle` waits for the ranges task;
  the 3D half diagonal (`chunk_relief` stays inside the chunk); tasks are dropped with the `TerrainBuild`.
- P, R2-5: river UVs in metres (v monotonic) and the shader's `base - flow_offset` scroll moves ripples
  downstream (+v).
- P, prebuild flow with a region: request answered only once the target manifest is in (`after: manifest`),
  stale prebuilt roots replaced, retry rebuilds the root, the root is `RegionScoped` (despawned on leaving
  `InGame`), `present_region` reuses the matching root and despawns others; a failed prebuilt root still gets
  the placeholder (`CurrentRegion` is set `OnEnter(InGame)`, before the first `replace_failed_ground` run);
  stage timestamps all use `Time<Real>`; the loading test uses `ManualDuration` (no wall clock).
- P, grass: GrassField is centred on its transform (bevy_grass `Placement::of`), `R16Unorm` is readable by
  `Image::get_color_at`, height normalisation and `height_scale` match.
- M, foot IK: ray groups skip the player body and the camera probe; pelvis never rises; offsets and tilt scaled
  by the air weight (no pop on landing); config validation covers ranges, passes and half-lives.
- M, lean: axis signs (right = forward x up, pitch forward about right, roll into the turn), pivot at the soles,
  absolute write of the Root rotation.
- M, gaze: yaw/pitch conventions and the `head_rotation` composition, hysteresis and latency, limits validated;
  the rule runs only while `Playing`.
- M, orbit recenter acceleration limit: simulated at 30/60/144 fps from 30, 90 and 170 deg: no overshoot past
  the 0.5 deg tolerance, same duration at every frame rate.
- M, speed blend: windows validated in order, `cycle_rate` divisions guarded, `MAX_CYCLES` bound checked; the
  uphill angle sign and `slope_factor` interpolation (validated `full_deg < slow_deg`).
