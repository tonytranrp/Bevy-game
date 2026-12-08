# Game camera (plan; Phase 0 + Phase 1 implemented 2026-12-04, Phase 2-3 open)

The camera system for the game: a **third-person only** camera with contextual close-ups, built as a set of
virtual cameras that a "brain" picks and blends between. Planned 2026-12-04 from the user's answers. Nothing here is
built yet. Every file, component, message and config entry listed below is created up front as a real, tested piece
(logic verified by tests even where no game feature uses it yet), then filled with behaviour phase by phase.

## 1. Decisions (from the user, 2026-12-04)

| Topic | Decision |
|---|---|
| Perspective | Third person only. No first-person or other views for players. |
| Special moments | Camera changes during actions such as picking up or looking closer: smooth push-in, authored close-up shots per interaction, an inspect mode (rotate the held object), and scripted cutscene shots for big events (dam repair, powering a site). |
| Distance | Player zoom range (about 1.8 m to 6 m, default about 3.5 m). |
| Facing | Mixed: free orbit while exploring (the Sentinel turns toward where it walks); strafe facing the camera while aiming or interacting. |
| Input at start | Mouse + keyboard. Gamepad later (the design keeps a slot for it). |
| Obstruction | Pull the camera in for walls and terrain; fade small props (trees, poles, crates) instead. |
| Effects | Subtle by default: light landing/impact shake, small FOV widening when sprinting, no head-bob. All can be turned off. |
| Parkour / climbing | Auto-assist: widen and gently swing to show the wall and the next hold or landing; the player can override at any time. |
| Targeting | Soft framing of interactables (energy sites, resource nodes, NPCs): frame both the Sentinel and the target, never a hard lock. |
| Teleports / region travel | Fade + instant cut + short settle. |
| Rendering | HDR, depth prepass, occlusion culling, TAA by default; Low / Medium / High / Ultra presets (Low uses SMAA or FXAA). |
| Aim | An Aim mode for the planned chemistry abilities: shoulder aim, crosshair, narrower FOV, strafe facing. |
| Camera very close | Dither-fade the Sentinel below about 0.6 m so the inside of the armour never shows. |
| FOV | 60° vertical default (about 90° horizontal at 16:9); player range 50°–75°. |
| Photo mode | Later; the design must make it easy to add. |
| Tuning while developing | RON file with live reload, an in-game dev panel (egui, dev feature) with "save to RON", and a gizmo overlay. |
| Player settings | Look feel, view, comfort, graphics profile (section 9). |
| Old first-person rig | Replace and delete (world camera + arm view-model camera + its render layer) once the new camera works. |
| Front-end camera | Merge later as a cinematic virtual camera; it stays separate until the game camera works. |
| Physics | Wire the Rapier plugin in Phase 1 (only what the camera needs: shape casts against terrain and static colliders). |
| Testing | Unit + property tests, headless app tests, replay golden tests, screenshot spots. |
| World reactions | Zone camera presets (via `region.ron`), tight interiors, weather on the lens, wind sway. |
| Crates | Check crates.io for Bevy 0.20 camera crates before coding; use one only if it fits the virtual-camera / brain model, otherwise build on Bevy's built-ins. |
| Approach | Plan everything first; create every file, type and event as a stub whose logic is tested and verified, even before a feature uses it. |

## 2. What exists today (2026-12-04)

- `src/sdk/camera/rigs/first_person.rs`: `world_camera(fov)` + `view_model_camera(fov)` (arm on its own render layer,
  `sdk/camera/layers.rs`). Spawned on `PlayerHead` in `scene/characters/player/spawn.rs`.
- `src/logic/player/`: `LookIntent` (mouse pixels), `LookSettings` (sensitivity, invert, pitch limit), `FovSettings`
  (zoom steps), `PlayerView` (feet, eye, forward, aim, yaw, pitch), `apply_look` (yaw on the body, pitch on the head).
- Input actions `Look` and `Zoom` (`sdk/input/actions.rs`).
- Front-end camera: `scene/world/frontend/camera.rs` (HDR, Bloom, DepthOfField, poses from `assets/config/frontend.ron`).
- Sky: `SkyCamera` (`sdk/sky`) adds the atmosphere, exposure and fog to a camera; terrain LOD follows any `Camera3d`.
- Rendering defaults in the game: plain `Camera3d`, Bevy's default MSAA, no HDR / prepass / occlusion culling / TAA.
- `sdk/physics` is a stub: the Rapier plugin is not added anywhere.

## 3. Architecture

**The camera is a pure function of its inputs.** Each frame:

```
inputs ──> brain picks the active virtual camera(s) ──> mode solve (pure) ──> modifiers (ordered)
       ──> blend between cameras ──> apply to the real Camera3d (Transform, Projection, post settings)
```

- **Virtual cameras** are entities (`VirtualCamera`): a mode, its parameters, a priority, an optional follow/look target,
  blend-in rules. Many can exist at once (player third-person, aim, an interaction close-up, a zone camera, a cutscene).
- **The brain** (`CameraBrain`, one per real camera) shows the highest-priority active virtual camera and blends when
  that changes (duration + easing curve from config), or cuts (teleports, region travel, `CameraCutRequested`).
- **Modes** compute a wanted pose (`CameraPose`: position, rotation, vertical FOV, focus distance, roll) from
  `RigInput` (target transform, look input, zoom, movement state, time). Pure functions: no ECS access.
- **Modifiers** run in a fixed order on the pose (smoothing, framing, collision, obstruction, terrain clamp, effects).
- **Only the last stage touches Bevy components.** Everything before it is plain data, which is what makes it testable.

System sets (in `Update`, inside `GameSet::Presentation`, after the player has moved):
`CameraSet::Input -> Targets -> Solve -> Modify -> Collide -> Blend -> Apply -> Effects` (chained).
Camera systems run only while `GameState::Playing`, except `Apply` (keeps the last pose while paused) and cinematics.

## 4. Modes

| Mode | What it does | Phase |
|---|---|---|
| `ThirdPersonOrbit` | Default. Orbit around a pivot above the Sentinel's shoulders; yaw/pitch from look input; zoom distance 1.8–6 m; shoulder offset (left / right / centre); pitch limits; auto-recenter behind the movement direction after idle time (configurable, can be off). | 1 |
| `Aim` | Closer shoulder view (≈ 1.4 m), narrower FOV, crosshair anchor, strafe facing; used by future chemistry abilities. Stub with tested maths now. | 1 (stub) / later |
| `Interaction` | Smooth push-in toward the hands/object over 0.3–0.5 s, keeps limited look control, blends back. Parameters per interaction kind. | 2 |
| `AuthoredShot` | A hand-placed camera (position, look-at, FOV, depth of field) that plays with an animation. Data in RON or a glTF empty. | 2 |
| `Inspect` | Object held in front of the camera, player rotates it with the mouse, depth of field on the object. | 2 |
| `Cinematic` | Keyframe / spline track (reuses the `sdk/animation` timeline used by the front end); used for big events and, later, the front end. | 3 |
| `Traversal` | Parkour/climb assist: widens, swings toward the wall and the next hold/landing; any look input overrides for a configurable time. | 2 |
| `Framing` | Soft framing of an interactable: shifts the pivot and distance so both the Sentinel and the target are on screen. | 2 |
| `Fixed` | Fixed spots (replaces `SENTINEL_INSPECTION_SPOT`; used by screenshot tests). | 1 |
| `DevFree` | Free-fly debug camera (dev feature; Bevy's `bevy_camera_controller` feature, free camera controller). | 1 |
| `Photo` | Later: free camera with limits, FOV, depth of field, time of day, hide UI, pose the Sentinel. The mode slot and settings shape exist from Phase 1. | later |

## 5. Modifiers (in this order)

1. **Follow smoothing**: critically damped springs on position, yaw/pitch and distance (separate half-lives); dead zone.
2. **Look-ahead**: pivot leads slightly in the movement direction at speed.
3. **Soft framing**: when an interactable is in range (`CameraFramingTarget`), bias pivot/distance to frame both.
4. **Collision (Rapier)**: sphere cast from the pivot to the wanted position against terrain + static colliders
   (collision groups: `CAMERA_BLOCKER`); pull in fast, ease back out slowly; never closer than the near limit.
5. **Obstruction fade**: objects tagged `CameraFadeable` (trees, poles, small props) between camera and Sentinel fade
   (dither) instead of pulling the camera in.
6. **Terrain clamp**: never below `TerrainQuery::height_at` + margin (works even before colliders exist).
7. **Interiors**: inside a `CameraVolume` with an interior preset, shorter distance and lower pivot (blended).
8. **Effects** (all scaled by the comfort settings):
   - trauma-based shake (noise, decays; sources: landing, impacts, nearby machinery);
   - impulses (one-shot kicks);
   - FOV widening when sprinting (small);
   - wind sway (tiny, from `WindState`, off with reduce motion);
   - no head-bob by default (the slot exists, default 0).
9. **Self fade**: below 0.6 m from the Sentinel, the character's parts dither-fade.

## 6. Interactions, teleports, zones

- **Interactions**: a gameplay order `CameraInteractionRequested { kind, target }` picks the mode (`Interaction`,
  `AuthoredShot` or `Inspect`) from `camera.ron` (`interactions: { "pick_up": ..., "inspect": ..., "repair_valve": ... }`).
  `CameraInteractionFinished` blends back.
- **Big events**: `CinematicRequested { track }`; input is suspended for the shot; `CinematicFinished` returns control.
- **Teleports / region travel**: the world logic already reports `LocalTeleportCompleted` and region enter/leave. The
  camera logic answers with fade (UI overlay, `sdk/render` later) + `CameraCutRequested` at the destination + a short
  settle (spring reset). TAA history is reset on every cut (`TemporalAntiAliasing { reset: true }`).
- **Zone presets**: `region.ron` zones may name a camera preset (`camera_preset: "lab_interior"`); entering the zone
  blends to it. Presets live in `camera.ron`.
- **Weather on the lens**: rain drops / frost / heat haze as a post effect driven by `WeatherBlend` (Phase 3, in
  `sdk/render/post`).

## 7. Rendering profile

One function builds every game camera: `game_camera(profile: &RenderProfile) -> impl Bundle` in `sdk/camera/render.rs`.

| Preset | Anti-aliasing | Prepass / culling | Extras |
|---|---|---|---|
| Low | SMAA (or FXAA) | depth prepass | bloom off, fewer shadow cascades |
| Medium | TAA | depth prepass + `OcclusionCulling` | bloom |
| High (default) | TAA | depth prepass + motion vectors + `OcclusionCulling` | bloom, depth of field for shots |
| Ultra | TAA | same | contact shadows, higher shadow resolution |

- All presets: `Hdr`, tonemapping, `Exposure` (owned by the sky when `SkyCamera` is present), `Msaa::Off` whenever TAA
  is used (Bevy 0.20 requires it; `TemporalAntiAliasing` brings `DepthPrepass` + `MotionVectorPrepass` with it).
- Particle effects (bevy_hanabi) must write motion vectors or render after TAA, or they ghost: checked in Phase 1.
- Profiles are data in `camera.ron`; the graphics setting picks one.

## 8. Files (all created in Phase 1; stubs have tested logic)

**`src/sdk/camera/`** (data, pure maths, Bevy glue; no game rules)
- `mod.rs`: `CameraPlugin`, system sets.
- `pose.rs`: `CameraPose`, pose blending (position lerp, rotation slerp, FOV), easing curves.
- `brain.rs`: `CameraBrain`, `VirtualCamera`, priorities, blend state, cut handling.
- `input.rs`: `RigInput` (look delta, zoom, target transform, movement state, dt) collected each frame.
- `modes/{mod, orbit, aim, interaction, authored, inspect, cinematic, traversal, framing, fixed, dev_free, photo}.rs`:
  one pure `solve` per mode (photo = slot only).
- `modifiers/{mod, smoothing, look_ahead, framing, collision, obstruction, terrain, volume, shake, fov_kick, wind, self_fade}.rs`.
- `render.rs`: `RenderProfile`, `game_camera()`, profile switching.
- `config.rs` + `validate.rs`: `CameraTuning` (embedded `assets/config/camera.ron`, validated, `DataError<CameraTuning>` +
  fallback, live reload in dev).
- `layers.rs`: kept for render layers; the view-model layer is removed with the old rig.
- `rigs/first_person.rs`: deleted at the end of Phase 1.

**`src/sdk/physics/`**: Rapier plugin wiring (Phase 1, minimal): `RapierPhysicsPlugin`, collision groups incl.
`CAMERA_BLOCKER`, a `ShapeCast` helper for the camera. Terrain already builds a Rapier heightfield.

**`src/events/messages/camera.rs`** (registered with `register_messages!`):
- Orders (exactly one handler each): `CameraModeRequested`, `CameraCutRequested`, `CameraShakeRequested`,
  `CameraImpulseRequested`, `CameraInteractionRequested`, `CinematicRequested`, `CameraPresetRequested`,
  `CameraProfileRequested`, `PhotoModeRequested` (stub; refused with `CameraRequestRefused` until photo mode exists).
- Facts: `CameraModeChanged`, `CameraCutHappened`, `CameraBlendFinished`, `CameraInteractionFinished`,
  `CinematicFinished`, `CameraObstructed`, `CameraRequestRefused { reason }`.
- Per-frame values (look delta, pivot, distance) are components, never messages.

**`src/logic/camera/`** (game rules)
- `mode_rules.rs`: movement state → mode (explore, aim, traversal); interaction → mode; pause freezes.
- `framing.rs`: picks the nearest interactable as `CameraFramingTarget` (energy sites, resource nodes, NPCs).
- `travel.rs`: teleports/region travel → fade + cut + settle.
- `zones.rs`: zone presets and interior volumes from the current region.
- `facing.rs`: mixed facing rule (free orbit vs strafe) written into the player's movement intent.
- `tests.rs`.

**`src/scene/camera/`** (spawning + presentation)
- `spawn.rs`: spawns the real camera (`game_camera(profile)` + `SkyCamera`) and the player's default virtual cameras.
- `fade.rs`: dither fade of `CameraFadeable` props and of the Sentinel (needs a dithered material, `sdk/render/materials`).
- `crosshair.rs`: aim crosshair (UI), hidden until Aim is used.
- `dev/{panel, gizmos, spots}.rs` (dev feature): egui panel with every value + "save to RON", gizmo overlay, screenshot spots.

**`src/sdk/input/`**: new actions `Recenter`, `SwitchShoulder`, `Aim` (later), `DevFreeCam` (dev); `Look` and `Zoom`
move from the first-person rig to the camera input.

**`src/sdk/settings/camera.rs`**: `CameraSettings` (section 9), persisted with Bevy's `SettingsPlugin` when settings
persistence lands.

**`assets/config/camera.ron`**: modes, modifiers, presets, interactions, render profiles, blend curves (section 10).

## 9. Player settings

| Group | Settings |
|---|---|
| Look feel | Mouse sensitivity x / y, invert Y, look smoothing on/off |
| View | FOV (50–75°, default 60), default distance, shoulder side (left / right / centre) |
| Comfort | Shake strength (0–100 %), FOV effects on/off, motion blur on/off (off by default), wind sway on/off, reduce motion (uses `AccessibilitySettings`; also turns off auto-swing in traversal) |
| Graphics | Render profile Low / Medium / High / Ultra, anti-aliasing override |

## 10. `camera.ron` shape (example values)

```ron
(
    version: 1,
    orbit: (pivot_height_m: 1.55, shoulder_offset_m: 0.45, distance_m: (min: 1.8, default: 3.5, max: 6.0),
            pitch_deg: (min: -70.0, max: 75.0), zoom_step_m: 0.4, recenter_after_s: 2.5,
            smoothing: (position_half_life_s: 0.08, rotation_half_life_s: 0.04, distance_half_life_s: 0.15)),
    aim: (distance_m: 1.4, fov_deg: 48.0, shoulder_offset_m: 0.55, blend_s: 0.2),
    fov: (default_deg: 60.0, min_deg: 50.0, max_deg: 75.0, sprint_kick_deg: 4.0),
    collision: (radius_m: 0.25, pull_in_half_life_s: 0.03, ease_out_half_life_s: 0.35, near_limit_m: 0.5),
    self_fade: (start_m: 0.6, end_m: 0.35),
    shake: (max_angle_deg: 2.5, max_offset_m: 0.04, decay_per_s: 1.6, frequency_hz: 18.0),
    traversal: (distance_add_m: 0.8, swing_deg: 20.0, override_hold_s: 1.5),
    framing: (radius_m: 6.0, max_pivot_shift_m: 1.2),
    blends: (default_s: 0.35, curve: EaseInOutCubic, cut_settle_s: 0.25),
    interactions: { "pick_up": PushIn(distance_m: 1.6, fov_deg: 50.0, duration_s: 0.4), "inspect": Inspect(distance_m: 0.7) },
    presets: { "lab_interior": (distance_m: 2.2, pivot_height_m: 1.4) },
    profiles: { "High": (aa: Taa, occlusion_culling: true, bloom: true, motion_blur: false) },
)
```
Invalid file → error resource + built-in fallback + log, like every other config. Live reload in dev builds.

## 11. Testing

- **Unit + property tests** (pure functions, `proptest`): same input = same pose; never NaN/inf; pitch always within
  limits; distance always within min/max; blends continuous (no jump > threshold between frames); collision result never
  inside the Sentinel's capsule; shake decays to zero; every config value validated (bad files rejected with a reason).
- **Headless app tests** (shared harness, like `logic/world/test_support.rs`): send each order, check the fact message
  and the camera transform; every `...Requested` has exactly one handler (same test style as the world orders).
- **Replay golden tests**: recorded `RigInput` per frame along fixed paths on the TestRegion terrain (walk, sprint,
  climb, teleport, interaction); poses stored in `tests/camera_golden/*.ron`; a change that moves a pose fails unless
  the golden file is updated on purpose.
- **Screenshot spots** (dev feature): fixed spots render pictures for review (`SENTINEL_CAMERA_SPOT=<n>`).
- **Dev env vars**: `SENTINEL_CAMERA_MODE=<mode>`, `SENTINEL_CAMERA_PROFILE=<preset>`, `SENTINEL_CAMERA_GIZMOS=1`.
- Clippy strict lints and the project rules apply (no unwrap/panic in systems, no hard-coded tuning in systems).

## 12. Phases and exit criteria

| Phase | Contents | Done when |
|---|---|---|
| 0. Check | crates.io search for Bevy 0.20 camera crates; decision logged here | A short note added to section 14 |
| 1. Core | All files of section 8 created (stubs with tests); render profiles + `game_camera`; brain + blends + cuts; `ThirdPersonOrbit`, `Fixed`, `DevFree`; `Aim` maths stub; mixed facing; terrain clamp; minimal Rapier + collision; `camera.ron` + validation + live reload; settings; input actions; events; dev panel + gizmos; old first-person rig deleted | Walk the TestRegion in third person; camera never under terrain or inside the Sentinel; all tests green; clippy clean; frame time within the budget of `Environment Design/06_tech_plan.md` |
| 2. Feel | Obstruction fade + self fade (dithered material), soft framing, `Traversal`, `Interaction`, `AuthoredShot`, `Inspect`, shake / impulses / FOV kick / wind sway, teleport fade + cut, zone presets + interiors | Each feature has a replay golden test and a screenshot spot; comfort settings switch every effect off |
| 3. Extras | `Cinematic` tracks, weather on the lens, front-end camera merged as a cinematic camera, photo mode | Front end runs on the new system; photo mode usable |

## 13. Dependencies and risks

- **Animated Sentinel**: third person needs the skinned legs (leg rig v6 in progress) and the rigged arms (v3 done).
- **Character controller**: mixed facing and traversal assume the tnua controller (not wired yet).
- **TAA ghosting**: particles and fast-moving thin geometry (cape, foliage) need correct motion vectors; checked early.
- **Dither fade**: needs a dithered variant of the armour material; works with TAA (dithering is smoothed by it).
- **Physics wiring**: adding Rapier affects other systems (terrain collider already exists); keep it minimal in Phase 1.

## 14. Open questions

- Gamepad: look curves, aim assist and stick dead zones when gamepad support is added (Steam Deck not planned yet).
- Exact list of interaction kinds and which get authored shots (depends on the gameplay design for gathering/refining).
- Whether authored shots are placed in RON or as empties in Blender scenes (glTF + bevy_skein components).
- Lens effects: which weather types get a lens effect, and how strong.
- Crate check result (Phase 0): **done 2026-12-04, no camera crate; built on Bevy built-ins.** Checked on crates.io
  (API, versions + dependencies): no Cinemachine-style crate exists (search "cinemachine": 0 results). Bevy 0.20
  crates found: `bevy_camera_controller` 0.20.1 (built-in Free/Pan/PanOrbit controllers), `bevy_panorbit_camera`
  0.36, `bevy_third_person_camera_2` 0.4, `jackdaw_camera_rig` 0.20.2 (one active rig, no blends, tied to the
  Jackdaw editor), `hana_lagrange` 0.6 ("WIP, not for production"), `bevy_rts_camera`, `bevy_top_down_camera`,
  `bevy-orbit-camera`, `bevy_trackball`, `bevy_trauma_shake` (2D). Closest to the brain model but not on 0.20:
  `bevy_director` 0.4/0.8-dev and `cine` (Bevy 0.19), `dolly` 0.6 (pure rig maths, 2024, `glam <= 0.28`),
  `bevy_dolly` (0.15), `smooth-bevy-cameras` (0.16). None has virtual cameras + priorities + blends + pure
  solve on Bevy 0.20, so the brain, modes and modifiers are our own pure code in `sdk/camera`. `DevFree` is our
  own pure mode too: Bevy's `FreeCamera` (feature `free_camera`) reads raw `ButtonInput<KeyCode>` /
  `AccumulatedMouseMotion`, grabs the cursor itself and writes `Transform` in `RunFixedMainLoop`, which would
  bypass `sdk/input`, `sdk/input/cursor.rs` and the brain's Apply stage. No new Cargo dependency or feature
  (`bevy_anti_alias` for TAA/SMAA/FXAA is already in `3d`).
