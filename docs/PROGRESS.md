# Progress plan (updated 2026-12-12)

One page for "where is everything". Status words: **Done** (built, tested, in `main`), **Partial** (some of it
in `main`, the rest listed), **Not done** (not started or only a stub). Design sources: `Design/Environment
Design/08_roadmap.md` (milestones), `Design/Research/` (docs 01-10), `Design/GAME-Camera.md`.

Since 2026-12-11 all work happens on `main` in the main checkout. The phase-2 worktrees (`fixes`, `motion`,
`perf`) were merged into `main` and removed; their logs stay in `docs/agent_runs/2026-12-09_*`. The rig agent's
branch (`phase2/rig`, round 4) was merged on 2026-12-12 and its worktree removed; its brief and status are in
`docs/agent_runs/2026-12-11_rig_R/`. No worktrees remain.

## Roadmap milestones

| # | Milestone | Status | What is missing |
|---|---|---|---|
| M0 | Terrain spike | **Partial** | Everything built (chunks, 4 LODs per chunk by measured error, splat, Rapier heightfield = LOD 0 mesh, tests). Missing: the exit check "60 fps on the target PC" as a release-build baseline on a quiet machine (only noisy dev-build measurements, `docs/agent_runs/2026-12-09_perf/LOG.md` P4). |
| M1 | Third-person grey-box | **Partial** | Camera, walk / run / sprint / crouch / jump, step-up, mantles, sky + sun all done. Climbing and slides are merged but early (see "Movement"). Missing: a profiler capture within budget; a "feel" pass over the whole valley. |
| M2 | Look-dev slice | **Partial** | Done: splat material, bevy_grass, lake / river water, reservoir banks. Not done: Poly Haven rocks, trees (LODs + impostors), gravel road material, side-by-side reference shots, GPU budget table at 3 spots. |
| M3 | Full Verdant Valley | **Not done** (terrain only) | Procedural valley terrain, lake and roads exist. Not done: scatter tool, paths network props, waterfall, dam model, village, lookout tower, zone screenshot sets. Region objects are PLACEHOLDER meshes. |
| M4 | Systems | **Partial** | Done (logic + tests): world clock, weather state + fog / dimming, wind state, energy sites (repair -> power on), gathering nodes, refining jobs, region unlocks, travel + local teleport, saves, settings. Not done: rain / wind visuals (no particle crate yet), teleport device UI, the full play loop played through end to end. |
| M5 | Lobby vista | **Not done** | Lobby uses the background stub. |
| M6 | Second region | **Not done** | |
| M7+ | Other regions, wildlife, NPCs | **Not done** | |
| A1 | Music and voice | **Partial** | Done: `bevy_seedling` 0.9 mixer (master, limiter, Music / Ambience / Sfx / Ui / Vo buses on the `audio` settings), music deck, lobby music with fades (the track itself is local-only, `assets/Audio/Music/_local/`). Not done: stems, Verdant Valley theme, event cues with real files, voice lines, the -24 LUFS 30-minute check. |

## Areas

### Movement and traversal (`logic/player`, `sdk/physics`) — Partial
- Done: Tnua floating capsule, gaits (walk 1.5 / run 4.0 / sprint 6.5 / crouch 1.6 m/s), frame-rate independent
  shaping, coyote time, jump buffer, stick dead zones, move basis hold across camera cuts, step-up 0.3-0.6 m, low
  and high mantles, landing tiers by drop height.
- **Partial, merged 2026-12-11 (agent M's last round, never played in a game window):**
  - Climbing: rock / ladder surfaces from 65 deg, untagged faces from 70 deg; 3-sweep wall probe; grab, climb, top
    out (ClimbOver mantle), climb down, let go, jump off, exhausted slip. Missing: lunge, ledge hang + shimmy, wet
    rock penalty, Tnua radar gate, climb animation clips (the body shows its current pose).
  - Stamina: pure, exact at any frame rate. Missing: scramble drain on 38-45 deg uphill, a HUD bar.
  - Slides: ground steeper than 45 deg for 0.1 s; 8 m/s downhill, +-2 m/s steer. Missing: the 60 % slide jump.
    **Known bug:** on a 55 deg ramp the body leaves the surface (Tnua reports it airborne from the first frames,
    it ends up ~0.9 m above the ramp), the slide ends mid-ramp and the run-out counts as a 2.2 m Medium landing.
    Not caused by the slide speed (scaling it by cos(slope) changed nothing). Test
    `logic::player::tests::a_too_steep_ramp_is_slid_down` is `#[ignore]`d until this is fixed.
- Not done (doc 06): shared input buffer for all buttons (only jump has one), facing spring, pivot clip on
  reversals, stop clips + 2-frame stick debounce.

### Character, rig, animation (`assets/Rig`, `sdk/animation`) — Partial
- Done in `main`: rigged Sentinel, locomotion blend space (slow walk -> sprint), arm layers, foot IK, lean, gaze,
  body LODs + shadow proxy, self fade, visor glow.
- **Pelvis rig v7.3, Partial (merged 2026-12-12, agent R round 4):** hip plates on partial-follow bones, visible
  hip motors (drum always inside its window), re-baked, re-exported, LODs regenerated (LOD0 81.5 k ... LOD3 4.7 k,
  shadow 5.7 k tris). Passing: no stretch, no drum misses, rest pose unchanged, right pouch clear, glb exact, bake
  error 0.14 deg, total 79.8 k tris, all Rust tests. Fixed in v7.3: the black panel above the right thigh pouch,
  loose stator vertices, the Blender-playback bake error.
  Still failing (game-camera gates): crossings (median 49-110 px, gate 15) and see-through behind the thigh (max
  ~110 px, gate 50). Open defects: D1 gap behind the thigh when the leg swings forward (the main one), D3 crotch hole
  at flex 30-60 deg, D4/D5 cuff rim and side band biting the butt plate (flex > 90 / > 30), D6/D7 slots at rotation /
  abduction, D8 stair-stepped seams, D9 toothed motor window edge, D10 strips under the motor at flex 90-110; side-band
  fills are 10 k tris each (budget 6 k). Rejected after measuring: ball-joint housing sphere, smoothed plate borders,
  side-band k search. Not run: the part viewer's `__selfTest()` in a browser; no Meshy work this round.
  Pictures and video: `assets/Rig/_inspection_pelvis/v73/`; log `docs/agent_runs/2026-12-11_rig_R/STATUS.md`.
- Not done: climb / slide / mantle clips, stop and pivot clips, hit reactions (doc 05).

### Terrain, sky, water, grass (`sdk/terrain`, `sdk/sky`, `sdk/water`, `sdk/foliage`) — Partial
- Done: terrain build + LOD rule (2 px at 1440p, 95th-percentile error since 2026-12-11), terrain shadow proxies,
  sky with sun / moon / exposure, fog from weather, lake and river water, grass over the valley.
- Merged 2026-12-11, **not yet seen in a capture**: grass faces the sun (only one directional light on at a time;
  before, the blades faced the moon at noon and looked black), pad glow 0.4.
- Open: review R3-3 (grass ground offset by up to half a cell from the terrain; not confirmed fixed), re-capture
  of the visor glow at dusk, LOD pops while moving (static shots can't show them), CDLOD morphing (left for later).
- Not done: trees / rocks scatter, road and path materials, waterfall.

### Front end, menus, UI — Done (small gaps)
- Done: boot screen, title moment, lobby hand-off, ready / countdown, loading screens, notifications, pause menu
  with tabbed SETTINGS (choice fields with < / >) and SAVE GAME panels, Continue / New game.
- Open: the pause panels were never captured in a screenshot; settings layout at UI scale 2.0 not checked by eye.

### Saves and settings — Done
- Crash-safe save files with backups, autosaves, Continue, migrations; settings sections incl. `audio`,
  `accessibility` (reduce flashing, UI scale), `input_bindings`.

### Camera — Partial
- Done: orbit, aim, fixed spots, dev free camera, collision, terrain clamp, shake, render presets.
- Stubs (maths tested, not wired): interaction, authored shot, inspect, cinematic, traversal, framing, photo
  mode; look-ahead, obstruction fade, camera volumes, wind.

### Not started
- Particles / VFX (`bevy_hanabi` planned), outlines, navigation, NPCs and AI (doc 08), spatial audio and
  soundscape (doc 09), ecology and weather effects (doc 10), hit response (doc 05).

## Checks on the merged `main` (2026-12-11)

On the merge of `phase2/fixes`, `phase2/perf` and `phase2/motion`: `cargo fmt --all --check` ok; `cargo clippy
--all-targets -D warnings` ok with and without `--features dev` (after 4 small fixes to agent M's unfinished code:
a missing `StaminaTuning` export, a clashing test name, a duplicate match arm, a collapsible `if`);
`cargo test --workspace`: game 689 passed + 1 ignored (the slide bug above), architecture 57, mesh_lod 23,
terrain_bake 50, visor_mask 5; `cargo test --features dev`: 700 passed + 1 ignored, architecture 57.
Not checked: nothing was run in a game window (climbing, slides, the grass fix, the audio and the pause panels
were never seen running in the merged build).
