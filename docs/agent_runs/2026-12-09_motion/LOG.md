# Agent M (motion + character), phase 2 — LOG

Worktree `Bevy game-worktrees/motion`, branch `phase2/motion`, from 65f4d9f. Times are local (2026-12-09).

## 06:20 Start

- Read BOARD.md, MESSAGES.md, CLAUDE.md (Player and the Sentinel), sdk/animation/**, sdk/physics/controller*,
  logic/player/**, logic/character/**, scene/characters/player/**, tests/rig_golden/**, tests/architecture.rs.
- Background: `cargo test --features dev --no-run` (CARGO_BUILD_JOBS=8) for the first build.
- Research files (`Design/Research/01_*.md`, `02_*.md`) not present yet: M1-M3 first.
- Rig facts read from the glb JSON (no LFS change): 268 nodes, 167 mesh nodes, one skin (legs); Body_Head and
  Body_Torso are rigid mesh nodes under Root (no neck/spine bone); arms = Shoulder_Yaw/Pitch/Tuck -> Elbow ->
  Forearm_Twist -> Wrist_Flex/Dev; Shoulder_Plate_01/02 bones per arm (rigid plates on Shoulder_Tuck).
  The glb is 163 MB: ~14 MB textures, ~2 MB animation, the rest mesh data (100 clips incl. demo/test clips).

## M1 design: two-bone foot IK + pelvis (sdk/animation/rig/ik.rs pure, rig/foot_ik.rs ECS)

- Chain per leg (all single-axis, limits = `range_human_deg` x `anat_sign` from the leg JSON):
  Hip_Flex (X) -> Hip_Abd -> Hip_Rot -> Knee -> Ankle_Flex -> Ankle_Inv. Hip joints share one pivot.
- Solver (pelvis frame, pure): (1) knee angle in closed form so |hip - ankle| = |hip - target| (rotation of the
  ankle about the knee hinge: |u|^2 + |v|^2 - 2(c0 + c1 cos d + c2 sin d) = d^2, the root nearest the current
  pose, clamped to the knee limits); (2) hip flex + abduction by CCD (hip rotation keeps the clip's value) to aim
  the ankle at the target; (3) ankle flex + inversion by CCD to turn the foot's sole normal to the wanted up;
  2 outer passes (the ankle-flex pivot moves the Ankle_Inv origin 18 mm). Every joint clamped to its limits
  (widened to include the clip's own pose so the IK never snaps a clip pose back into range).
- Ground: one ray per foot straight down at the animated ankle's x/z (sdk/physics `GroundProbe`, ignores
  sensors and the PLAYER_BODY group). Animated ground = the player's feet plane (model soles at rest).
  Offset per foot = ground hit - feet plane (+ the slope correction h0 (1/n.y - 1) for a planted, aligned
  foot), clamped; pelvis drop = min(offsets, 0), clamped; foot target = animated ankle + offset (relative to
  the lowered pelvis this is always up = more knee bend, so every target is reachable).
- Planted weight from the clip itself: the animated sole height above the feet plane, 1 below
  `contact_m.0`, 0 above `contact_m.1` (no phase tables: works for every clip and blend). Sole alignment to the
  ground normal x planted weight, tilt clamped to `max_tilt_deg`.
- Smoothing: critically damped springs (camera's `SpringF32`) on each foot offset and the pelvis drop.
- Weight: `FootIk.weight` on the bound instance (scene writes 1 - air); 0 in the air -> clip poses untouched.
- Order (PostUpdate): AnimationSystems -> root height cancel -> foot IK -> helpers + knee link (followers
  re-derive helpers from the IK'd main joints) -> TransformSystems::Propagate. World transforms for the IK are
  composed from local `Transform`s up the `ChildOf` chain (propagation has not run yet this frame).
- IK tuning from 01_human_locomotion.md s11/s12.3: sole alignment clamped to 25 deg, pelvis spring half-life 0.08 s
  (~0.1 s smoothing). Rest translations added to the golden fixture (`extract.py` writes `translation:` per rest node;
  rerun: 41 rest nodes, 123 kB) so the IK app tests pose the REAL leg geometry with real clip samples.

## 06:50 COORD inputs received (research 01, 02, 04 in the worktree)

- COORD decisions noted: movement = walk 1.5 / run 4.0 (default) / sprint 6.5 m/s, walk toggle action (LeftAlt,
  stick tilt); safety fix (fall cap 25 m/s + CCD) right after the current item; traversal plan (04) becomes M8.
- Blender: no GUI instance and the MCP add-on server is not running (add-on on disk is outdated for the MCP
  protocol). Decision: drive Blender 5.3 headless (`blender.exe -b <blend> --python <script>`) for all rig work. No
  other app is touched; results verified on disk.

## M2 design: head look-at (sdk/animation/gaze.rs + logic/character/gaze.rs)

- The rig has no neck bone: `Body_Head` is a rigid mesh node under `Root` whose origin sits on the torso top
  (glb: node at y 0.662 in Root space, head mesh 0..0.243 m above it, torso mesh top at 0.662). Turning that node
  about its own origin is a neck pivot with no rig change. It is not keyed by any clip, so the look-at writes the
  absolute rotation (rest x yaw x pitch) every frame.
- Numbers from 02_human_vision_and_camera.md s8.2: visor-only zone 12 deg, head = 0.8 x the rest, yaw +/-60, pitch
  -40/+35, acquire 80 / release 90 deg, latency 0.15 s, half-lives 0.06 aim / 0.1 alert / 0.3 idle, glances every
  3-8 s (0.5-2 s, 10-40 deg), camera stare <= 2.5 s, fixation 6 m ahead while moving, fade out 5.0-6.5 m/s.
  The visor hot-spot itself is not built (no in-game visor material); its share simply does not show. Upper-torso
  share is skipped: Body_Torso carries the arms' sockets (rigid), turning it would detach the shoulders.
- Priorities (logic): aim > point of interest (pads, sites, nodes, stations within 25 m and +/-60 deg) > camera in
  front (look back <= 2.5 s) > camera looking around (aim >= 20 deg off forward) > moving (point 6 m ahead) > idle
  glance / forward. Stage `RigStage::Gaze` after the followers (PostUpdate, before propagation).

## Safety fix (COORD, 04_traversal_and_climbing.md)

- `controller.ron` `physics.max_fall_speed_mps: 25` applied in FixedUpdate before the step (CharacterSet::Prepare)
  and after it (Track, so CharacterMotion reports the capped speed); `Ccd::enabled()` on the body. Test
  `long_falls_are_capped_and_never_tunnel_through_thin_ground`: 60 m drop onto a 0.1 m slab (settle hold ended
  by hand: its 60 m probe does not reach), fastest fall <= cap, lands on the slab.

## M3 design: gaits + velocity shaping (controller feel)

- COORD gaits: walk 1.5 (walk toggle `gameplay.walk` = LeftAlt, or stick tilt < 0.5: a quarter tilt creeps at
  0.75 m/s), run 4.0 (default), sprint 6.5, crouch 1.6. `MovementMode::Run` added (fact enum; the camera treats Walk
  and Run alike). HEADS-UP posted.
- Velocity shaping (logic/player/movement.rs `shape_velocity`, pure): the command changes from the body's ACTUAL
  planar velocity (a wall that stops the body stops the ramp) by at most: along the velocity the wanted gait's
  acceleration (walk 2.5 / run 3.6 / sprint 2.0 m/s^2) or the current gait's deceleration (3.0 / 5.5 / 5.0); across
  it 6 m/s^2 (yaw rate a / v: 86 deg/s at a run). Below 0.3 m/s the heading is free. Tnua's own acceleration
  stays 40 (it just tracks the command), so controller_tests keep testing Tnua. Numbers: 01 s12.4, s5.
  Measured in tests: 0->4.0 in 1.11 s, 0->1.5 in 0.60 s, 4.0->6.5 in 1.25 s, stop from 4.0 in ~0.73 s, half a
  second of a 90 deg stick turn at a run turns the velocity ~43 deg while keeping > 3 m/s.
- Jump height stays 1.1 m (robot gameplay; the research's 0.45 m is a human CMJ number; noted for playtests).

## M4: new cycles authored in Blender (headless) — assets/Rig/scripts/author_cycles.py

- Clips Loco_Walk (1.5 m/s, 23 keys = 0.958 s, stride 1.4375 m, 125 spm), Loco_Run (4.0, 17 keys = 0.708 s,
  2.833 m, 169 spm), Loco_Sprint (6.5, 13 keys = 0.542 s, 3.521 m, 222 spm). Research targets (01 s2.2): walk
  1.46 m / 0.97 s / 123 spm; run 2.8 m / 0.70 s / 171 spm; sprint at 6.5 interpolated 3.83 m / 0.59 s / 204 spm.
  The sprint uses 13 keys (222 spm, inside the +-10 % human band) because a 0.80 m hip-ankle leg cannot cover a
  longer stance: see the reach note below.
- Method: stance foot planted, sliding back at exactly the clip speed; pelvis (Root) height from the supporting
  leg's stance knee curve (mirrored about mid stance), trailing foot rolls onto the toes (MTP pivot, toe joints
  extend so the claws stay flat) until reachable; swing = research curves (walk s3.1, run s3.2, sprint s3.3) +
  corrections fading in/out at toe-off / contact, then a clearance lift; flight = ballistic arc; trunk lean on
  Root (walk 2, run 8, sprint 10 deg, s3.4); arms contralateral (shoulder +-17 / 30 / 42 deg, elbow 32+-17 /
  90+-12 / 88+-12, s4); hands keep the relaxed pose; driven bones keyed with evaluated values.
- Reach limit found while authoring: the research duty factors (run 40-42 % heavy, sprint 28-30 %) need 1.16 m /
  1.14 m of stance travel, more than the Sentinel's leg reaches (hip-ankle 0.80 m; IK error 100+ mm). Chosen duty:
  walk 0.58 (s1.1 says ~0.61), run 0.33 (contact 0.235 s, a normal human run), sprint 0.24 (0.13 s).
- Generator report (dry run): walk bob 44.5 mm (s3.4 target 45-50), IK error <= 1.9 mm, stance slide 1.50 m/s,
  swing clearance 24 mm, deepest sole -4.8 mm; run bob 47.8 mm (s10: 50-60), slide 4.00-4.02 m/s, IK <= 0.8 mm,
  knee 90 deg in swing, clearance 15 mm; sprint knee 115, hip 70, bob 44 mm, IK <= 1.6 mm.
- Known: knee > 74-79 deg shows the rocker-link crossing noted in assets/Rig/README (run / sprint swing).

## M1 results (app tests on the real leg geometry, fixture rest transforms + real clip samples)

- First test version compared ankles with the rest ankle height: wrong (clips tilt the feet, the idle ankle sits
  20 mm above rest). Fixed: each test poses the same clip sample on flat ground with the IK off as the reference
  (`reference()`); a slope foot must keep the clip's ankle height above the ground under it (/ n.y) and its sole
  normal = the clip's turned by the ground tilt.
- Flat ground: |gap| < 3 mm, sole unchanged < 0.5 deg, pelvis < 1 cm (the IK leaves a flat-ground clip alone).
- 12 deg side slope: gaps < 10 mm, soles within 3 deg of the slope, pelvis drops.
- 25 deg side slope: gaps 2.0 / 2.1 mm, pelvis drop 0.199 m, ankle residual < 0.01 mm; the soles roll only
  11.4 / 13.3 deg short of the slope: Ankle_Inv's axis is the oblique subtalar axis (JSON (-0.17, 0.67, 0.72)) and
  its range is -20..30 deg, so a sideways roll is limited (as in people). Test bound: < 15 deg left.
- Walk up 25 deg: planted soles gap <= 2 cm, tilt 15 deg short (ankle dorsiflexion limit 20 deg from the JSON);
  swing toes may touch the uphill slope by <= 2.8 cm (the ray is under the ankle, the toes 12 cm ahead).

## M5: camera from 02_human_vision_and_camera.md (s9 checklist)

- look.sensitivity 0.003/0.002 -> 0.0015/0.0012 rad per count (s2.1 rule of thumb "very fast at 1600 DPI";
  saved player values stay valid: the settings clamp is 0.1x..10x of the default).
- orbit.smoothing.rotation_half_life_s 0.04 -> 0 (s2.1: ~58 ms look lag for a mouse); new
  vertical_half_life_s 0.2 (pivot y only; horizontal stays 0.08) filters the 5-6 cm gait bob.
- New orbit.recenter_max_accel_deg_s2 150: the recenter swing's speed ramps (0 -> 60 deg/s in 0.4 s) instead of
  jumping to the cap (s3.2). State `recenter_rate` in OrbitState, reset on look input / done / start.
- aim.fov_deg 48 -> aim.fov_scale 0.8 x the player's FOV (s1.4; = 48 at the default 60); inspect uses it too.
- fov min/max 50/75 -> 45/80 (s1.4); kick rise half-life 0.25 -> 0.3, new fall half-life 0.45 (s3.2).
- shake.max_offset_m 0.04 -> 0.01 (s3.2: translational shake is bad in 3D); rotation cap 2.5 kept.
- wind 0.3 deg @ 0.4 Hz -> 0.12 deg @ 1.0 Hz (s3.1: 0.2-0.4 Hz is the motion-sickness peak band).
- collision.target_height_m 1.8 -> 1.86 (the Sentinel is 1.857 m to the hood top: the lens never enters the hood).
- Not changed: FOV default 60 (s1.3 ok for PC), recenter delay 2.5 s / rate 60 deg/s, shake rotation, blends 0.35 s,
  collision ease-out 0.35. Reduce motion already turns auto-recenter fully off (stricter than s9's 50 % speed);
  look-ahead and framing bias are still stubs (nothing to halve).

## M6: procedural secondary motion (sdk/animation/secondary.rs, RigStage::Lean before the foot IK)

- Lean: pitch = 0.7 atan(a_fwd / g) clamped 15 deg, roll = 0.7 atan(a_side / g) clamped 20 deg (01 s12.3, s5.3:
  tan theta = v^2 / (g r) is the k = 1 case), spring half-life 0.12 s. Applied to the Root bone as a rotation about the
  soles' point (the feet stay, the body tilts over them); the foot IK that follows re-plants the feet. Acceleration =
  smoothed (0.08 s) difference of PlayerVelocity in logic/character/animation (`CharacterAnimation.accel`).
  Test numbers: run start 3.6 m/s^2 -> 14.08 deg forward; braking 20 m/s^2 -> clamp -15; 4 m/s on a 4 m radius ->
  0.7 x 22.2 deg roll; app test: head 1.75 m up moves 0.43 m forward, soles stay within 1 mm.
- Landing dip: 12 mm per m/s of impact speed, max 8 cm, spring back 0.12 s (01 s10 "pelvis dip on contact").
- Armour follow-through: skipped. The only plate bones (Shoulder_Plate_01/02) are rule-driven by the shoulder
  angles (shoulder_joint.json); nothing on the rig is loose, and rigid armour does not wobble (01 s10).

## M7: footsteps -> presentation (scene/characters/player/footsteps.rs)

- Observer on `Footstep` (the cycles' event clips fire one per contact at the cycle phase rate): finds the bound
  Sentinel by its animation player, takes that foot's Ankle_Inv world position and the foot IK's ground height,
  spawns 6 shared unlit low-poly spheres (radius 0.05 m, x3 growth, 0.7 s, rising 0.3 m/s, spreading 0.6 m/s,
  NotShadowCaster), aged and despawned in Update. No particle crate (bevy_hanabi is still only planned in
  sdk/render/vfx.rs, P's file). Ground-kind hook `ground_kind`: terrain flatter than 35 deg = soil, steeper = rock,
  off-terrain = prop (dust colour today; sounds and the splat layer later). Audio stays stubbed.
- `Footstep` lost its `expect(dead_code)` (its payload is read now).

## M8 (started): slope-aware speed (traversal research s3.5)

- `controller.ron` `slope`: uphill speed x1 to 25 deg, linear to x0.6 at 38 deg, x0.4 scramble to max_slope 45; no
  sprint uphill above 30 deg; downhill unchanged. Ground normal = 3 x 3 TerrainQuery samples 1 m apart (the raw
  triangle normal flickers at cell seams).

## Resume after the session restart (build lock rule)

- Gates under the board build lock (CARGO_BUILD_JOBS=6, one cargo at a time): clippy default 0, clippy dev 0,
  test dev 576/577, test 568/569: one proptest case (saved in proptest-regressions/sdk/animation/rig/ik.txt) left the
  ankle 26.8 mm off: abduction -14.7, hip rotation 18.4, knee 97.5 deg, flexion start jittered -17 deg. The hip CCD
  stalls with strongly coupled hinges (more sweeps did not help: same 26.8 mm). Fix: after 4 CCD sweeps a damped
  least-squares polish of hip flexion + abduction (numeric Jacobian, 2 x 2 normal equations, clamped, <= 24 steps,
  stop at 0.1 mm).
- My dedupe answer to P posted; the committed glb is deduped by assets/Rig/scripts/dedupe_glb.py.
- Correction: a first damped least-squares polish after the CCD diverged on unreachable targets (the hip swung
  to its 20 deg limit, the leg 29 deg off the target), and a monotone polish could not leave the CCD's limit corner.
  Python prototype of the synthetic leg (scratch ikproto.py): the CCD drives abduction into -45 deg on the saved
  case; Levenberg-Marquardt ALONE on flexion + abduction (adaptive damping, only improving steps, clamped) reaches
  the saved case to 0.01 mm, 3000 random reachable cases worst 0.1 mm / 0 fails, unreachable targets 0.03 deg
  off the target direction. The hip now uses LM only; the ankle keeps its CCD.
- Gates on the commit state: cargo test --features dev 577 + architecture 56 passed; cargo test 569 + 56 passed;
  clippy default + dev re-run after the last lint fix (indexing in the LM column).
- author_cycles.py now clamps the swing knee at -2 deg (the committed clips still dip to -6 deg in swing; they get
  the fix with the next re-author / re-export, not worth a 163 MB LFS blob alone).

## Commits

- d3fe68e: M1-M7 + safety fix (combined; gates in the commit body).
- 19a28e0: merge of infra/integration (P's LOD / dithered fade, F's fixes). Conflicts CLAUDE.md, player/mod.rs; P's
  fade.rs test adapted to the new SentinelNodes. Gates: clippy default + dev clean; test dev 630 + 57; test 621 + 57.

## M8 traversal, step 1: step-up and mantles (04_traversal_and_climbing.md s2.2, s3.2, s4.1, s7.3)

- sdk/physics/traversal.rs: `TraversalProbe` (sphere sweeps with impact geometry, capsule overlap; ground-probe
  groups so the body never blocks its own probes), `find_ledge` (wall probe at 0.4 / 0.9 / 1.4 / 1.9 m, sphere
  r 0.2, reach 0.4 + 0.6 m; top probe r 0.15 coming down 0.3 m behind the face; top slope <= 35 deg; headroom
  sweep over the body at the top height; standing room for the standing capsule, else the crouched one), and
  `MantleMotion` driven in FixedUpdate (Prepare set): Tnua off, gravity off, the centre moves up first (55 % of
  the time) then in over the lip (smoothstep on each leg), then the controller takes over standing on the top.
- logic/player/traversal.rs: context jump: walking into 0.3-0.6 m steps up (0.25 s); Jump at 0.6-1.2 m mantles
  low (0.55 s), 1.2-2.2 m high (1.1 s, heavy); above 2.2 m a plain jump. `JumpLatch` keeps the held jump from
  firing when the mantle ends. Facts `MantleStarted { kind, height_m }`, `MantleFinished`. Runs before movement.
- Not yet: air mantle / ledge hang, vault, climb + stamina, slide, landing tiers by drop height, animation for
  the mantle (the body shows the air / land poses meanwhile).

## Doc 06 game-feel numbers (COORD decision 21:01)

- Shaping: start 22 m/s^2 (0 -> 4.0 in 0.18 s), run -> sprint 9 (0.28 s), braking 26 for every gait (stop from
  4 m/s in 0.15 s), turning 20 across. Supersedes the first 01-s12.4 values (2.5-3.6 / 3.0-5.5 / 6). The lean layer
  (M6) clamps the shown lean at 15 / 20 deg, which these accelerations reach (doc 06 s3 item 2).
- Coyote: Tnua coyote 0.15 -> 0.12 s, plus the distance cut `min(0.12, 0.45 m / speed)`: the controller now reports
  `CharacterMotion.unsupported_s` (time since Tnua's walk basis last stood on something) and gameplay sets
  `CharacterCommand.jump_blocked` past the cut (a buffered press survives it). Jump buffer 0.2 -> 0.12 s.
- Sticks: move dead zone 0.15, look 0.12 + x^2 response (approximates doc 06's S-curve; consts in
  sdk/input/bindings.rs, player settings for them still planned). Dead zones stay per axis (BEI binds X and Y
  separately), not radial.
- Move basis hold: after `CameraCutHappened` or while the brain blends / has a cut pending, the walk basis keeps
  the pre-cut yaw until the stick drops below 0.1 or turns more than 8 deg (`MoveBasis.hold`, logic/camera/facing.rs).
- Not done from doc 06: one shared discrete-input buffer (only jump exists), facing spring (turn rate 540 deg/s
  kept), pivot clip on reversals, 2-frame stick debounce for stop clips (no stop clips yet).

## review_phase3 (M items)

- R3-2 (high): the shaping started each frame from the body's velocity, which only changes on 60 Hz fixed steps,
  so above 60 fps the acceleration shrank by 60 / fps. Now it integrates its own last command
  (`shaping_base`): the real velocity is used only when it is more than `shaping.resync_mps` (1.0) away (wall,
  landing, push). Test `shaping_does_not_depend_on_the_frame_rate` simulates 30 / 60 / 144 / 240 fps frames over
  60 Hz body updates: all reach 4 m/s in 0.18 +- 0.04 s.
- R3-4: dust puffs DespawnOnExit(InGame) + age_puffs only while Playing (F's exact diff, identical lines).
- R3-5: tuning moved to RON: `shaping.free_heading_mps`, `shaping.resync_mps`, `slope.sample_spacing_m`
  (controller.ron); `gaze.aim_point_m` 30, `follow_aim_point_m` 10, `glance_point_m` 5 (character.ron); the
  gaze "moving" test now uses `locomotion.idle_to_walk_mps.1` (0.4) like the clips (was 0.5).
- Test fix: walking_jumping_and_landing expects ~3.5 m in the first second (22 m/s^2 start).

## Round 4: climbing, stamina, slides (lead 2026-12-10)

- Merged infra/integration (fast-forward to b81e876).
- Climb (doc 04 s2.2, s3.3, s4.2-4.4): surfaces tagged `SurfaceKind` (Rock / Ladder climbable, NoClimb never) from
  65 deg; untagged faces from 70 deg (lead's rule "tagged climbable or > 70 deg"; doc 04 said untagged = never:
  the lead's newer decision wins). Probe: 3 sphere sweeps at 0.6 / 1.2 / 1.8 m, two must hit, normals within 30 deg,
  overhangs to 15 deg. Grab: walk into it 0.25 s on the ground, at once in the air (falling < 8 m/s), stamina >= 20,
  0.4 s regrab lock after let-go / jump-off / exhaustion. On the wall the body moves kinematically like the mantle
  (Tnua off, gravity off), re-probing the wall each fixed step to keep a 0.15 m gap; blocked moves stay put.
  Exits: TopOut = `find_ledge` toward the wall while pushing up (or when the wall ends) -> a 1.2 s ClimbOver mantle;
  Ground (climbing down with walkable ground within 0.3 m); LetGo (Crouch); JumpOff (Jump: 3 m/s out, 60 % jump
  height, JumpLatch); Exhausted (0.5 s slip down, then fall); SurfaceLost. Not done: lunge, ledge hang / shimmy, wet
  rock penalty, Tnua radar gate, climb clips (the body shows the current pose; facing the wall).
- Stamina: pure `step_stamina`, exact for any frame length (the regen delay boundary is split inside a frame; test
  over 30 / 60 / 144 / 240 fps). Scramble drain (38-45 deg uphill) not done.
- Slides (s3.5): ground (ray from the body centre, 1.6 m) steeper than walk.max_slope_deg (45) for 0.1 s -> slide;
  < 40 deg or no ground for 0.15 s -> out. Velocity command 8 m/s downhill +-2 m/s steer (Tnua's slip does the
  rest), jumps blocked (the 60 % slide jump needs a scaled Tnua jump: planned), the fall height resets every frame of
  a slide (the run-out is no hard landing). Uses the physics normal, not the smoothed terrain normal (works on props;
  the timers absorb seam flicker).
