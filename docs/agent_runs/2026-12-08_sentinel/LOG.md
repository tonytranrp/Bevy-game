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
