# 06 - Game feel and input response for the Sentinel

Research input for controller tuning (`assets/config/controller.ron`), input processing (`sdk/input`,
`logic/player/input.rs`), animation commitment (`logic/character/animation`) and impact feedback. It complements:

- `01_human_locomotion.md` section 12.4: *physically plausible* accelerations, decelerations and yaw rates. This file
  explains why the *control* layer should be faster than those and how to hide the difference.
- `02_human_vision_and_camera.md` section 3.2: camera shake amplitudes, FOV kick and the "reduce motion" switch. Not
  repeated here.
- `04_traversal_and_climbing.md` section 2.2: buffered inputs through traversal moves.
- `05_balance_reaction_and_hit_response.md`: hit reactions of the body.

Speeds in the brief: walk 1.5 / run 4.0 / sprint 6.5 m/s. The repo today (`controller.ron`, 2026-12-09) has walk 4.0,
sprint 7.5, crouch 1.6 m/s, acceleration 40 m/s^2, air 10 m/s^2, coyote 0.15 s, jump buffer 0.2 s, physics 60 Hz.

Tags: **[R]** = from a cited source, **[D]** = derived here, **[T]** = tuning proposal. Sources are inline URLs.

---

## 1. Input latency budget

### 1.1 What players notice and what hurts them

| Finding | Value | Source |
|---|---|---|
| Swink's thresholds for "real-time control" | ~50 ms feels instantaneous; above 100 ms noticeable but ignorable; ~200 ms sluggish; the response must land within one perceptual cycle (50-200 ms) | [R] https://gamedev.stackexchange.com/questions/203106/what-does-continuity-of-response-mean-in-the-book-game-feel ; https://lizengland.com/blog/review-game-feel-by-steve-swink/ |
| Latency tolerance by game type (75 % of unimpaired performance) | first-person avatar 100 ms; third-person avatar 500 ms; omnipresent 1000 ms | [R] Claypool & Claypool 2006, https://doi.org/10.1145/1167838.1167860 (thresholds via https://web.cs.wpi.edu/~claypool/papers/precision-deadline/final.pdf) |
| Third-person platformer, 150 ms added delay players did *not* notice | still lowered enjoyment and performance, most in hard sections; players partly adapt | [R] Jorg, Normoyle, Safonova 2012, https://doi.org/10.1145/2338676.2338683 |
| 500 ms delay in the same game | noticed after a few seconds | [R] same paper |
| Perceived delay in shooters | players notice ~150 ms (Dick et al., as reviewed) | [R] same paper's related work |
| CS:GO players, total latency below 125 ms | even small reductions gave clear accuracy and score gains | [R] https://dl.acm.org/doi/fullHtml/10.1145/3411764.3445245 |
| Delay and performance, chase-and-catch task, 40-440 ms | performance and QoE fall as delay rises; skill does not protect | [R] http://web.cs.wpi.edu/~claypool/papers/delay-action-qoe/paper-final.pdf |
| Local (non-network) delay | often exceeds the network delay studied in papers | [R] https://dl.acm.org/doi/10.1145/2713168.2713188 |

Claypool's 500 ms figure is a *performance* threshold for third-person games, not a feel target: Jorg et al. show a
third-person avatar game losing enjoyment at +150 ms even when nobody noticed the delay. The design target should be
set by feel, i.e. the first-person-like 100 ms band.

### 1.2 What real games measure (button to screen)

Digital Foundry: the fastest a 60 fps game typically responds is ~4 frames (**66 ms**); Halo shooting ~100 ms,
Mirror's Edge 133 ms, Resident Evil 5 100-150 ms as its frame rate dropped; consistency matters as much as the number
[R] (https://www.digitalfoundry.net/articles/digitalfoundry-vs-console-lag-round-two-article?page=3). Burnout Paradise
measured 66 ms at 60 fps and Need for Speed: Hot Pursuit 83 ms at 30 fps (50 ms on PC at 60 fps) by polling input once
per 60 Hz simulation step and submitting render work right after [R]
(https://www.digitalfoundry.net/articles/digitalfoundry-nfs-latency-blog-entry).

End-to-end latency = peripheral + PC (input sampling, simulation, render submission, driver, render queue, GPU) +
display [R] (https://developer.nvidia.com/blog/understanding-and-measuring-pc-latency/). Reflex's main lever is removing
the GPU render queue in GPU-bound scenes [R]
(https://developer.nvidia.com/blog/optimizing-system-latency-for-esports-with-nvidia-reflex-sdk/).

### 1.3 Where this game's latency comes from [D]

At 60 fps with 60 Hz `FixedUpdate` physics:

| Stage | This codebase | Added latency |
|---|---|---|
| Input read | BEI actions read in `Update` (`logic/player/input.rs`) | 0-16.7 ms (wait for frame) |
| Physics step | Tnua/Rapier in `FixedUpdate` at 60 Hz; intents written in `Update` are consumed at the next fixed step | 0-16.7 ms |
| Interpolation | player transform interpolated between the last two fixed states (`overstep_fraction`) | up to 1 step, ~16.7 ms |
| Pipelined rendering | Bevy renders frame N while simulating N+1 (`PipelinedRenderingPlugin`) [R] https://docs.rs/bevy/latest/bevy/render/pipelined_rendering/struct.PipelinedRenderingPlugin.html | +1 frame, 16.7 ms |
| GPU + present | GPU frame, vsync | 8-17 ms |
| Display | panel processing + scan-out | ~5-20 ms (monitor dependent) |
| **Total, movement start** | | **~65-100 ms** |

So the Sentinel's *movement* sits near the Halo-class 100 ms unless care is taken. The **camera** path skips the
fixed step and interpolation (camera sets run in `Update`, CLAUDE.md "Camera"), so look input can be ~35 ms faster.
Doc 02 notes local latency hurts aiming from ~41 ms upward.

### For this game

1. Budget (60 fps, vsync on, mid-range monitor): **camera look <= 60 ms, movement start / jump <= 85 ms** button to
   photon [T]. At 30 fps, double the frame-bound terms; treat 30 fps as a fallback, not a target.
2. Keep camera look entirely in `Update` on the current frame's input (already the case); never route look through
   `FixedUpdate` or through a smoothing spring with a half-life > 30 ms when the stick/mouse is moving (springs are
   fine for *auto* motion).
3. Give a **same-frame visual acknowledgement** for discrete actions whose physics starts a step later: e.g. the jump
   anticipation pose / dust / audio fire in `Update` on the press, while Tnua's impulse lands on the next fixed step.
   Players judge responsiveness by the first visible change.
4. Measure, do not guess: a dev-only latency marker (flash a small white quad the frame an action is first rendered)
   plus a high-speed phone camera reproduces the Digital Foundry method; log the frame index from input to present.
5. Keep latency *constant*: a frame-rate dip that raises latency hurts more than a steady higher value (DF on RE5).
   Prefer a stable 60 over an unstable 90+.

---

## 2. Forgiveness windows: coyote time, jump buffering, input buffers

### 2.1 Sources

Celeste lists coyote time, jump buffering, half gravity near the jump peak while jump is held, corner correction,
momentum storage and wide wall-jump windows as its game-feel tricks [R]
(https://maddymakesgames.com/articles/celeste_and_forgiveness/). Its source sets `JumpGraceTime = 0.1f` (100 ms, ~5
usable frames at 60 Hz) [R] (https://feelframes.dev/g/celeste-coyote-time). Kyle Pittman's GDC talk derives jump
constants from a designed apex height h and time to apex t_h: v0 = 2h/t_h and g = -2h/t_h^2 (and the full table of
v0/g/apex/time relations), so designers tune height and time instead of raw gravity [R]
(http://www.mathforgameprogrammers.com/gdc2016/GDC2016_Pittman_Kyle_BuildingABetterJump.pdf ;
https://piratehearts.com/blog/2026/08/jump-metrics-math/).

Fighting games make buffering explicit: everything is counted in 1/60 s frames, moves have startup/active/recovery,
and inputs entered during one action can be held to fire when it ends [R]
(https://wiki.supercombo.gg/w/Street_Fighter_6/Game_Data ; https://dood.gg/en/street-fighter-6/prep/).

### 2.2 Why windows of ~0.1-0.2 s

A press that arrives a little early or late is within normal human timing spread: simple reaction times vary by tens
of milliseconds between trials and people (doc 05 section 3), and the game itself adds 65-100 ms of latency (1.3). A
buffer of ~0.1-0.15 s covers that spread; much longer buffers start executing presses the player no longer intends
(e.g. a jump pressed during a mantle, released, then firing on landing) [D].

### 2.3 Distance-aware coyote time [D]

Coyote time is a *time*, but the player perceives *distance* past the edge. At the repo's 0.15 s:
walk 1.5 m/s -> 0.23 m; run 4.0 -> 0.6 m; sprint 6.5 -> 0.98 m; 7.5 -> 1.13 m. A 1 m "ghost ledge" at sprint looks like
the robot jumped off air. Capping the distance keeps it invisible.

### For this game

1. Coyote time: `min(0.12 s, 0.45 m / horizontal_speed)` [T] (0.12 s at walk, 0.11 s at run 4.0 m/s, 0.07 s at
   sprint 6.5 m/s). Keep
   Tnua's coyote for the physics, and gate it with the distance cap in `logic/player/movement.rs`.
2. Jump buffer: reduce 0.2 s -> **0.12 s** [T]; keep 0.2 s only for buffers that cross a locked animation (mantle exit,
   landing recovery, doc 04).
3. One generic input buffer for all discrete actions (jump, dodge, interact, attack later): the most recent press is
   kept for `buffer_s` and consumed at the first frame the state machine allows it; a newer press replaces an older
   one; releasing a *hold* action clears it.
4. Use Pittman's formulas in `ControllerTuning` validation: store apex height and time to apex, derive v0 and gravity,
   and assert the measured apex in the controller tests (they already measure jump apex; Tnua's snappy-jump extras
   overshoot by 17 %, `controller.ron` comment).
5. Consider Celeste's half-gravity apex only if jumps feel too short in the air; for a heavy robot a slightly *heavier*
   fall (the existing `fall_extra_gravity_mps2`) fits the character better.

---

## 3. Acceleration, deceleration and turning

### 3.1 Feel vs physics

Doc 01 derives human-like values: walk acceleration 2.5 m/s^2, run 3.6, run -> sprint 2.0; deceleration 3.0 / 5.5 /
5.0 m/s^2; yaw rate 229 / 86 / 46 deg/s at walk / run / sprint. A controller tuned to those numbers takes 1.1 s to
reach run speed: on a stick, that is felt as ~1 s of lag. Games split the two problems: the *control* layer responds
fast, the *animation* layer shows weight (lean, stride change, plant, follow-through). Rosen's Overgrowth talk frames
it as mapping input onto the centre of mass with a simple, responsive model and layering detailed procedural motion
on top, as a vehicle's chassis responds instantly while its suspension and antenna show the physics [R]
(https://www.youtube.com/watch?v=LNidsMesxSE). Cooper's rule: the feel of the player character takes precedence over
the aesthetics of its animations; anticipation is kept short for player actions [R]
(https://www.gameanim.com/2005/06/11/player-control-fast-vs-slow/).

### 3.2 Reference points

| Source | Acceleration | Braking | Notes |
|---|---|---|---|
| Unreal `CharacterMovementComponent` defaults | MaxAcceleration 2048 cm/s^2 (20.5 m/s^2) | BrakingDecelerationWalking 2048 cm/s^2, GroundFriction 8 | MaxWalkSpeed 600 cm/s -> 0 to 6 m/s in ~0.29 s [R] https://dawnarc.com/2016/06/ue4charactermovecomponent%E4%B8%AD%E5%90%84%E4%B8%AA%E5%B1%9E%E6%80%A7%E7%9A%84%E6%84%8F%E4%B9%89%E5%8F%8A%E9%BB%98%E8%AE%A4%E5%80%BC/ ; https://adventuresincausality.com/unreal/unreal-character-movement/parameter-effects/ |
| This repo | 40 m/s^2 | (same) | 0 -> 4.0 m/s in 0.10 s; 0 -> 7.5 in 0.19 s [D] |
| Doc 01 (human) | 2.5-3.6 m/s^2 | 3.0-5.5 m/s^2 | 0 -> 4.0 m/s in 1.1 s |

40 m/s^2 is very snappy for a "heavy" robot: stop from 4 m/s in 0.1 s and 0.2 m. The UE default (~20 m/s^2) is a
common middle ground for third-person humans.

### 3.3 Turning

Doc 01's yaw rates come from a 6 m/s^2 lateral acceleration limit. For control, two different "turn rates" matter:

1. **Velocity direction**: how fast the movement vector rotates toward the stick. Limited by lateral acceleration
   (yaw rate = a_lat / v). With a_lat = 20 m/s^2 [T]: 760 deg/s at 1.5 m/s, 286 deg/s at 4.0, 176 deg/s at 6.5 [D].
2. **Facing**: how fast the body's yaw follows the velocity (`logic/camera/facing.rs`). Facing can lag velocity by a
   few frames without hurting control, which hides snapping.

Reversals (> 135 deg stick change at speed) should not rotate the velocity through 180 deg: brake along the old
direction and accelerate along the new one, with a pivot/plant animation (doc 01 section 5.3).

### For this game

1. Control accelerations [T]: start to run **22 m/s^2** (0 -> 4.0 in 0.18 s), run -> sprint **9 m/s^2** (4.0 -> 6.5 in
   0.28 s, sprint should feel like a gear change), braking **26 m/s^2** (stop from 4 m/s in 0.15 s / 0.31 m), air
   10 m/s^2 (keep). Expose them as separate fields; `controller.ron` has one `acceleration_mps2` today.
2. Show weight in animation, not latency: lean = 0.7 atan(a/g) (doc 01 12.3) will show ~45 deg at 22 m/s^2, so clamp
   the *shown* lean at 15 deg pitch / 20 deg roll as doc 01 recommends, and add a 1-step plant on stops (> 3 m/s).
3. Lateral acceleration limit 20 m/s^2 for velocity turning [T]; facing follows velocity with a critically damped
   spring, half-life 0.06 s exploring, 0.03 s aiming [T].
4. Reversal rule: stick change > 135 deg at > 2.5 m/s -> brake + re-accelerate with a pivot clip (0.25-0.35 s total)
   [T]; at lower speeds just rotate.
5. Stick start: map stick magnitude to target speed with the walk band 0.2-0.6 -> 1.5 m/s and the run band 0.6-1.0 ->
   4.0 m/s [T], so analog players can walk; keyboard gets run with a walk modifier.

---

## 4. Stick processing and camera-relative movement

### 4.1 Dead zones and response curves

Per-axis ("axial") dead zones snap diagonal sweeps to the cardinal axes; a **scaled radial** dead zone (zero inside
radius r, then rescale (|s| - r)/(1 - r) along the stick direction) keeps the full output range and smooth sweeps;
typical r is 0.1-0.2, Sutphin's examples use 0.25 [R]
(https://joshsutphin.com/blog/doing-thumbstick-dead-zones-right.html). Nesky (Journey) recommends an S-curve for camera
stick sensitivity so mid deflection is fine-grained and full deflection is fast [R]
(https://matellion.blogspot.com/2016/09/50-common-game-camera-mistakes-and-how.html ; talk:
https://www.gdcvault.com/play/1020460/50-Camera).

### 4.2 Transient stick states

A player reversing the stick either swings it through the centre (magnitude briefly ~0, which can trigger a "stop"
animation that then blocks the restart) or around the rim (passing 90 deg, which can trigger a "turn 90" clip by
mistake). Respond to analog changes once they have stabilised [R]
(https://www.gameanim.com/2016/09/30/common-mistakes-game-animation/).

### 4.3 Camera-relative pitfalls

| Pitfall | Fix | Source |
|---|---|---|
| Camera cut or fast camera swing changes what "forward" means while the stick is held: the character veers | Keep the previous camera basis while the stick stays held; switch when magnitude < 0.1 or the stick angle changes > 5 deg | [R] https://mail.adventurecreator.org/forum/discussion/4109/character-instantly-changes-direction-when-camera-switches ; https://forums.unrealengine.com/t/retain-player-movement-on-camera-switch/382658 |
| Pitch leaks into the basis (looking down shortens forward input) | Basis from camera **yaw** only (flatten forward, renormalise) | standard; same threads |
| Auto-recenter/auto-follow turns the camera, which turns the input basis, which turns the character, which moves the follow target: slow spirals | Auto camera motion must not feed back into the basis faster than the player can perceive; freeze basis during auto motion while the stick is held | [R] Nesky camera mistakes, above |
| Camera bob/jump follow distorting the basis | Camera ignores jump height for its pivot; never use the shaken/bobbed camera transform for the basis | [R] Nesky mistakes #44-45 (summary above) |
| Basis from the camera's *target* (wanted) rotation instead of the *rendered* one | Use the rendered camera yaw of the current frame, the thing the player sees | [D] |

### For this game

1. Movement stick: scaled radial dead zone 0.15 [T]; camera stick: radial dead zone 0.12 + S-curve (output =
   x^2.0 below 0.8 deflection blended to linear at 1.0) [T]; both values in the settings section so players can change
   them (XAG 107, section 7).
2. Debounce: a stop or 90/180 turn clip may start only if the stick state persists for 2 frames at 60 Hz (33 ms) [T];
   passing through the centre for 1 frame is not a stop.
3. `MoveBasis` (already in `logic/camera/facing.rs`): add a "basis hold" rule: after a `CameraCutRequested`, a travel
   cut, or while the brain blends between virtual cameras, keep the previous yaw until the stick magnitude drops below
   0.1 or its angle changes by more than 8 deg [T].
4. Basis = yaw of the rendered camera, flattened; never include shake, impulses, bob or the dev free camera's roll.
5. Aim mode strafes (already): keep the basis = aim yaw, and make the aim camera's own yaw smoothing <= 30 ms so the
   strafe direction never lags the crosshair.

---

## 5. Animation commitment and cancel windows

### 5.1 Principles

Cooper splits player actions into anticipation (lead-up), apex (the frame or window where the action achieves its
purpose) and recoil (return to a neutral pose); anticipation is short for the player character so as not to delay too
long after the input, longer for enemies so the player can react [R]
(https://www.gameanim.com/2005/06/11/player-control-fast-vs-slow/). His "five fundamentals" put feel (response time
between input and response) first and use inertia and momentum as part of feel [R]
(https://www.taylorfrancis.com/chapters/mono/10.1201/9781003147893-4/five-fundamentals-game-animation-jonathan-cooper).
Fighting-game frame data is the formal version: startup, active, recovery, cancel windows [R]
(https://dustloop.com/w/Using_Frame_Data).

### 5.2 A cancel-window schema [T]

Each committed action (landing recovery, mantle, vault, attack, stagger, get-up) carries normalized windows:

| Window | Meaning | Default |
|---|---|---|
| `lock` | nothing cancels | anticipation + apex |
| `cancel_by_dodge` | dodge/jump may cancel | from apex + 0.05 s |
| `cancel_by_move` | stick input blends to locomotion | last 40 % of recoil |
| `buffer_from` | presses are buffered (not dropped) | from action start |

Rules: buffered presses fire on the first frame their window opens; movement-cancel uses inertialization (doc 05,
6.1) so the cut is invisible; recoil exists for readability and is cancellable, anticipation is not.

### For this game

1. Player anticipation <= 0.1 s (6 frames) for movement-class actions (jump, dodge, vault start) and <= 0.2 s for
   heavy actions (heavy attack, interact with machinery), with a same-frame visual change in both cases (1.3 item 3)
   [T].
2. Store windows as data on each clip/action (RON next to the clip list), not as code; test that every action has
   `cancel_by_move` before its end and that `lock` never exceeds 0.35 s for traversal moves [T].
3. Landing recovery tiers (doc 01 7.2): light landing fully cancellable at once; medium: move-cancel after 0.1 s;
   heavy: 0.25 s lock; the "hard" tier keeps its full lock (a deliberate penalty).

---

## 6. Hit-stop, screen shake and "juice"

### 6.1 Hit-stop

| Study | Finding |
|---|---|
| Fukuda, Inoue, Tetsutani (IEICE 2023), 3D action game, enemy blown off screen | optimum hit-stop **~0.1-0.2 s**; optimum slow-motion slightly longer, **~0.2-0.4 s** [R] https://www.ieice.org/publications/ken/summary.php?contribution_id=123836&expandable=1&ken_id=CQ&lang=jp&presen_date=2023-03-15&schedule_id=7860&society_cd=CS&year=2023 |
| Sugiyama, Inoue (DiGRA Japan 2026) | in the 0.1-0.2 s range, shake combined with hit-stop or slow-motion was rated above any single effect (additive); at 0.4 s the benefit vanished [R] https://www.jstage.jst.go.jp/article/digrajprocsummer/2026/0/2026_11/_pdf/-char/en |
| Seki, Ishikawa (CHI EA 2026), 2D action, players tuned 8 parameters | charge attacks wanted 1.7x stronger feedback; individual preferences spanned 6x; random settings were judged excessive 45 % of the time, so comfortable values sit low [R] https://doi.org/10.1145/3772363.3798911 |
| Ban, Ujitoko (IEEE WHC 2021), VR | hit-stop conveys impact even without vibration, but long hit-stop lowers the sense of agency (body vs avatar mismatch) [R] https://doi.org/10.1109/whc49131.2021.9517129 |
| Tomizawa, Ishikawa (2024) | a pleasant/unpleasant boundary exists for hit-stop length; scaling it with gaze dwell improved ratings [R] https://www.scitepress.org/Papers/2024/124614/124614.pdf |

### 6.2 Juice in general

In a 3,018-player study of the same action RPG at four juice levels, **both None and Extreme** juice lowered play
time, player experience, intrinsic motivation and performance compared with Medium and High [R]
(https://doi.org/10.1016/j.entcom.2020.100359). Screen shake is a known simulation-sickness trigger and needs an
option to tone it down [R] (Nesky, https://matellion.blogspot.com/2016/09/50-common-game-camera-mistakes-and-how.html).
Shake shapes and caps for this camera are already fixed in doc 02 section 3.2 (rotational, trauma^2, 10-18 Hz, <= 2.5
deg).

### For this game

1. Hit-stop on *dealing* hits: light 0.05-0.07 s, heavy 0.1-0.14 s, charged/finisher 0.16-0.2 s [T] (inside the
   0.1-0.2 s optimum; charged ~1.7x light per Seki & Ishikawa). Never > 0.25 s.
2. Hit-stop on *taking* hits: <= 0.06 s and only for stagger-class hits (agency loss per Ban & Ujitoko) [T].
3. Hit-stop freezes the two bodies involved (animation time scale 0.0-0.05), never the camera's player-driven look and
   never input sampling; inputs pressed during hit-stop go to the buffer (section 2).
4. Pair heavy hit-stop with a short rotational shake (doc 02 values) and rumble; keep the combined duration <= 0.2 s
   (Sugiyama & Inoue: benefit gone by 0.4 s).
5. One "impact intensity" slider (0-150 %, default 100 %) scaling hit-stop length, shake, rumble and flashes together,
   plus separate toggles (section 7). Default toward the low end of every range (Seki & Ishikawa: comfort sits low).

---

## 7. Accessibility

| Guideline | Requirement | Source |
|---|---|---|
| XAG 107 (input) | Every analog-only task also doable with digital inputs; avoid demands such as mashing or long holds, or offer alternatives | [R] https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/107 |
| XAG 121 (documentation) | Document features such as toggle aim and "reduce button hold time" | [R] https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/121 |
| XAG 117 (visual distractions and motion) | Settings to reduce or turn off shake, blur and full-screen effects (detailed in doc 02) | [R] https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/117 |
| WCAG 2.3.1 | No more than three flashes in any one-second period (above thresholds) | [R] https://www.w3.org/WAI/WCAG21/Understanding/three-flashes-or-below-threshold.html |
| WCAG 2.3.3 | Motion animation triggered by interaction can be disabled unless essential | [R] https://www.w3.org/WAI/WCAG21/Understanding/animation-from-interactions.html |
| Game Accessibility Guidelines | Broad checklist (motor, vision, cognitive) | [R] https://gameaccessibilityguidelines.com/ |

### For this game

1. Hold vs toggle for sprint, crouch and aim (settings section `accessibility`, already registered in
   `sdk/settings/sections.rs`).
2. "Timing assist" multiplier (1.0 / 1.5 / 2.0) applied to coyote time, jump buffer, all action buffers and parry-like
   windows; it never changes enemy telegraphs (those are design).
3. "Reduce motion" (doc 02) also sets hit-stop to 0, slow-motion to 0 and impact flashes to 0; keep the hit-reaction
   *animation* (it carries gameplay information, doc 05).
4. Flash limiter: impact flashes and visor pulses at most 3 per second, and full-screen flashes off when reduce
   motion is on (WCAG 2.3.1).
5. Dead zones, camera sensitivity curve and invert axes exposed per device (BEI rebinding already exists; add the
   numeric curves as settings fields with `set_field` validation).

---

## 8. Tuning summary (proposed `controller.ron` / settings changes)

| Field | Now | Proposed [T] | Section |
|---|---|---|---|
| `walk.acceleration_mps2` | 40 | split: start 22, sprint-up 9, brake 26 | 3 |
| lateral accel limit | - | 20 m/s^2 | 3.3 |
| `walk.coyote_time_s` | 0.15 | 0.12, capped at 0.45 m of travel | 2.3 |
| `jump.input_buffer_s` | 0.2 | 0.12 (0.2 only across locked moves) | 2 |
| movement dead zone | - | radial scaled 0.15 | 4 |
| camera stick | - | radial 0.12 + S-curve | 4 |
| basis hold after cuts | - | until |stick| < 0.1 or angle change > 8 deg | 4.3 |
| hit-stop dealt / taken | - | 0.05-0.2 s / <= 0.06 s | 6 |
| latency budget | unmeasured | look <= 60 ms, move <= 85 ms | 1 |

---

## References (inline above)

1. Swink, Game Feel (summaries): https://lizengland.com/blog/review-game-feel-by-steve-swink/ ; https://gamedev.stackexchange.com/questions/203106/what-does-continuity-of-response-mean-in-the-book-game-feel
2. Claypool & Claypool (2006). Latency and player actions in online games. https://doi.org/10.1145/1167838.1167860 ; https://web.cs.wpi.edu/~claypool/papers/precision-deadline/final.pdf
3. Jorg, Normoyle, Safonova (2012). How responsiveness affects players' perception in digital games. https://doi.org/10.1145/2338676.2338683
4. Liu et al. (2021). Lower is better? CHI. https://dl.acm.org/doi/fullHtml/10.1145/3411764.3445245
5. Eg, Raaen, Claypool (2018). Playing with delay. http://web.cs.wpi.edu/~claypool/papers/delay-action-qoe/paper-final.pdf
6. Raaen, Petlund (2015). How much delay is there really in current games? https://dl.acm.org/doi/10.1145/2713168.2713188
7. Digital Foundry: console lag round two; Hot Pursuit latency. https://www.digitalfoundry.net/articles/digitalfoundry-vs-console-lag-round-two-article?page=3 ; https://www.digitalfoundry.net/articles/digitalfoundry-nfs-latency-blog-entry
8. NVIDIA: PC latency; Reflex SDK. https://developer.nvidia.com/blog/understanding-and-measuring-pc-latency/ ; https://developer.nvidia.com/blog/optimizing-system-latency-for-esports-with-nvidia-reflex-sdk/
9. Bevy PipelinedRenderingPlugin. https://docs.rs/bevy/latest/bevy/render/pipelined_rendering/struct.PipelinedRenderingPlugin.html
10. Thorson. Celeste & Forgiveness. https://maddymakesgames.com/articles/celeste_and_forgiveness/ ; constant: https://feelframes.dev/g/celeste-coyote-time
11. Pittman (2016). Building a better jump. http://www.mathforgameprogrammers.com/gdc2016/GDC2016_Pittman_Kyle_BuildingABetterJump.pdf ; https://piratehearts.com/blog/2026/08/jump-metrics-math/
12. SF6 frame data and buffering. https://wiki.supercombo.gg/w/Street_Fighter_6/Game_Data ; https://dood.gg/en/street-fighter-6/prep/ ; https://dustloop.com/w/Using_Frame_Data
13. Rosen. An indie approach to procedural animation (GDC). https://www.youtube.com/watch?v=LNidsMesxSE
14. Cooper. Fast vs slow; five fundamentals; common mistakes. https://www.gameanim.com/2005/06/11/player-control-fast-vs-slow/ ; https://www.taylorfrancis.com/chapters/mono/10.1201/9781003147893-4/five-fundamentals-game-animation-jonathan-cooper ; https://www.gameanim.com/2016/09/30/common-mistakes-game-animation/
15. Unreal CharacterMovement defaults and effects. https://dawnarc.com/2016/06/ue4charactermovecomponent%E4%B8%AD%E5%90%84%E4%B8%AA%E5%B1%9E%E6%80%A7%E7%9A%84%E6%84%8F%E4%B9%89%E5%8F%8A%E9%BB%98%E8%AE%A4%E5%80%BC/ ; https://adventuresincausality.com/unreal/unreal-character-movement/parameter-effects/
16. Sutphin. Doing thumbstick dead zones right. https://joshsutphin.com/blog/doing-thumbstick-dead-zones-right.html
17. Nesky (2014). 50 camera mistakes (GDC). https://www.gdcvault.com/play/1020460/50-Camera ; notes: https://matellion.blogspot.com/2016/09/50-common-game-camera-mistakes-and-how.html
18. Camera-cut basis hold: https://mail.adventurecreator.org/forum/discussion/4109/character-instantly-changes-direction-when-camera-switches ; https://forums.unrealengine.com/t/retain-player-movement-on-camera-switch/382658
19. Hit-stop studies: IEICE 2023 (link above); DiGRA Japan 2026 https://www.jstage.jst.go.jp/article/digrajprocsummer/2026/0/2026_11/_pdf/-char/en ; Seki & Ishikawa https://doi.org/10.1145/3772363.3798911 ; Ban & Ujitoko https://doi.org/10.1109/whc49131.2021.9517129 ; Tomizawa & Ishikawa https://www.scitepress.org/Papers/2024/124614/124614.pdf
20. Kao (2020). The effects of juiciness in an action RPG. https://doi.org/10.1016/j.entcom.2020.100359
21. Xbox Accessibility Guidelines 107 / 117 / 121; WCAG 2.3.1 / 2.3.3; Game Accessibility Guidelines (links in section 7).
