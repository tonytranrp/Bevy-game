# DESIGN — front-end hand-off (boot -> title moment -> cinematic -> lobby)

Bevy 0.20.1, BEI 0.27.2. Every API below was checked in the crate sources (see LOG.md).

## 1. Idea in five lines

1. The boot screen and the lobby only lay out **spots** (`HeroSlot { hero, spot, px }`): empty UI
   containers. The **shared elements** (title, subtitle + leaf dot, version) are spawned once per
   front-end visit and *docked* as the child of a spot, so layout places them in the same frame.
2. The 3D character, the front-end camera, the lights and the background stub are FrontEnd-scoped:
   built at boot, kept through the lobby.
3. One **director** entity (`AnimationPlayer` + `AnimationGraphHandle`) plays clips built from
   `assets/config/frontend.ron`. The clips animate small **driver components** (`f32` channels,
   custom `AnimatableProperty`); presentation systems map drivers to camera, DoF, bloom,
   materials, `UiTransform` and colour alpha.
4. Keyframe `AnimationEvent`s (`FrontEndKeyframe`) are forwarded to typed messages.
5. `logic` decides when (loading done -> title moment -> continue order -> MainMenu/HubIntro::Cinematic
   -> HandoffFinished -> HubIntro::Ready); `scene` only presents and sends orders.

## 2. Files per layer (new = N, changed = C, removed = R)

### sdk
- N `src/sdk/animation/channel.rs` — `DriverField` trait + `FieldChannel<F>`: a custom
  `AnimatableProperty` for one `f32` field of a driver component (`EvaluatorId::Type`, no reflection, no panic path).
- N `src/sdk/animation/timeline.rs` — pure: `Ease` (data enum -> `EaseFunction`, plus `Step`),
  `TrackKey`, `sample_keys`, `EasedTrack` (a `Curve<f32>` + `Reflect`, used inside `AnimatableCurve`).
- C `src/sdk/animation/mod.rs` — module doc + re-exports (no plugin needed).
- N `src/sdk/assets/frontend/mod.rs` — embeds `assets/config/frontend.ron`; plugin inserts `FrontEndTuning`
  (valid) or `FrontEndTuningError` + `FrontEndTuning::fallback()` (never a panic).
- N `src/sdk/assets/frontend/schema.rs` — the schema types (`FrontEndTuning`, `CameraTuning`, `Timeline`, `Track`,
  `Channel`, `HeroId`, `UiHero`, `Group`, `FrontEndCue`, `SoundCue`, rest values per channel).
- N `src/sdk/assets/frontend/validate.rs` — `FrontEndError` + validation rules (+ unit tests).
- C `src/sdk/assets/plan.rs` + `assets/config/loading_plan.ron` — per-screen `exit: Fade | AwaitContinue`;
  `preview_camera_*` and `showcase_turn_speed` removed (camera moved to frontend.ron, turntable removed).
- C `src/sdk/schedule/states.rs` + `mod.rs` — `HubIntro { Cinematic, Ready }` (sub-state of MainMenu, default
  Ready), `FrontEnd` (computed: Boot | MainMenu, `ALLOW_SAME_STATE_TRANSITIONS = false`).
- C `src/sdk/input/{actions,bindings,mod}.rs` — `TitleInput` context + `Continue` action bound to
  `Binding::AnyKey` (BEI: any key, mouse button or gamepad button) with `Press`; `HubInput` now synced to
  `HubIntro` (active only in `Ready`).
- N `src/sdk/render/vfx.rs` — STUB `spawn_particle_burst(at)` (bevy_hanabi wrapper; HanabiPlugin not added yet).
- N `src/sdk/audio/cues.rs` — STUB `play_cue(cue)` (bevy_seedling wrapper; SeedlingPlugin not added yet).

### events
- N `src/events/messages/frontend.rs` — messages (section 4).
- N `src/events/triggers/frontend.rs` — `FrontEndKeyframe { cue }` (`#[derive(AnimationEvent)]`).
- C `src/events/mod.rs` — `register_messages!(app, "frontend", [...])`, `register_triggers!`; `ShowcaseSpawned` removed (dead).

### logic
- N `src/logic/frontend/mod.rs` — plugin.
- N `src/logic/frontend/input.rs` — spawns `TitleInput` on `TitleMomentStarted` (Boot-scoped); `Start<Continue>` -> `ContinueRequested`.
- N `src/logic/frontend/intro.rs` — `OnEnter(HubIntro::Cinematic)` -> `HandoffStarted` + watchdog;
  `HandoffFinished` (or watchdog timeout) -> `HubIntro::Ready`.
- N `src/logic/frontend/dev.rs` — `#[cfg(feature = "dev")]` env automation (section 10).
- C `src/logic/loading/run.rs` — phase `AwaitingContinue`, handles `ContinueRequested`, sends `TitleMomentStarted`.
- C `src/logic/loading/progress.rs` — `fade_out` = 0 while awaiting.
- C `src/logic/state/app_state.rs` — leaving Boot sets `HubIntro::Cinematic` (AwaitContinue screen) in the same
  frame; InGame -> MainMenu sets `HubIntro::Ready`.
- C `src/logic/lobby/mod.rs` — ready/countdown systems only in `HubIntro::Ready`.

### scene
- N `src/scene/ui/frontend/mod.rs` — plugin + `FrontEndUiSystems` sets.
- N `src/scene/ui/frontend/drivers.rs` — driver components (`CameraDriver`, `GlowDriver`, `TurnDriver`,
  `GroupDriver`, `HeroDriver`) + one `DriverField` per channel + rest values + spawn of driver entities.
- N `src/scene/ui/frontend/director.rs` — builds clips/graph from the tuning, spawns the director, plays the title
  moment / prompt pulse / handoff clips, snaps to lobby values on `HubIntro::Ready`.
- N `src/scene/ui/frontend/cues.rs` — `On<FrontEndKeyframe>` -> typed messages.
- N `src/scene/ui/frontend/heroes.rs` — the shared UI elements (content builders per spot size), spawn, docking into
  spots, content rebuild on a spot change (only while invisible), retire of the boot layout.
- N `src/scene/ui/frontend/flight.rs` — pure placement maths + system writing `UiTransform` (drift, zoom, flight).
- N `src/scene/ui/frontend/groups.rs` — `FadeGroup(Group)` marker; maps group drivers to `UiFade` + `UiTransform`
  (UI) and to `Transform.scale` (3D, pedestal); glow pulse on `GlowTarget` nodes.
- N `src/scene/ui/widgets/fade.rs` — generic `UiFade { alpha }`: scales text/background/border/shadow/gradient
  alpha of a subtree from captured base colours (Bevy UI has no opacity), restores and forgets at 1.0.
- C `src/scene/ui/menus/loading/boot.rs` — places `HeroSlot`s, marks `FadeGroup::LoadingOnly`, adds the
  "PRESS ANY KEY" prompt (`FadeGroup::Prompt`), no own camera/shade/title; root scoped to FrontEnd and retired.
- C `src/scene/ui/menus/loading/veil.rs` — no transition veil for `AwaitContinue` screens.
- C `src/scene/ui/menus/loading/progress_bar.rs` — fill gets `GlowTarget`.
- C `src/scene/ui/menus/hub.rs` — slots instead of own title/subtitle/version; lobby-only UI marked
  `FadeGroup::LobbyOnly`; buttons `InteractionDisabled` until `HubIntro::Ready`; green theme colours.
- C `src/scene/ui/widgets/{button,display_text}.rs`, `theme.rs` — green button colours; display font applied before layout.
- N `src/scene/characters/sentinel/frontend.rs` — the shared 3D character root (FrontEnd-scoped), parts spawn,
  return-trip spawn, 3/4 turn from `TurnDriver`, visor material clone + emissive from `GlowDriver`, STUB slide hook.
- C `src/scene/characters/sentinel/assembly.rs` — build-up only (root, camera, lights moved out); finishes the assembly on exit.
- R `src/scene/characters/sentinel/showcase.rs` — turntable + second character copy (dead).
- N `src/scene/world/frontend/{mod,camera,stage}.rs` — the one persistent 3D+UI camera (Hdr, Bloom, DoF,
  IsDefaultUiCamera), its rig mapping; lights; background STUB.
- C `src/scene/world/levels/hub.rs` — only the pedestal (lobby-only, grows in).
- C `src/scene/vfx/mod.rs`, `src/scene/audio/mod.rs` — the single handlers of `ParticleBurstRequested` /
  `SoundCueRequested` (call the sdk STUBs).

### assets
- N `assets/config/frontend.ron`; C `assets/config/loading_plan.ron`.

## 3. States

```text
AppState:  Boot ──LeaveLoading(Boot)──► MainMenu ──PlayRequested──► LoadingGame ──► InGame
                                         ▲                                            │
                                         └──────────ReturnToMenuRequested─────────────┘
HubIntro (sub-state of MainMenu, default Ready):
   from Boot (exit AwaitContinue): Cinematic ──HandoffFinished / watchdog──► Ready
   from InGame (return trip):      Ready directly (set in the same frame as MainMenu)
FrontEnd (computed): Some(FrontEnd) for Boot and MainMenu, None otherwise;
   ALLOW_SAME_STATE_TRANSITIONS = false, so Boot -> MainMenu does NOT exit/enter FrontEnd.
Loading runner phases (per screen):
   Loading ─► Holding ─► (exit Fade)          FadingOut ─► Leaving        (EnteringWorld, unchanged)
                      └► (exit AwaitContinue) AwaitingContinue ─(ContinueRequested, after the
                                              title moment's input delay)─► Leaving   (Boot)
```

- `DespawnOnExit(FrontEnd)`: camera, lights, background, character, drivers, director, shared heroes, boot
  layout root (retired earlier by the frontend once no hero is docked in it).
- `DespawnOnExit(AppState::Boot)`: loading veil, error panel, growth line, moss ring, title input context.
- `DespawnOnExit(AppState::MainMenu)`: lobby layout (with its spots and docked heroes), pedestal, hub input.

## 4. Messages (`src/events/messages/frontend.rs`, registered under area "frontend")

| Message | Kind | Sender | Reader(s) |
|---|---|---|---|
| `ContinueRequested` | order | logic/frontend/input (`Start<Continue>`), dev auto-continue | logic/loading/run (the one handler) |
| `TitleMomentStarted { screen }` | fact | logic/loading/run (enters AwaitingContinue) | logic/frontend/input (spawn TitleInput), scene director (title clip) |
| `HandoffStarted` | fact | logic/frontend/intro (`OnEnter(HubIntro::Cinematic)`) | scene director (handoff clip) |
| `GlowPulse` | fact | scene cues (keyframe) | (sound/vfx later) |
| `VisorPowerUp` | fact | scene cues (keyframe) | (sound/vfx later) |
| `ParticleBurstRequested { at: Vec3 }` | order | scene cues (keyframe) | scene/vfx (STUB, the one handler) |
| `SoundCueRequested { cue: SoundCue }` | order | scene cues (keyframe) | scene/audio (STUB, the one handler) |
| `HeroDocked { hero: HeroId }` | fact | scene cues (keyframe) | characters/sentinel/frontend (Character -> STUB slide hook) |
| `HandoffFinished` | fact | scene cues (keyframe at the clip end; also sent at once when no clip exists) | logic/frontend/intro (-> Ready) |

Keyframe event type: `FrontEndKeyframe { cue: FrontEndCue }` (`events/triggers/frontend.rs`), fired on the
director entity by `AnimationClip::add_event`, observed with `On<FrontEndKeyframe>`.
`HeroId`, `SoundCue`, `FrontEndCue` are data enums in the sdk schema (like `LoadingScreenId`).

## 5. `frontend.ron` schema (sdk/assets/frontend/schema.rs)

```text
FrontEndTuning (
  version: u32                                   == 1
  camera: (
    boot:  (position: [x,y,z] m, target: [x,y,z] m)   boot framing (= today's preview camera)
    lobby: (position, target)                          lobby framing
    visor_point: [x,y,z] m      world point of the visor (push-in target, DoF focus, particle burst)
    closeup_offset: [x,y,z] m   camera position relative to the visor at full push-in; |offset| >= 0.2
    depth_of_field: (aperture_f_stops > 0, max_blur_px >= 0, max_depth_m > 0)
    bloom: (rest_intensity 0..1, pulse_intensity 0..1, threshold >= 0, threshold_softness 0..1)
  )
  character: (
    lobby_yaw_degrees: f32      3/4 pose (finite, -180..180)
    visor_part: String          part object name that glows (non-empty printable ASCII)
    visor_color: [r,g,b]        linear, each 0..1
    visor_peak_nits: f32 >= 0   emissive strength at full power (nits, scaled by camera exposure)
  )
  glow: (extra_blur_px >= 0, extra_alpha >= 0)    UI glow pulse on the bar fill and growth line
  heroes: [(hero: Title|Subtitle|Version, drift_px: [x,y], zoom: f32 >= -0.9)]  each UI hero exactly once
  handoff_timeout_secs: f32 > 0                   watchdog (logic forces Ready)
  timelines: (
    title_moment, prompt_pulse, handoff, reduced_title_moment, reduced_handoff: Timeline
  )
)
Timeline ( duration: f32 > 0 s,
           tracks: [(channel: Channel, keys: [(at: s, value: f32, ease: Ease = Linear)])],
           events: [(at: s, cue: FrontEndCue)] )
Channel = CameraPush | CameraSettle | CameraFocus | VisorGlow | GlowPulse | HeroTurn
        | GroupAlpha(Group) | GroupOffset(Group) | GroupPulse(Group)
        | HeroFlight(UiHero) | HeroAlpha(UiHero) | HeroDrift(UiHero) | HeroZoom(UiHero)
Group = LoadingOnly | Prompt | LobbyOnly          UiHero = Title | Subtitle | Version
Ease = Linear | Step | SineIn/Out/InOut | QuadIn/Out/InOut | CubicIn/Out/InOut | QuarticOut | ExpoOut | BackOut
FrontEndCue = GlowPulse | VisorPowerUp | ParticleBurst | Sound(TitleSting|Whoosh|Landing) | HeroDocked(HeroId) | HandoffFinished
```

Units: every channel is normalised 0..1 except `GroupOffset` (logical px, any finite value).
Rest values (code, they *define* 0 and 1): boot = everything 0 except `GroupAlpha(LoadingOnly)` 1,
`HeroAlpha(*)` 1, `GroupPulse(*)` 1; lobby = `CameraSettle` 1, `VisorGlow` 1, `HeroTurn` 1,
`GroupAlpha(LobbyOnly)` 1, `HeroFlight(*)` 1, `HeroAlpha(*)` 1, `GroupPulse(*)` 1, rest 0.

Validation (`FrontEndError`, every rule unit-tested):
1. `Parse` — RON does not match the schema. `Version` — version != 1.
2. `BadNumber(context)` — any NaN/inf, a duration <= 0, a key/event time outside 0..=duration, a normalised
   value outside 0..1, camera/DoF/bloom/character numbers outside their range.
3. `BadKeys { timeline, channel }` — no keys, or key times not strictly increasing.
4. `DuplicateTrack { timeline, channel }` — two tracks for one channel in one timeline.
5. `FinishCount { timeline, count }` — handoff timelines need exactly one `HandoffFinished`, the others none.
6. `Discontinuity { timeline, channel }` — the title moment must start at the boot rest values, the handoff
   must start where the title moment ends, and after the handoff every channel must equal its lobby rest value
   (so the return trip looks exactly like the end of the cinematic). `GroupPulse` (looping) is exempt.
7. `SwapVisible { timeline, hero }` — when a hero's flight leaves 0 (its content is re-docked into the lobby
   spot at the lobby text size), its alpha must be 0, so the size swap is never seen.
8. `Heroes` — each UI hero exactly once in `heroes`; `BadText` — `visor_part` empty / not printable ASCII.

Invalid file -> `error!` + `FrontEndTuningError(e)` resource + `FrontEndTuning::fallback()`: same camera numbers as
today, 0.05 s step timelines (title: loading UI off, prompt on, visor on; handoff: snap to lobby +
`HandoffFinished`). The fallback passes the validator (unit test).

## 6. Cinematic timeline (normal motion; numbers live in frontend.ron)

Title moment (`title_moment`, 1.6 s, then `prompt_pulse` loops 2.0 s):
| t (s) | what moves | keyframe event |
|---|---|---|
| 0.00 | glow pulse 0->1 (0.25 s, CubicOut) on bar fill + growth line (UI glow) and bloom | `Sound(TitleSting)`, `GlowPulse` |
| 0.15 | visor glow 0->1 until 1.1 (CubicInOut): emissive + rest bloom | `VisorPowerUp` |
| 0.30 | | `ParticleBurst` (STUB) |
| 0.35-0.90 | loading-only UI (progress block, checklist, growth line, moss ring) alpha 1->0, rises 10 px; pulse decays 0.25-0.9 | |
| 0.90-1.50 | "PRESS ANY KEY" alpha 0->1, rises from +8 px | |
| 1.60 | input accepted from here (earlier presses are kept and honoured now) | |

Hand-off (`handoff`, 3.0 s):
| t (s) | what moves | keyframe event |
|---|---|---|
| 0.00-1.10 | camera push-in on the visor (CubicInOut); prompt fades 0-0.4; heroes fade + drift + zoom out 0-0.7 | `Sound(Whoosh)` |
| 0.30-1.10 | DoF opens (focus 0->1) | |
| 1.10 | close-up hold until 1.35 | `ParticleBurst` (STUB) |
| 1.20-1.30 | heroes' flight leaves 0 while invisible: re-docked into lobby spots (lobby text size) | |
| 1.35-2.45 | pull-back to lobby framing (push 1->0, settle 0->1); DoF closes by 2.2; character turns to 3/4 (1.35-2.6) | |
| 1.20-2.50 | heroes fly from their boot spot rects to their lobby spots, fading in (CubicOut) | `HeroDocked(Title)` 2.45, `HeroDocked(Subtitle/Version)` 2.5, `Sound(Landing)` 2.45, `HeroDocked(Character)` 2.6 |
| 2.40-2.95 | lobby-only UI (buttons, status, key hints) fades in and rises 24 px -> 0; pedestal grows | |
| 3.00 | | `HandoffFinished` -> logic sets `HubIntro::Ready` |

## 7. How UI values are driven by the animation graph

- Director entity: `AnimationPlayer`, `AnimationGraphHandle` (graph: 5 clips under the root blend node),
  `FrontEndDirector { title, pulse, handoff, reduced_title, reduced_handoff }` node indices; clip handles live in
  the graph (dropped with the director).
- Driver entities: `AnimationTargetId::from_iter(["frontend", "<driver>"])` + `AnimatedBy(director)`; spawned with
  boot or lobby rest values. Each track becomes `AnimatableCurve::new(FieldChannel::<F>, EasedTrack)` added to the
  driver's target id; each event `clip.add_event(at, FrontEndKeyframe { cue })`; clip duration = timeline duration.
- Only one clip writes a channel at a time: starting the hand-off stops the title/pulse clips (values persist,
  `animate_targets` only commits active curves). The pulse clip writes a separate channel (`GroupPulse`),
  multiplied with `GroupAlpha`.
- Presentation (Update, `GameSet::Presentation`, then fades in PostUpdate before UI extraction):
  camera rig, DoF, bloom; character yaw + visor emissive; group alpha -> `UiFade.alpha` and offset ->
  `UiTransform.translation.y`; hero flight/drift/zoom -> `UiTransform` (pure maths in `flight.rs`), hero alpha ->
  `UiFade`; glow pulse -> `BoxShadow` blur/alpha of `GlowTarget` nodes and the growth line visibility.
- `UiFade` scales colour alpha from captured bases (text, background, border, box shadow, gradient stops); at 1.0
  it restores the bases and forgets them (so button styling works normally afterwards). Runs in PostUpdate after
  all Update writers.

## 8. Camera plan

One persistent front-end camera (FrontEnd-scoped) instead of the boot preview camera + boot `Camera2d` + hub camera:
`Camera3d`, `Hdr`, `Tonemapping` default (TonyMcMapface, as today), `Bloom { intensity, prefilter }`,
`DepthOfField` (Gaussian), `AmbientLight 120`, clear colour FOREST, `IsDefaultUiCamera`, order 0.
- UI renders through it; `ui_pass` runs after `Core3dSystems::PostProcess`, so UI is never blurred/bloomed.
- Bloom intensity = rest * visor + pulse_intensity * pulse: exactly 0 during loading -> the bloom node is skipped
  (boot look unchanged).
- DoF stays on the camera (pipelines compile during boot, no hitch at the cinematic); `max_coc = focus * max_blur_px`
  = 0 outside the cinematic -> the Gaussian kernel has support 0 (identity).
- Cost: HDR main texture (Rgba16Float) + 2 Gaussian DoF passes per frame in the front end; bloom only after
  the title moment (6 mips). Negligible for a menu; EnteringWorld/InGame use their own cameras.
- Pose = `looking_at(lerp(wide, close, push))` with wide = lerp(boot, lobby, settle), close = visor + offset.
  Near plane 0.1 m, closest camera distance 0.62 m from the visor -> no clipping into the head.
- No visor part spawned (parts stage skipped) -> push and focus are treated as 0: the camera only settles.

## 9. Visor material

The glTF materials are shared assets (also used by any later in-game character). The front-end character
**clones** every `StandardMaterial` under its `visor_part` the first time its mesh appears
(`Assets::add(material.clone())`) and points the mesh at the clone; emissive = `visor_color * visor_peak_nits * level`
with `emissive_texture = base_color_texture` (so only the bright red visor lines glow). The clones die with the
character (FrontEnd scope). At level 0 the emissive is black: the boot look is unchanged.

## 10. Dev-only automation (`--features dev`, compiled out otherwise)

- `SENTINEL_AUTO_CONTINUE_SECS=N`: N real seconds after `TitleMomentStarted`, send `ContinueRequested` (once).
- `SENTINEL_AUTO_READY_SECS=N`: N s after the first `HubIntro::Ready`, send `ReadyToggleRequested` (once).
- `SENTINEL_AUTO_RETURN_SECS=N`: N s after entering `InGame`, send `ReturnToMenuRequested` (once).
- `SENTINEL_REDUCED_MOTION=1`: start with `AccessibilitySettings::reduced_motion = true`.

## 11. Return trip

`ReturnToMenuRequested` -> `AppState::MainMenu` + `HubIntro::Ready` in the same frame. `OnEnter(MainMenu)` spawns
the lobby (spots), then `OnEnter(FrontEnd)` (runs after its source state's enter) spawns camera, lights,
background, character (all parts at once, 3/4 yaw), drivers at lobby rest values and the heroes; heroes dock into
the lobby spots in PostUpdate before UI layout -> everything appears in its final place on the first frame.
No clip, no `HandoffStarted`; `OnEnter(HubIntro::Ready)` enables lobby input/buttons.

## 12. Reduced motion

`AccessibilitySettings::reduced_motion` selects `reduced_title_moment` (0.5 s: loading UI fades 0.25 s, prompt fades
in, visor 0.3 s, no glow flash, no pulse clip) and `reduced_handoff` (0.8 s: UI crossfade, camera settle and
character turn **snap** (Step) while the UI is invisible, no push-in, no DoF, lobby UI fades in). Input delay =
the reduced title duration. The flow (title moment -> key -> lobby) is unchanged.

## 13. Failure / edge cases

- Parts stage skipped -> `CharacterParts` empty: no visor part -> push-in/DoF skipped, camera only settles; the
  cinematic still runs and finishes (events come from the director, not from the character).
- Fonts skipped -> `UiFonts::fallback()` (default font): heroes and spots use the same builder, sizes stay consistent.
- Invalid frontend.ron -> error resource + fallback (snap) tuning; flow still completes.
- Clip/graph missing (should not happen) -> director sends `HandoffFinished` at once; logic watchdog
  (`handoff_timeout_secs`) forces `Ready` anyway; `OnEnter(Ready)` snaps every driver to lobby rest values.
- Window resized mid-cinematic -> spot rects are re-read every frame (UI) and the camera aspect follows (3D).
- Second key press during the cinematic -> `TitleInput` is Boot-scoped (gone), the loading runner (only handler)
  no longer runs, `HubInput` and lobby buttons are inactive until `Ready`: ignored. Unit-tested.
- Press during the title intro -> remembered, honoured when the input delay ends (no pop between clips).
- A hero whose spot does not exist yet stays hidden (never drawn at (0,0)).

## 14. Deviations (filled in during implementation)

- Particle burst / sound cue: the hooks (messages, single handlers in `scene/vfx` and `scene/audio`, sdk wrappers
  `sdk/render/vfx.rs`, `sdk/audio/cues.rs`) exist; the wrappers only log. `HanabiPlugin` / `SeedlingPlugin` are
  not added to the app yet (adding them is the "real effect" task: compute shaders / audio device).
- Visor: the head has no emissive map, so the clone uses its base colour texture as emissive texture: the whole
  face plate glows dim red and the eye slits brighter (peak 400 nits). A real emissive mask would be an asset task.
- Bloom uses `BloomCompositeMode::Additive` with the RON threshold (only the visor scatters); not in RON.
- Spot rects are only read while the spot holds its element (a boot spot reflows once its element leaves).
- Reduced motion: 3D lobby-only members (pedestal) snap in at half the group fade instead of growing.
- Lights keep their previous constants (moved, not tuned): not in frontend.ron.

- "Bloom flash on growth line + progress fill": UI is drawn after post-processing, so Bloom cannot touch UI.
  The pulse drives the UI glow (`BoxShadow` blur + alpha of the fill and the growth line) and, in the same
  beat, the 3D camera's bloom intensity.
