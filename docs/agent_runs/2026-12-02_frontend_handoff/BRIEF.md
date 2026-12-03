# BRIEF — Front-end hand-off: boot loading screen -> title moment -> cinematic -> lobby

You are ONE strict implementation subagent. No time limit. Correctness, clean architecture and proof
beat speed. Every claim in your final report must be backed by a command output, a test, or a
captured picture/video you actually looked at.

Paths:
- `REPO` = `C:\Users\Tonyt\Documents\GitHub\Bevy game`
- `W` = `C:\Users\Tonyt\AppData\Local\Temp\claude\1cad488f05bb5787\26f6b272-cea4-426a-9ef4-67bac46d0baf\scratchpad\frontend_handoff`
  (this folder: put DESIGN.md, LOG.md, captures/ here)

## 0. Goal in one paragraph

Today the boot loading screen and the lobby (hub / main menu) each build their own title, subtitle,
version text and 3D character, and a green veil fades between them. The user wants ONE set of
**shared elements** (title, subtitle with its leaf dot, version text, the 3D character, and a
background layer that is a STUB for now) that are created once at boot and carried into the lobby.
When loading reaches 100% the loading-only UI fades away and a **title moment** shows
"PRESS ANY KEY". On a key/click/gamepad press a ~3 s **cinematic** plays: the camera pushes in on the
character's glowing visor (depth of field on the 3D scene), the UI drifts/fades out, then the camera
pulls back to the lobby framing while the shared UI elements land in their lobby spots, then the
lobby-only UI (buttons, status line, key hints) fades/rises in. Every step is a typed event, every
number is tuning in a RON file, and the lobby itself is NOT redesigned (only re-wired to the shared
elements and recoloured to the green theme; a full lobby redesign comes later).

## 1. The user's decisions (final, do not change them; if one is impossible, stop that part and report)

| Topic | Decision |
|---|---|
| Transition style | **B: Cinematic camera** (~3 s): push-in on the glowing visor, UI fades/drifts out (Bevy UI cannot blur: fade + scale + small drift instead, 3D gets `DepthOfField`), pull-back to the lobby framing as the shared UI lands, then lobby-only UI rises in. |
| Shared elements | Title + subtitle (+ leaf dot), character model, background (STUB), version text. |
| Effects | Completion glow pulse (bloom flash on growth line + progress fill at 100%), visor power-up (red eye/stripe emissive ramps up), particle burst (STUB: hook + placeholder via bevy_hanabi wrapper, real effect later), sound cue (STUB: hook via bevy_seedling wrapper, real sound later). |
| Trigger | **Press any key**: at 100% a "title moment" first: bar, checklist and item line fade away, glow pulse + visor power-up play, the title stays, a pulsing "PRESS ANY KEY" appears. The press starts the cinematic. Keyboard any key, mouse click, any gamepad button. |
| Skip | **No skip** during the cinematic (input is ignored while it plays). |
| Return trip | Coming back to the lobby from the game (pause -> Main menu): shared elements **appear in place**, no cinematic. |
| Character in lobby | Ends holding a fixed **3/4 pose** (yaw from frontend.ron), **no turntable**. A STUB hook marks where it will later slide into the lobby environment. |
| Colours | **Stay green**: background stub keeps the forest-green theme into the lobby; lobby text is restyled to the green theme (`scene/ui/theme.rs`) so the shared title/subtitle never change colour. |
| Tuning | New **`assets/config/frontend.ron`**, embedded at compile time and validated like `loading_plan.ron` (schema type in `src/sdk/...`, never a panic: invalid -> error resource + safe fallback). |
| Animation tech | **Bevy animation graph**: `AnimationClip` / `AnimatableCurve` / `AnimationGraph` / `AnimationPlayer`, keyframe `AnimationEvent`s. Where a UI value is not directly animatable, animate a small driver component (e.g. a 0..1 `f32` progress) via a custom `AnimatableProperty` and map it to `Node`/`UiTransform`/colour in a presentation system. Verify every API in the 0.20.1 crate sources. |
| States | Keep `AppState`. Boot's loading runner no longer fades out: per-screen `exit` policy in `loading_plan.ron` (`Fade` for EnteringWorld, `AwaitContinue` / hand-off for Boot) — Boot waits for a `ContinueRequested`-style order. `MainMenu` gets a sub-state `HubIntro { Cinematic, Ready }` (Ready directly on the return trip). A **computed state `FrontEnd`** (Boot or MainMenu) scopes the shared elements with `DespawnOnExit(FrontEnd)`. |
| Ownership | **One frontend module**: `src/scene/ui/frontend/` (shared UI elements, spots, hand-off presentation) + a frontend part for the 3D character/camera (e.g. `src/scene/characters/sentinel/frontend.rs` and the shared camera/background under `src/scene/world/...`). `boot.rs` and `hub.rs` only place invisible `HeroSlot(HeroId)` spots in their layouts; the shared elements move between spots. |
| Events | Keyframe `AnimationEvent`s are forwarded to typed **messages** in `src/events/messages/frontend.rs`, registered with `register_messages!` (e.g. `ContinueRequested` (order), `TitleMomentStarted`, `HandoffStarted`, `HeroDocked { hero }`, `VisorPowerUp`, `GlowPulse`, `ParticleBurstRequested`, `SoundCueRequested`, `HandoffFinished`). Names follow the repo rule: `...Requested` = order handled by exactly one system; past tense = fact. Finalise the list in DESIGN.md. |

## 2. MANDATORY reading before writing any code (log each file in LOG.md with one line of what you took from it)

1. `REPO\CLAUDE.md` and `REPO\README.md` (architecture, layer rules, events rules, input rules, states, no `unwrap/expect/panic` in systems, no hard-coded keys outside `sdk/input`, no hard-coded tuning numbers in systems).
2. ALL project skills under `REPO\.claude\skills\` that touch this work. Start with `bevy/SKILL.md` (router), then at least: `bevy-animation`, `bevy-ui`, `bevy-ecs-components`, `bevy-ecs-queries`, `bevy-ecs-systems`, `bevy-core-concepts`, `bevy-cameras`, `bevy-pbr-materials` (emissive, bloom/HDR), `bevy-rendering`, `bevy-vfx` (hanabi), `bevy-audio` (seedling), `bevy-input-actions`, `bevy-a11y` (reduced motion), `bevy-assets`, `bevy-testing`, `bevy-migration-0-19-to-0-20`. Read each SKILL.md fully and any reference file it points to that is relevant.
3. Bevy 0.20.1 crate sources in `~/.cargo/registry/src/*/bevy_animation-0.20.1`, `bevy_ui-0.20.1`, `bevy_core_pipeline` / `bevy_post_process` (Bloom, DepthOfField), `bevy_state` (computed/sub states), and `bevy_enhanced_input-0.27*` (how to bind "any key / any mouse button / any gamepad button"; if there is no any-key binding, design the cleanest alternative inside `sdk/input` and justify it). Trust the sources over memory.
4. The whole current front-end code, every line:
   - `src/main.rs`, `src/sdk/schedule/{states,sets,mod}.rs`, `src/sdk/settings/*`, `src/sdk/input/*`
   - `src/sdk/assets/{plan,stages,tracking}.rs`, `assets/config/loading_plan.ron`
   - `src/events/mod.rs`, `src/events/messages/*.rs`
   - `src/logic/loading/*.rs`, `src/logic/state/*.rs`, `src/logic/lobby/mod.rs`
   - `src/scene/ui/**` (loading screens, hub, theme, widgets, display_text, veil, pause)
   - `src/scene/characters/sentinel/{assembly,showcase,mod}.rs`, `src/scene/world/levels/hub.rs`, `src/scene/world/lighting/*`
   - `assets/Body/manifest.json` (head / visor part pivots for the push-in target)
5. The current look: `REPO\Pictures\2026-12-02_boot_loading_86pct.png` (the boot screen at 86 %; the user called it "fabulous": keep that look).

## 3. Write `W\DESIGN.md` BEFORE coding

Include: module/file list per layer with one-line purpose; the state diagram (AppState, HubIntro,
FrontEnd, the loading runner's new exit phase); the message list (order/fact, sender, reader); the
`frontend.ron` schema with every field, unit and validation rule; the cinematic timeline (time,
what moves, which AnimationEvent fires); how UI values are driven by the animation graph; camera
plan (one persistent front-end 3D camera + UI camera instead of the boot preview camera and the hub
camera; HDR + Bloom + DepthOfField and their pipeline cost); the return-trip path; reduced-motion
path; failure/edge cases (parts stage skipped -> no character: cinematic still runs and pushes in on
the configured visor point or skips the push-in; fonts skipped; invalid frontend.ron; window
resized during the cinematic; second key press during the cinematic ignored). Keep the decisions of
section 1. Then implement exactly that design; if you must deviate, update DESIGN.md and say why.

## 4. Implementation rules (strict)

- Layering: `utils <- sdk <- events <- logic <- scene`. `logic` never imports `scene`. Third-party
  crates only in `sdk` wrappers (hanabi, seedling, enhanced_input). Event TYPES only in `events/`.
- `logic/` decides WHEN (loading done -> title moment -> continue order -> state changes -> intro done);
  `scene/` does the presentation (animation graph, UI, camera, materials). The UI never changes
  state itself; it only sends orders.
- Every new message registered with `register_messages!` in `src/events/mod.rs`.
- No `.unwrap()` / `.expect()` / panics in systems (tests may use `expect`). Use `let ... else`.
- No hard-coded tuning numbers in systems: durations, delays, easing choices, camera poses, DoF,
  bloom strength, emissive peak, pulse rate, 3/4 yaw, slot offsets -> `frontend.ron`. Style colours ->
  `theme.rs`. Keys -> `sdk/input` only.
- Use Bevy 0.20 idioms: `MessageReader/Writer`, `On<E>`, `On<Add<T>>`, `DespawnOnExit`,
  `set_if_neq`/`set_if_different`, `ui_widgets::Button` + `Hovered`/`Pressed`, `FontSize::Px`,
  `EaseFunction` curves, `UiTransform` for non-layout motion.
- Display font (Horizon) shows letters and spaces only: "PRESS ANY KEY" is fine; anything else uses
  `default_font`.
- The visor power-up must not permanently change shared glTF material assets used in-game: clone the
  affected materials for the front-end character or restore them, and say which in DESIGN.md.
- Reduced motion (`AccessibilitySettings::reduced_motion`): no camera push-in, no pulsing; elements
  snap or crossfade quickly; the flow (title moment -> key -> lobby) still works.
- Input during the cinematic is ignored (no skip). Lobby input (`HubInput`, Ready/Quit buttons) only
  becomes active at `HubIntro::Ready`.
- Keep the boot screen looking exactly as now until 100 % (compare with the 86 % picture).
- The `Entering the world` screen keeps its veil fade (unchanged behaviour).
- Small focused files, doc comment at the top of each, one plugin per feature module, `mod.rs` per
  folder, clear names. Remove code that becomes dead (old hub title/subtitle/showcase turntable,
  boot preview camera if replaced), do not leave duplicates.
- Do NOT commit, push, or run any git write command. Do not touch `assets/Rig/**` or any Blender file
  (another agent works there). Do not touch other repos.

## 5. Tests and checks (all must pass; paste the summary lines into LOG.md)

- Unit tests: `frontend.ron` parse + validation (good file, each error kind), pure timeline/easing
  helpers, slot placement maths, the loading plan `exit` policy.
- Headless app tests (pattern of `src/logic/loading/run.rs` tests): Boot finishes -> title moment ->
  no state change without input -> `ContinueRequested` -> `MainMenu` + `HubIntro::Cinematic` ->
  `HandoffFinished` -> `HubIntro::Ready`; return trip from `InGame` -> `MainMenu` goes straight to
  `Ready` and the shared elements exist exactly once; second continue during the cinematic is ignored;
  reduced motion path completes.
- `cargo clippy --all-targets` and `cargo clippy --all-targets --features dev`: 0 warnings.
- `cargo build` OK, `cargo test` all green (32 existing tests + yours).
- Use `rtk proxy cargo ...` to see raw output (the rtk filter can hide lines).

## 6. Visual verification (you must WATCH it)

You cannot press keys in the game window (no desktop control). Add a **dev-only** auto-continue:
under `--features dev`, an environment variable (e.g. `SENTINEL_AUTO_CONTINUE_SECS`) makes the title
moment send the continue order after N seconds. It must not exist in non-dev builds.

Capture with the existing script (window capture, works while covered):
`powershell -NoProfile -ExecutionPolicy Bypass -File "C:\Users\Tonyt\AppData\Local\Temp\claude\1cad488f05bb5787\26f6b272-cea4-426a-9ef4-67bac46d0baf\scratchpad\capture\capture_window.ps1" -OutDir <dir> -IntervalSec 0.1 -DurationSec 14`
Start it in the background FIRST, then start the game (`cargo run --features dev` with the env var)
in the background. Close the game afterwards with `taskkill //IM bevy_game.exe //F` (Bash).

- Capture the full flow (loading -> title moment -> cinematic -> lobby) at 0.1 s steps. Build
  contact sheets (ffmpeg is on PATH; use a concat list, this ffmpeg has no glob support) and OPEN
  EVERY SHEET with the Read tool; log what you saw per sheet (timing, jumps, popping, wrong colours,
  overlap, text reflow jitter, camera clipping into the model, z-order).
- Build an MP4 of the flow (H.264, yuv420p, faststart, 10 fps from the 0.1 s captures).
- Also capture: the return trip (enter the game with the Ready button is not possible without input:
  use a dev-only env var or test to reach InGame and return, or explain how you verified it), and a
  reduced-motion run if you add a dev toggle for it.
- Fix and re-capture until the flow is smooth: no single-frame pops, no element jumping to (0,0),
  no double title, no flash of the old lobby, the 86 %-look unchanged before 100 %.
- Save the final best captures to `REPO\Pictures\` (git-ignored): `frontend_handoff.mp4`,
  `frontend_handoff_sheet.png`, `frontend_title_moment.png`, `frontend_lobby.png`.

## 7. Docs

Update `REPO\README.md` (front-end flow, frontend.ron) and `REPO\CLAUDE.md` (states line,
frontend module, new messages, frontend.ron) briefly, in the existing style.

## 8. Final report (your last message, to the parent agent, short)

What was built (files per layer), the state/message flow in 6-10 lines, test + clippy summary lines,
the 4 Pictures paths, every decision you could not implement exactly and why, known issues, and the
STUB hooks left for: background environment, character sliding into the lobby environment, particle
burst, sound cue, lobby redesign.
