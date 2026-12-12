# Agent P (pipeline + performance), phase 2 log

Worktree `Bevy game-worktrees/perf`, branch `phase2/perf`, from 65f4d9f. Times are local (UTC-ish, from the
session clock).

## 2026-12-09 P1 design: `tools/mesh_lod`

Measured on the source (`assets/Rig/export/Sentinel_Rig.glb`, 155.6 MB, python inspection of the JSON chunk):

- 167 meshes / **306 primitives**, **2,510,060 triangles**, 3,158,376 vertices (1.26 vertices per triangle:
  heavy per-corner splitting), 268 nodes, 1 skin of 100 joints, 100 animations (112k keys, ~1 MB).
- 95 mesh nodes are skinned, 72 are rigid (bone-parented armour); every rigid one has a joint ancestor and no
  animated non-joint node sits between (all 100 animation targets are joints).
- **53 materials, 153 textures, 9 images.** After resolving texture -> image, 49 of the 53 materials are
  identical (same 2048^2 base colour / normal / metal-rough maps); only 5 distinct materials exist.
- Bevy's glTF loader (`bevy_gltf-0.20.1/src/loader/mod.rs` ~l.622, `load_image`) decodes and uploads **every
  glTF texture separately** (label `Texture{i}`), so the base file costs 147 decodes of 2048^2 PNG/JPEG and
  ~49 x 3 x 16 MB = **~2.3 GB of VRAM** for three images, with no mipmaps. Largest single finding so far.

Decisions:
- One output file `assets/Rig/export/lod/Sentinel_Lod.glb` holding every level (`LOD0`..`LOD3`, `Shadow`) +
  the de-duplicated textures once (14 MB) -> smallest LFS footprint, one load.
- Rigid parts become one-joint skinned parts (`v' = inverse(IBM_J) * inverse(world_J) * world_node * v`,
  joints (j,0,0,0), weights (1,0,0,0)), so a whole level is <= 5 primitives (one per distinct material).
- Simplify per merged group (not per part) so meshopt's error scale is the body, not a 2 cm bolt; LockBorder
  keeps part cut outlines; normals + UV0 weighted; ErrorAbsolute (metres).
- LOD0 = merged + optimised, not simplified (draw calls 306 -> 5, textures 153 -> 9).
- Animations dropped from the LOD file (`keep_animations: false`): the game binds the LOD meshes to the base
  instance's joint entities by name, so the base file's clips (M's, re-exported often) keep driving them and
  the animation runs once.
- No tangents written: the materials keep their normal maps, so Bevy's loader generates tangents (mikktspace)
  for the LOD meshes at load, as it does for the base.
- Output JSON = the source JSON edited as `serde_json::Value` (unknown fields pass through); accessors read
  with the `gltf` crate; meshopt 0.7.0 (latest, meshoptimizer with Permissive/Prune options); gltf 1.4.1 (same
  as bevy_gltf).
- Staleness: the output records the source's size + FNV-1a 64 (`asset.extras.mesh_lod`);
  `cargo test -p mesh_lod` fails when it no longer matches (only the tool's tests, so M's gates stay green).

COORD extra items received (vision research): (a) sky exposure retune (day EV ~14.5-15, auto-exposure trim,
fog comment 5 %, mist preset), (b) terrain LOD error per chunk + screen-space-error switch distances, CDLOD
morph evaluation. Slotted after P4.

## P1 iterations (release tool, `./target/release/mesh_lod.exe sentinel`)

1. Fixed ratios 100/50/20/6 %, seam-preserving: levels stalled at 65 / 50 / 46 % (error limits reached).
   The export is fragmented (~1.3 vertices per triangle; one 38 k-triangle group is a pure triangle soup), so
   almost every vertex is on a UV / normal seam. Also found **a meshopt 0.7.0 wrapper bug**:
   `optimize_vertex_fetch_remap` truncates the remap table (indexed by OLD vertex) to the NEW vertex count,
   so late vertices silently map to 0 (96 k degenerate shadow triangles, bounds 0.56 m instead of 1.86 m).
   `Geometry::compact` now builds the first-use remap itself (test `compact_drops_unused_vertices...`).
2. `Permissive` collapses (across attribute seams, weighed by the normal + UV error): 50 / 20 / 10.8 / 9.3 %,
   file 147 MB. The two big groups stalled at ~110 k triangles: `LockBorder` pins every open part outline.
3. Per-level `lock_borders` override (off for far levels), per-level `attribute_scale` (far levels weigh
   shading less), and UVs dropped for materials without textures (Joint_Metal_v3: 1.16 M triangles whose
   UVs are never sampled; their seams blocked welding): every level reached its ratio:

| level | triangles | % | vertices | prims | error (mm) |
|---|---|---|---|---|---|
| LOD0 | 1,254,816 | 50.0 | 1,202,175 | 5 | 0.236 |
| LOD1 | 501,768 | 20.0 | 495,797 | 5 | 0.839 |
| LOD2 | 150,600 | 6.0 | 122,238 | 5 | 1.122 |
| LOD3 | 50,198 | 2.0 | 41,459 | 5 | 2.364 |
| Shadow | 25,067 | 1.0 | 12,780 | 1 | 5.439 |

   File 104.9 MB, 102 s. The error is meshopt's combined metric (position + weighted attributes, metres).

Decision: drop the 50 % level. One pixel at distance d is 1.07 mm per metre (1080p, the camera's 60 deg
vertical FOV), so the 20 % level (0.84 mm) is under half a pixel from 1.6 m, and the orbit camera never gets
closer than ~1.8 m except in collision pull-ins, where the self fade starts at ~0.6 m. Final levels
20 / 6 / 2 / 0.6 % + shadow 1 %.

Final run (spec as committed): 20 / 6 / 2 / 0.6 % + shadow 1 %, **46.2 MB** (14 MB of it the 9 images), 190 s on
a loaded machine (102 s alone):

| level | triangles | % | vertices | prims | materials | error (mm) | shows from (0.5 px) |
|---|---|---|---|---|---|---|---|
| LOD0 | 501,768 | 20.0 | 495,797 | 5 | 5 | 0.839 | 0 m |
| LOD1 | 150,600 | 6.0 | 122,238 | 5 | 5 | 1.122 | 2.2 m |
| LOD2 | 50,198 | 2.0 | 41,459 | 5 | 5 | 2.364 | 5.0 m |
| LOD3 | 15,057 | 0.6 | 12,695 | 5 | 5 | 10.903 | 20 m |
| Shadow | 25,067 | 1.0 | 12,780 | 1 | 1 | 5.439 | always (shadow maps only) |

Source: 2,510,060 triangles, 3,158,376 vertices, 306 primitives, 53 materials, 153 textures.

## P2 design: runtime LOD + shadow proxy

- Stage `sentinel_lod` (new `CollectionKey::SentinelLod`, `sdk/assets/handles/sentinel_lod.rs`, skippable) loads
  the LOD glb in the "Entering the world" screen next to M's `sentinel_rig`.
- `scene/characters/player/lod.rs`: observer on `Add<SentinelModel>` (M's binding). Resolves the LOD skin's joint
  names against the instance's `Name`d descendants (stale file / missing joint -> warn, base meshes stay), spawns
  per level one entity per primitive under the instance root with `SkinnedMesh { joints: instance joints }`
  (so M's single AnimationPlayer drives them: no second animation), `DynamicSkinnedMeshBounds`,
  `VisibilityRange` (dithered crossfade, 10 % of the switch distance), `NotShadowCaster`; hides the base glb's
  meshes (`ReplacedByLod` + `Visibility::Hidden`).
- Shadow proxy: `RenderLayers::layer(7)`; cameras are on layer 0 so they never draw it; a PostUpdate system
  adds layer 7 to every shadow-casting light. Verified in `bevy_light-0.20.1/src/lib.rs`
  `check_dir_light_mesh_visibility`: a mesh enters a cascade when `light_layers.intersects(mesh_layers)`;
  `NotShadowCaster` entities are excluded there.
- Tuning `assets/config/player_lod.ron` (`CharacterLodTuning`, embedded, validated, error resource + fallback),
  switch distances from the measured errors at 0.5 px / 1080p / 60 deg FOV.
- Dev: `SENTINEL_PLAYER_LOD=off|<n>` (before/after, one level for captures).

## P3 design: dithered self fade

- `sdk/render/materials/dither_fade.rs`: `ExtendedMaterial<StandardMaterial, DitherFadeExt>` (uniform 100:
  alpha), WESL colour shader + prepass shader (`assets/shaders/character/`), 4x4 Bayer screen door. The twin's
  base is the original with `AlphaMode::Mask` so Bevy runs the prepass fragment shader (`MAY_DISCARD`, checked in
  `bevy_pbr-0.20.1/src/prepass/mod.rs` `fragment_required`): depth prepass and colour cut the same holes.
- `fade.rs`: FadeAlpha < 0.999 -> every visible mesh of the body swaps to its twin (one twin per plain
  material, cached on the body root), alpha follows FadeAlpha; at 1 the plain material comes back. The shadow
  proxy is never swapped, so the shadow stays. Works for LOD levels, base meshes and the capsule alike.
- Dev: `SENTINEL_FORCE_PLAYER_FADE=<a>`.

## P4 design: per-content GPU cost

Bevy's GPU timings are per render pass; terrain and characters draw inside the shared prepass / opaque /
shadow passes, so per-draw markers would need render-graph surgery. Chosen instead: **ablation** in the
harness. Budget items get `ablate: Some(Terrain | PlayerBody)`; after the full sample at a spot the harness
hides that content (Visibility::Hidden on `TerrainRoot`s / the `Player`), waits `ablation_warmup_frames`, samples
the GPU total again, restores; cost = with - without per statistic (`ablation_cost`). Measures the true cost
including the content's shadows and prepass. perf.rs split into perf.rs / perf_report.rs / perf_ablation.rs.

## P5 design: procedural Verdant Valley (`terrain_bake generate-verdant`)

Scoped v1 of `Design/Research/03_procedural_valley_terrain.md` (COORD decisions: FSL 231 under the 235 crest,
switchback road <= 10 %, routes <= 40 deg, determinism by hash on one machine):
- Recipe `assets/Regions/VerdantValley/terrain/source/procedural.ron` (every number; validated: river bed never
  rises, FSL < crest, pads do not overlap at different heights, ...). Manifest positions read from region.ron
  (tool-side mirror, unknown fields ignored).
- Stages: valley prior `floor(s) + a(z, side) |d|^1.8` around a valley axis (soft cap by tanh), blurred far
  from the axis (no medial-line creases); ridged mountains masked by wall height; border envelope >= 160 m on
  N/E/W and S outside the river outlet; summits (lookout knoll, NW peaks); masked hills/detail noise (fade to 0
  within 40 m of any constraint); lake basin + closed shore ring (>= FSL + 1 just outside); **the dam is terrain
  for now** (a rock bar with a flat 24 m crest at 235 m, 62 deg downstream face to the 150 m plunge pool) until a
  dam mesh exists, so the dam_crest pad is on real ground; river channel (parabolic, bed + 1.6 m floodplain,
  45 m blend; bed non-increasing by construction); droplet erosion (counter-hashed, 256-cell tiles in 4 phases on
  padded local copies: thread-count independent) + thermal talus (Jacobi, rock > 50 deg keeps 60 deg); constraints
  re-applied; pads (smootherstep falloff); the base->dam road graded with forward/backward Lipschitz passes
  (pinned 110 / 235 m) and cut/fill banks at 34 deg; single-cell spike clamp; range clamp [2, 448].
- Report (stdout + `terrain/source/bake_report.ron`): FNV-1a of the quantised heights, slope histogram, pads
  (slope, error), river rises, road grade / length deficit, lake shore leaks, walkability BFS from the entry pad
  (<= 40 deg steps, never into the lake) for every manifest target, terrain height at every target. Hard limits
  fail the command (source still written for inspection).
- Splat maps (`terrain/splat_0.png`, `splat_1.png`, 8 slots of terrain.ron) + `grass_density.png` (for P7).
- Not built (later): membrane solve, stream power, waterfall / hanging valley, meanders, sight-line caps.

## P4b (COORD, vision research): terrain LOD switch distances from screen-space error

- `utils/math/heightfield.rs::lod_interior_error`: a LOD's geometric error = the largest vertical distance
  between the full-resolution samples of a chunk and the chunk meshed every `stride` samples with the mesh's
  own triangle split (exact for the render mesh).
- `sdk/terrain/chunk.rs::chunk_lod_distances`: per chunk, LOD l shows from `error_l / (2 tan(fov/2) / H * px)`
  + the chunk's half diagonal (distances are to the chunk centre), at least `min_distance_m` (100 m: the chunk
  under the camera keeps LOD 0) and increasing. Target in `terrain.ron` `screen_error`: 1 px at 1440p, 60 deg
  (= 0.80 mm per metre; the fixed 240/480/900 m were only safe for errors < 0.19/0.38/0.72 m). Computed once per
  terrain build (144 chunks x 3 strides x 16.6 k samples), stored per chunk in `TerrainBuild.ranges`.
- Not done: CDLOD-style vertex morphing (would replace the hard switch + skirts; needs a terrain vertex
  shader and per-LOD morph targets) — evaluated, left for later: with SSE distances the switch is sub-pixel by
  construction, so popping should be invisible; check in captures first.

## P5 runs (release `terrain_bake generate-verdant`, 1537^2, 11-34 s per run on the loaded machine)

- v1: walls/peaks OK-ish but: road max grade 435 % (infeasible pins made the backward Lipschitz pass jump at
  the start), boxy road terraces (cut/fill clamp with no falloff), 2543 cells clamped at 448 m, 435 lake-shore
  leaks (road cuts beside the shore), erosion mean 2.4 m / max 156 m (too strong), NW volcano cones (summit
  lerp), lookout in a bowl. Preview (scratchpad `verdant_v1.png`, hillshade + manifest points) looked at.
- Fixes: grade limiter grades evenly at the smallest feasible grade when the pins demand more (reported);
  banks blend out between 24 and 40 m past the shoulder; soft ceiling (380 m knee, 60 m room); erosion 0.4
  droplets/cell, lifetime 45, erode 0.15, rock 3x harder (slope 35..45 deg); summits raise-only with ridge
  detail, NW cones removed; shore guard after roads/pads (4 m band >= FSL + 1); walkability no longer lets
  steep cells be entered by contour steps; valley `a` per z (gentle around the reservoir, 0.012 at the dam,
  opening south); dam abutments 40 m; new serpentine road (4 traverses, 11 % — COORD allows 10-15 %);
  a 15 % trail dam -> west shore -> pine forest -> fire lookout (the NW is cliffy elsewhere).
- v3 (committed): heights 25.3..438.7 m, 19.2 % of cells > 45 deg (research target 5-15 %: the border
  envelope, gorge and ridges; left for tuning), walkable 1.64 km2 of 2.36, pads flat (max slope 0.00 deg,
  error <= 2 mm), river rises 0, lake leaks 0, roads 1341 m @ 11.0 % and 729 m @ 15.0 % (no deficit),
  erosion 2.8 M m3 eroded / 1.0 M deposited, mean change 0.99 m, max 74 m; every manifest target reachable
  on foot from the entry pad. Hash 22072475b6ab742a (two runs equal; untouched cells are no longer rewritten through the droplet height scale).
- region.ron: lake_water_01 moved to the west shore (32, -446) on the trail, pine_resin_02 to (-330, -385) next
  to the trail, verdant_dam to the crest (272, 235, -378); every resource node's y = the terrain's (report);
  `terrain.splat_maps` + `terrain.water` added. FSL 231 lives in the recipe and the generated water.ron.

## Session 2 (resumed after the swap-induced stop)

- New board rule: one bevy_game cargo at a time (locks/build). Commits: P1 d41d276 (tool + LOD file),
  P5 tool + data ef99a4f (gated with tool clippy/tests only; no game code). Erosion write-back fixed (untouched
  cells no longer rewritten through the height scale; found by `masked_cells_are_not_eroded`), hash now
  22072475b6ab742a. Game code (P2/P3/P4/P4b/P5 wiring/P8) gated under the lock next.
- Water mesh code rewritten without slice indexing (the crate denies `indexing_slicing` warnings via -D).
- P6 contract agreed (F ANSWER 16:32): StageKind::TerrainBuild reports progress (resets the stall timer),
  its retry branch respawns the build (nothing to reload); dispatch spots in stages.rs / logic/loading claimed
  after F's commits land.

## Runtime proof P2 / P3 (dev exe built in the 17:44 gate, TestRegion, default orbit camera, captures LOOKED at)

- Log: `sentinel_lod` stage 2.4 s (the base `sentinel_rig` 11.7 s); "4 LOD levels + 1 shadow proxy bound to 100
  joints; 306 base meshes hidden". One body visible (the proxy is never drawn by the camera), its shadow on the
  ground to the left of it (proxy on layer 7 drawn into the sun's cascades).
- `captures/p2_p3_lod_off_lod3_fade50_fade20.png` (same spot, ~4 m orbit): base meshes (`SENTINEL_PLAYER_LOD=off`)
  vs LOD3 forced (0.6 %, 15 k triangles) look nearly identical at this distance (LOD3 slightly softer plates);
  `SENTINEL_FORCE_PLAYER_FADE=0.5`: an even screen door, background shows through every hole (depth prepass
  cut the same holes, no black or sky-coloured holes); 0.2: sparse dots, body nearly gone.
- `captures/p3_shadow_stays_fade20_vs_base.png`: the body's shadow is the same at fade 0.2 (proxy) and with
  the base meshes (their own shadows).
- dev perf log lines at the orbit spot (LOD auto, terrain still building in the first seconds): gpu top-level
  sum 6.5-10.2 ms, main_opaque 2.0-3.2 ms, per_view_shadow_pass 1.3-2.1 ms, early prepass 0.5-0.7 ms (debug
  exe, machine busy compiling; the harness numbers follow in P4).

## P5 v4 recipe tuning (research target: 5-15 % of cells > 45 deg)

border band 120 -> 200 m, mountain amplitude 140 -> 120 m, ridge sharpness 1.6 -> 2.0, mountain mask
(60, 220) -> (90, 260) m of wall: 19.2 % -> **14.3 %** steeper than 45 deg, walkable 1.64 -> 1.81 km2, erosion
mean change 0.89 m (max 64 m); pads flat, river rises 0, lake leaks 0, roads unchanged (11 % / 15 %).
pine_resin_02 moved beside the lookout trail (-352, -360) (it sat on a ridge cut off by > 40 deg slopes).
Hash 866bad16d0085668. Preview `verdant_v4.png` looked at: gentler borders, no boxy artefacts.

## Session 3 (after COORD merged phase2/perf + phase2/fixes into infra/integration 50601c1)

- Merged infra/integration into phase2/perf (merge, WIP stashed around it).
- COORD decision (doc 07) LOD re-target: lod_spec.ron ratios 3.2 / 1.12 / 0.36 / 0.11 %, LOD2 prune, shadow via the
  sloppy simplifier (new `ShadowSpec.sloppy`, `LevelSpec.prune` in mesh_lod). Result: LOD0 80,313 tris (2.2 mm),
  LOD1 28,098 (4.3 mm), LOD2 9,009 (30 mm), LOD3 4,595 (100 mm; seam-preserving simplifier floors here, 2.5-3 k
  would need sloppy, which tears the skinned parts apart - kept 4.6 k), Shadow 5,380 (42 mm). glb 46.2 -> 17.9 MB.
  player_lod.ron switches 2.5 / 6 / 15 m (COORD bands).
- P6 TerrainBuild stage: `sdk/terrain/prebuild.rs` (GroundPrebuildRequested, PrebuiltGround, TerrainBuildGate,
  PrebuiltRoots), scene `prebuild_ground` + `present_region` reuse, runner `follow_terrain` (stall timer reset per
  mesh; failed build completes with a warning = placeholder on arrival), retry branch rebuilds the ground.
  Decision: a failed terrain does not block loading (the arrival path already has a good placeholder fallback).
  An abandoned prebuilt root is dropped on entering the main menu (`drop_prebuilt_ground`).

## Review fixes (COORD review_phase2.md)

- R2-1 (medium): `sdk/terrain/prepare.rs`: the build waits until every descriptor texture (splat maps, arrays) is
  loaded; failed ones are dropped (one failed splat map drops both -> procedural bands; arrays -> flat colours),
  `warn!` + `TerrainTextureFallback` on the root -> toast (`scene/world/regions/ground.rs::toast_texture_fallback`).
  With P6 the ground (and its splat decode) builds behind the loading screen, so arrival never shows a
  texture-less or invisible terrain. Test `failed_splat_maps_fall_back_to_the_procedural_bands` + pure test.
- R2-4: per-chunk LOD errors moved off the main thread (one `AsyncComputeTaskPool` task per terrain,
  `prepare::chunk_ranges`); uploads wait for the ranges; the hand-over uses the 3D half diagonal
  (horizontal half diagonal hypot half the chunk relief, `chunk_relief`).
- R2-5: river ribbon UVs in metres (u across, v = arc length downstream, strictly monotonic); the shader scrolls
  river ripples in (u, v) along +v (rivers are generated dam -> mouth), lakes stay in world x-z.
- R2-6: LOD file is 9 textures (deduped by mesh_lod); the base `Sentinel_Rig.glb` still has 153 textures over
  9 images and is M's file (assets/Rig/**): HEADS-UP to M to run `mesh_lod dedupe` on its next export (tool is on
  integration). Not changed by P (ownership).

## P4 perf harness, dev build (2026-12-10 02:38 UTC, TestRegion, LOD auto)

Conditions (honest): dev profile (opt-level 1 game code), 1280 x 720 window, RTX 4070 Laptop (8 GB) shared with
M's Blender (2 processes, ~3.5 GB VRAM in use before the run) and other agents' cargo builds, so CPU/frame
numbers are not representative (frame p95 72-89 ms, cpu_main 19-23 ms); GPU pass timings are GPU-side.
Output `target/perf/1796870859/{perf.csv,summary.ron}`. p95 ms:

| spot | gpu_total | shadows | terrain (ablation) | player body (ablation) | sky/fog | post+UI |
|---|---|---|---|---|---|---|
| 0 valley overview | 15.40 | 2.41 | **6.77** | 1.49 | 1.63 | 0.69 |
| 1 plateau rim | 13.64 | 2.04 | **5.96** | 0.71 | 1.62 | 0.69 |
| 2 valley floor | 12.55 | 2.61 | 3.68 | 0.00 | 1.81 | 0.72 |
| 3 high ridge | 16.40 | 2.25 | **7.95** | 0.00 | 2.00 | 0.82 |
| orbit (4 m) | 15.94 | 3.05 | 5.45 | 2.37 | 2.47 | 1.42 |

Budget fails in P's area: terrain 3.7-8.0 ms vs 1.5 (worst offender), shadows 3.05 at the orbit (limit 3.0),
sky/fog 1.6-2.5 vs 1.5. TestRegion has no splat maps: its terrain runs the procedural branch (about 20 value-noise
evaluations per pixel: per-layer border jitter, per-layer height noise, macro/micro fbm) on top of triplanar
weights. First LOD-off run died with "DeviceLost: Out of memory" while loading (VRAM shared with Blender; the base
glb's 153 decoded textures, review R2-6).

LOD-off rerun (02:50 UTC, `target/perf/<second dir>`), same spots, p95 ms:

| spot | gpu_total | shadows | terrain (abl.) | player body (abl.) | sky/fog | post+UI |
|---|---|---|---|---|---|---|
| 0 | 10.99 | 2.96 | 3.03 | 0.00 | 1.02 | 0.44 |
| 1 | 9.02 | 1.36 | 5.33 | 3.24 | 1.11 | 0.47 |
| 2 | 5.56 | 1.24 | 0.00 | 0.00 | 0.76 | 0.32 |
| 3 | 9.55 | 0.97 | 1.89 | 0.04 | 0.93 | 0.40 |
| orbit | 10.65 | 4.38 | 0.00 | 3.05 | 0.85 | 0.35 |

Verdict: on this shared machine the two runs differ by up to 2x at spots where the body is not even visible
(spot 2 gpu_total 12.55 vs 5.56, terrain ablation 3.68 vs 0.00), so the GPU is being shared (Blender viewport,
other agents' runs, laptop clocks) and ablation differences below ~3 ms are noise. The only consistent signal is at
the orbit spot, where LODs are on in run 1: body 2.37 vs 3.05 ms and shadows 3.05 vs 4.38 ms (LOD + 5.4 k shadow
proxy vs the 2.5 M-triangle base), i.e. ~2 ms saved at the default camera, within the noise caveat. A trustworthy
baseline needs a quiet machine (no Blender, no parallel builds) and a release build; not possible while three agents
share it. Not claimed as the P4 release baseline.

## P4 Verdant Valley harness (05:00 UTC, dev build at 24e0815, noon, LOD auto; `target/perf/1796879462`)

| spot | gpu_total | shadows | terrain (abl.) | grass (abl.) | player (abl.) | sky/fog | post+UI |
|---|---|---|---|---|---|---|---|
| 0 | 20.96 | 2.72 | **5.87** | 0.61 | 1.29 | 1.85 | 1.13 |
| 1 | 18.66 | 4.30 | **10.12** | 0.00 | 0.00 | 1.85 | 1.07 |
| 2 | 18.89 | 5.32 | **9.07** | 0.30 | 0.00 | 1.79 | 1.21 |
| 3 | (68.84, GPU saturated by something else: every ablation 50+ ms, discarded) |
| orbit | 13.30 | 1.76 | 0.56 | 0.00 | 0.00 | 2.49 | 1.31 |

- Terrain stays the worst offender with baked splat maps too (5.9-10 ms where it fills the view), so the cost is not
  only TestRegion's procedural branch: 144 chunks x 4 cascades of shadow casters + depth prepass + an 8-layer
  fragment shader with per-layer value noise (no albedo arrays yet). Next step: split main / prepass / shadow for
  terrain alone (hide per pass) before changing anything; candidates: terrain casting only into the near cascades
  (far ridges via fog), shared noise for all layers, a coarser LOD bias for shadow views.
- Grass (bevy_grass MEADOW, High tier): 0-0.6 ms; cheap at these spots (the near field is small, far grass fades).
- Water: no ablation group yet (N/A); the lake is in view only at the dam.
- Spot 3 run was disturbed (frame 240 ms, cpu 126 ms): discarded.
Captures: `captures/vv_home_base_noon.jpg` (pad clearing, stations, splat terrain, sun shadow),
`captures/vv_dam_lake_noon.jpg` (lake surface ripples, shore grass). Visual issues seen: grass blades much darker
than the ground (MEADOW colours under this exposure; tune with `GrassFieldOverrides` tint or another preset), and
near-vertical cut walls along the reservoir's north shore (lake basin carving; P5 tuning).

## Worst offender: terrain (bca429a, terrain shadow proxies)

Root cause found offline (python over the baked Verdant heightmap): with `screen_error` 1 px @ 1440p / 60 deg the
per-chunk LOD 1 hand-over has a median of **1.6 km** (max-error metric; p95 metric 350 m), so practically every
chunk draws LOD 0 (129 x 129): ~4.7 M terrain triangles in the prepass, the main pass and each of the 4 cascades.
2 px would give 840 m, 4 px 470 m, 8 px 280 m (the old fixed 240 m). Kept COORD's 1 px rule for the visible
surface and took the shadow passes off it: visible LODs `NotShadowCaster`, per chunk a LOD 1 shadow proxy lowered
by its worst error on shadow-only layer 7 (a quarter of the triangles; never above the surface, so no acne).

Re-measured (dev build, `target/perf/1796883640`; agent R had Blender rendering during the run, so ablations are
noise again: terrain ablation 15.9 / 7.7 / 0.0 / 1.9 / 0.9 ms). The direct shadow-pass timings (pass sums, not
ablations) at the spots where rough terrain fills the view: spot 1 4.30 -> 2.24 ms, spot 2 5.32 -> 2.18 ms;
spot 0 2.72 -> 3.39, orbit 1.76 -> 2.40 (noise of +-0.7 ms). Capture at the home base unchanged (no shadow acne,
player shadow intact). Not yet a clean number: needs a quiet GPU. Further options if terrain stays over budget:
a 2 px rule (halves the LOD 0 radius), or an RMS/percentile error metric instead of the max (sharp road and erosion
edges dominate the max).

## Round 3 (after merging infra/integration 9a0fa01)

- R3-1 (F's review, merge blocker): the TerrainBuild stage now starts with the target region only when that
  region's manifest is loaded AND is the current load target (`handles::region::loaded_target_region`); otherwise
  (invalid catalog skipped into the fallback level, skipped manifest) the gate has nothing to build and the stage
  completes at once (info log). Prebuilt-root status is matched by region (a stale root never completes a stage).
  `region_terrain` is skippable like the other "Entering the world" region stages. Tests: loading
  `terrain_build_stage_without_a_region_completes_at_once`; the e2e `an_invalid_catalog_can_be_skipped_into_the_fallback_level`
  runs through the stage unchanged (fallback level reached); e2e `flow_save_app` answers ground requests with a
  ready root (stand-in for the region scene), so every e2e flow also runs through the stage.
- Terrain rule (COORD): `screen_error` 2 px @ 1440p; new `error_quantile` (1 = max, 0.95 = p95;
  `heightfield::lod_interior_error_quantile`); dev `SENTINEL_TERRAIN_SSE=<px>[,<q>]` for the comparison captures.
- Reservoir banks: recipe `lake.bank_max_deg` 35 / `bank_reach_m` 60: `water::bank` caps ground near the shore and
  `water::limit_banks` (after erosion, lowers only; eases to 80 deg away from the shore and near the dam) removes
  the cut walls. Report `lake_bank_max_deg` (3-40 m outside the shore, away from the dam) 65 -> **37.7 deg** (hard
  limit 40); 14.0 % of cells > 45 deg (was 14.3), walkable 1.81 km2, roads unchanged, leaks 0, hash ae1531c1a4605f21;
  lake_water_01 y 245.5 -> 242.1.
- Pad glow: placeholder glow strengths were in "physical" thousands but StandardMaterial's default
  emissive_exposure_weight 0 adds emissive after exposure, so 8000 = 8000 x white (the flare). Now screen units:
  pad 0.9, sites 0.3-1.2, nodes 0.8.
- Water ablation group (`ContentGroup::Water`, perf_budget water item).
- Visor glow in game (doc 07): `player_lod.ron` `visor` (materials ["Material.001"] = the LOD material whose base
  colour is Body/textures/Image_0.jpg, verified byte-identical in the LOD glb), emissive 4 x (1, 0.1, 0.06), exposure
  weight 0.15, mask texture from the `visor_glow` stage.
- Grass: foliage.ron `blade` colours (root = terrain grass layer, tip lighter, occlusion 0.25) over MEADOW; dev
  `SENTINEL_GRASS_BLADE` for before/after captures.
- Sentinel_Lod.glb regenerated for the d3fe68e rig export (the stale-LOD test failed after the merge).
- R2-6: rig busy (R, pelvis round 3): dedupe command posted to R, not run.

### Round 3 captures (dev build cbbfd68, noon unless noted; `captures/r3_*`)

- Terrain rule: the same 3 fixed camera spots (0, 1, 3 of camera.ron) with 1 px max (reference), 2 px max and
  2 px p95 (`SENTINEL_TERRAIN_SSE`). Mean absolute pixel difference to the reference: spot 0 0.06 / 0.13, spot 1
  0.55 / 0.28 (the lake's ripples move between runs), spot 3 0.06 / 0.09 (of 255); pixels off by > 20: <= 0.024 %.
  They look equal, so the cheapest ships: **2 px at the 95th percentile** (terrain.ron `error_quantile: 0.95`).
  Caveat: static shots cannot show LOD pops while moving.
- Reservoir: the north shore wall band is gone (`r3_reservoir_banks_noon.jpg`).
- Pad: 0.9 removed the flare but the disc still read as a bright flat plate; 0.4 ships.
- Grass: the blade colour change made almost no difference; the blades stayed near black at noon. Cause found:
  Bevy sorts directional lights shadow-less first, so the moon (no shadows, dark at noon) was light 0, the light
  bevy_grass treats as "the sun" (blades turn their normal toward it): at noon the blades faced the moon.
  Fix (sdk/sky/sun.rs `lights_shown`): one directional light at a time, the sun while it is up, else the moon
  while it gives light (a hidden light is not extracted). Re-capture pending the next build.
- Visor (side view at dusk, spot 2 + player 5 m away): too small/dark to judge; re-capture pending.
