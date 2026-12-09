# Agent C (Sentinel in the game) - LOG, 2026-12-08

## Reading (start)

- Board: BOARD.md, CONTRACTS.md (C1 placement handler, C2 Jump/Crouch, C4 embedded shim, C6 one stage, C8 deps,
  C9 no fmt, C10 no event deletion), MESSAGES.md, STATUS_A/B.
- CLAUDE.md (whole; Camera, Input, States, Assets, Libraries twice), README.md.
- Skills read fully: bevy (router), bevy-animation (SKILL + all 11 references), bevy-physics (SKILL + 5 references),
  bevy-assets (+ gltf-scenes), bevy-testing (+ app-and-time), bevy-custom-assets, bevy-core-concepts,
  bevy-ecs-systems, bevy-ecs-components, bevy-ecs-queries (SKILL), bevy-pbr-materials (+ custom-material),
  bevy-diagnostics-profiling, bevy-migration-0-19-to-0-20, bevy-input-actions (+ fixed-step-buffering),
  bevy-rendering (physics-boundary). Skimmed every other SKILL.md (description + gotchas).
- Design: GAME-Camera.md (facing, self fade 0.6 m, dither, target capsule), 06_tech_plan (tnua, foot IK note,
  16.6 ms budget), 08_roadmap (M1).
- Rig: assets/Rig/README.md (all), leg_{left,right}_joints.json (bones, helpers_v6, followers.link,
  root_height_offset_v6, cycles, pose_library), tools/part-viewer/leg_rig.html (localAxis, jointQuat, readBack,
  linkSwing, helperQuat, linkQuat, settleGround, __selfTest).
- Code: logic/player/*, logic/character/*, sdk/animation/*, sdk/physics/*, scene/characters/*,
  sdk/assets/{handles/*, stages.rs, plan.rs (CollectionKey), loaders/*}, sdk/world/{embedded.rs, validate.rs},
  logic/camera/{facing.rs, input.rs, mod.rs, tests.rs}, sdk/camera/{systems.rs, golden.rs}, scene/camera/{fade.rs,
  spawn.rs}, events/{mod.rs, messages/player.rs, triggers/animation.rs}, scene/world/dev/mod.rs.
- Crate sources: bevy-tnua 0.33.2 (lib, controller, builtins walk/jump/crouch, sensor_sets, examples, tests),
  bevy-tnua-rapier3d 0.19.2 (lib), bevy_rapier3d 0.37 (plugin build, timestep modes, writeback),
  bevy_animation 0.20.1 (animate_targets, masks, events, ActiveAnimation seek/update).

## Facts verified (2026-12-08)

- `assets/Rig/export/Sentinel_Rig.glb` is the real file (163,171,788 bytes). Leg JSONs are plain text (only
  *.glb/*.blend/*.r16/terrain png are LFS in .gitattributes).
- glb: scene root node `Sentinel_Rig` (identity) -> `Root` bone (identity rest) + 167 mesh nodes; one skin of 100
  joints; 95 skinned nodes, 72 rigid meshes parented to bones. Arm bones = `Shoulder_Yaw.<s>` subtree.
- Every leg/arm clip keys all 100 bones (300 channels), samplers LINEAR (+ STEP on constant channels).
  Keyframes start at 1/24 s (frame 1), e.g. Walk 33 keys 0.0417..1.375 s: the loop is frame 1..33 (1.3333 s);
  Bevy's clip duration is 1.375 s, so plain looping would hold frame 1 for 1/24 s every cycle (hitch).
- Rig maths re-checked in Python (scratch sanity.py) over every keyframe of all 9 leg cycles, both legs:
  main joints single-axis within 0.042 deg, helper rule 0.042 deg, knee link table 0.029 deg.
- tools: `tests/rig_golden/gltf_rig.py` (stdlib glb reader, FK, LBS) + `measure_clips.py`:
  - rest sole y = -0.9513 m; character height above soles 1.857 m; half width x 0.562 m (shoulders/arms);
    depth z -0.174..+0.222 m.
  - Root bone: horizontal translation 0 in every cycle (no horizontal root motion); vertical only.
  - Run: authored ground speed 2.44-2.48 m/s (planted sole slide fit), stride 2.03-2.07 m per 0.8333 s cycle;
    touch-down phases L 0.0, R 0.5.
  - Walk: authored ground speed 0.535-0.537 m/s, stride 0.714-0.716 m per 1.3333 s cycle; main touch-downs
    L phase 0.0625 (key 2), R 0.5625 (key 18). Clip quirks: the planted foot lifts 22 mm mid-stance (keys 9-11 L)
    and the swing foot scuffs the ground mid-swing (keys 25-28 L / 9-12 R).
  - Idle: 2.0 s sway, feet planted. Crouch: keys 0-8 down (-404 mm root), hold 8-40, up 40-48.
    Land: keys 0-8 squat (-246 mm), hold 8-28, up 28-36. JumpTuck: keys 0-12 tuck (-312 mm root), hold 12-20.

## Design (12:40-13:30)

- C1 assets: `CollectionKey::SentinelRig` + `sdk/assets/handles/sentinel_rig.rs` (hand-written AssetCollection like
  VisorMask: typed loads of the root glb + two `LegRig` JSONs; no panic if the types are unregistered), one dispatch arm
  each in `load_collections` / `finish_stage`, stage `sentinel_rig` (weight 4, 2 retries, 60 s stall, skippable) in
  "Entering the world". Leg JSONs: own `AssetLoader` (`sdk/animation/rig/asset.rs`) that validates while loading
  (`rig/data.rs`: schema, side, unit axes 1e-3, anat_sign +-1, 12 required joints, helper sources, k in 0..1, link
  bone, table keys numeric + strictly increasing after sort). ".json" is shared with other loaders: typed loads and
  handle-based reloads pick the loader by type (checked bevy_asset 0.20.1 reload_internal), no untyped JSON load exists.
- Rig maths (`rig/maths.rs`): pure port of leg_rig.html. Binding (`rig/binding.rs`): named hierarchy under the
  scene root -> rest world rotation by chain product (excludes the instance root's own offset/yaw) -> local axes;
  every missing bone listed in one error. Followers (`rig/follow.rs`) in PostUpdate after `bevy::app::AnimationSystems`,
  before `TransformSystems::Propagate`; plus root height cancel (`root_rest_blend`) for the air pose.
- Physics: Rapier moved to FixedUpdate (`in_fixed_schedule`, TimestepMode::Fixed = Time<Fixed> 60 Hz); Tnua plugins in
  FixedUpdate (Tnua requires the same timestep as Rapier; variable PostUpdate stepping would also run slow-motion
  under 60 fps with max_dt 1/60). Tnua's ground ray starts at the body origin, so the body cannot be the player
  entity whose origin is the feet (camera frozen code reads player translation as feet): separate body entity, player
  follows it interpolated. Rotation fully locked (facing rule writes the player's yaw; the body never turns).
  Tnua walk speed = 1 so desired_motion is m/s. Tnua has no step-height parameter: steps are climbed by the floating
  spring below the capsule (`step_height_m` = capsule clearance).
- Placement handler in PostUpdate: sees orders from anywhere in Update, including the spawn frame.
- Settle hold: body held (TnuaToggle::Disabled, gravity 0, velocity 0) until a downward ray finds ground or 8 s;
  re-armed by every placement (B's C1 refinement ACKed).
- Animation: no AnimationTransitions (one main clip at a time); per-node weights from a pure blend
  (`sdk/animation/locomotion.rs`), inputs smoothed. Seek-driven clip times (loops start at key 1: avoids a 1/24 s hold).
  Masks: groups 0/1 = arms (Shoulder_Yaw.<s> subtree), 2 = body; every clip keys all bones so masks pick owners.
  Arms: L3/R3_Pose_Relaxed masked to their arm. Footsteps: two event-only clips (duration 1 = one loop) at the cycle
  rate, only the step source's unpaused (Bevy fires events of every unpaused clip regardless of weight).
- Self fade: hide with hysteresis (no dither material yet; reasons in fade.rs).

## Gates and fixes (13:30-15:30)

- First compile: 1 error (lifetime in `BodyPart::of`) + unused imports. First test run: 350 passed, 26 failed:
  B0001 query conflict (placement handler's player `&mut Transform` vs `CharacterBodies`' body `&mut Transform`:
  fixed with `Without<CharacterBody>`), `Quat::angle_between` precision (~3e-4 rad from acos near 1: new
  `rotation_angle` = 2 atan2(|v|,|w|) for tests), crouch ramp overshoot bug (moved below its target), right leg link
  table differs from the left (test now checks every JSON entry), jump apex +17 % with Tnua's takeoff / peak extra
  gravities at 60 Hz (exposed both in controller.ron, set 0: apex within 5 %), message draining in the logic test
  (messages live two updates), and my new loading stage stalled B's headless flow test (collection without the
  registered types now reports no handles: the stage completes, the player keeps the capsule).
- Gates on 47c2f96: clippy -D warnings clean (default + dev), cargo test 376 passed, --features dev 379 passed.
- Disk fell to 7.3 GB free during the dev build: BLOCKED posted, target/debug/incremental (19 GB) deleted per BOARD.

## Runtime run 1 (15:02, dev build of 47c2f96, game lock held ~1 min)

- Env: SENTINEL_AUTO_CONTINUE_SECS=1 SENTINEL_AUTO_READY_SECS=1 SENTINEL_TERRAIN_TEST=1 SENTINEL_PLAYER_AT=-210,120,
  autowalk script, 8 screenshots, exit after 29 s.
- Stage sentinel_rig: 9.03 s (3 items). "the rigged Sentinel is bound". Placement on the terrain at y 46.56.
- Frame time (dev build, TestRegion terrain + sky, Sentinel): 28-43 ms (23-35 fps); GPU top-level sum ~10-12 ms
  (shadow pass 4.1-5.5 ms, main opaque 1.5-2.5 ms).
- Screenshot 0 (idle): the Sentinel stands on the terrain, seen from behind, arms relaxed down (no T-pose), soles
  on the ground, no exploded parts.
- Bug found: the autowalk script ran unordered with the input bridge, which overwrote the intents (no walking, no
  crouch, a jump press every frame -> many short hops: 11 PlayerJumped). Fixed: script runs after GameSet::Input.

## Independent review (subagent, diff f1d4de2...47c2f96)

Fixed: (1) settle hold moved before Tnua's sensors (stale tracker data on release); (2) no actions fed while held (a
press during the hold fired on release); (3) bodies' GlobalTransform refreshed before Tnua's sensors (second fixed
step in a frame sensed from the old position); (4) tests with 2 and 0.5 steps per frame; (5) jump buffer for taps
(a press is fed for input_buffer_s or until a jump starts); (7) self fade moved to PostUpdate (sees this frame's
FadeAlpha) and applied every frame (a model bound while faded); (10) logic test uses sdk::physics::wall_collider;
(11) no panicking resource_mut in PhysicsPlugin; (12) stronger helper property test, footstep events fired in an app
test, landing count pinned. Answered without code change: (6) placement in PostUpdate is needed for the spawn-frame
order; the view catches up one frame later (camera cut on travel) - documented; (8) several landings in one frame
share the last impact speed - documented; (9) checked: a sub-threshold landing already advances the running landing.
- Test fixes after the review changes: the uneven-frame jump test checked the feet against the float height (the
  landing dip compresses the spring by ~0.11 m): now checks the capsule bottom against the ground; the tap test
  overwrote the controller-owned jump buffer: now leaves the command alone. testdev: 381 passed.

## Runtime run 2 (16:4x, dev build with the review fixes, lock held ~1 min)

- Script idle 5 / right 3 / sprint 3 / jump 1.5 / idle 2.5 / crouch 2.5 / crouchwalk 2 / left 3 / idle 2; state log
  every 0.5 s. Observed: Idle -> Walk (run clip weight 1.00, rate 1.95 cycles/s at 4 m/s) -> Sprint (rate 3.66 = 3.05x
  authored) -> exactly one PlayerJumped, Air, exactly one PlayerLanded (impact 7.72 m/s, land weight 0.60) -> Idle ->
  Crouch (crouch weight 1.00) -> crouch walk (crouch 0.65, walk 0.21, run 0.14) -> Walk -> Idle.
- Screenshots (looked at each): shot_0 idle 4.5 s: Sentinel stands, arms relaxed, no T-pose (terrain chunks still
  streaming in: flat backdrop, not ours). shot_1 walking 45 deg right: run pose, body turned toward the walk
  direction (yaw -45). shot_3 sprint: stance foot on its shadow, swing leg back. shot_4 rising: knees tucked, body
  well above its shadow. shot_5 falling: legs straighter (tuck 0.3), shadow offset. shot_7 crouch: deep crouch,
  feet on the ground at the shadow. No exploded parts seen in any shot.

## Perf runs (same spot, idle, 24 s each, back to back; NOTE: other agents' cargo builds ran during both)

| Body | frame ms (avg / best, last 8 logs) | GPU top-level sum ms (avg / min / max) | shadow pass | main opaque | early prepass |
|---|---|---|---|---|---|
| Sentinel | 72.4 / 59.4 | 15.39 / 13.63 / 17.33 | 6.18 | 2.98 | 1.35 |
| Capsule | 52.2 / 30.8 | 7.88 / 5.82 / 10.23 | 1.71 | 1.85 | n/a |

CPU frame times are dominated by machine load (concurrent rustc), so only the GPU difference is meaningful: the
Sentinel costs about +7.5 ms GPU, mostly the shadow cascades (+4.5 ms) and the opaque + prepass passes; the 06_tech_plan
budget for "structures + props + characters" is 2.5 ms. Run 1 (less load) showed 28-43 ms frames with the Sentinel.

## Final gates (on the review-fix commit)

- `cargo clippy --all-targets -- -D warnings`: clean. `cargo clippy --all-targets --features dev -- -D warnings`: clean.
- `cargo test`: 378 passed, 0 failed. `cargo test --features dev`: 381 passed, 0 failed.
- Golden (`cargo test rig_maths_reproduce -- --nocapture`): "144 samples; main joints off-axis max 0.0000 deg, helpers
  0.0001 deg, link at keyframes 0.0001 deg, baked link between keyframes up to 5.00 deg (Leg_Cycle_Run t=0.5208
  Knee_Link_Upper.L)". The fixture samples 4 midpoints per clip; the README's 10.25 deg worst case lies elsewhere.
- REPORT.md: the subagent harness refused to write a report file; the report is the final reply to COORD.
