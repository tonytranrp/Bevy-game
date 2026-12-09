# Bevy game

A 3D first/third-person action game in Rust on **Bevy 0.20.1**, built around the *Crimson Shadow Sentinel*:
an armoured, hooded character split into ~140 rigid parts plus a simulated cloth cape.

The game starts with a **boot loading screen** where the character builds up in 3D. At 100 % a title
moment asks you to **press any key**; a short cinematic then pushes the camera in on the character's
glowing visor and pulls back into the **hub / ready screen**, carrying the title, version and character
along. Press **Ready** (Enter / gamepad A), a 3-second countdown runs, a loading screen appears, and you
drop into a first-person test level: walk, look, change the field of view and pause with Esc. The pause
menu can take you back to the hub. The code is laid out in five layers so features can grow without tangling.

### Screen flow

```
Boot loading screen        fonts, character manifests, armour parts, cape cloth, valley scene
                           (the character builds up feet first in 3D while its parts load)
  -> title moment            loading UI fades, glow pulse, visor powers up, "PRESS ANY KEY"
  -> hand-off cinematic      ~3 s, no skip: push-in on the visor, pull-back into the lobby
  -> Hub / ready screen      Ready -> countdown 3..2..1   (Esc / B or Cancel stops it)
  -> "Entering the world"  game assets, with the controls as key chips
  -> In game                 Esc -> Pause -> Resume | Main menu (back to the hub) | Quit
```

Every step is an event (`ReadyChanged`, `CountdownTick`, `MatchStarting`, `PlayRequested`,
`LoadingStarted/Finished`, `MenuOpened/Closed`, ...), so UI, sound and later multiplayer can hook in
without touching the rules. The lobby already keeps one ready flag per seat for future multiplayer.

### Front end (boot screen -> lobby)

The boot screen and the lobby share one set of elements: the title, the subtitle with its leaf dot,
the version text, the 3D character, the camera and the (stub) background. They are created once and
carried into the lobby; the two layouts only place empty **spots** (`HeroSlot`) for them. The hand-off
is played by Bevy's animation graph: clips built from `assets/config/frontend.ron` (embedded and
validated like the loading plan; schema in `src/sdk/assets/frontend/`) animate small driver values that
move the camera (with depth of field and bloom), power the visor, fade and fly the UI. Keyframes become
messages (`TitleMomentStarted`, `HandoffStarted`, `VisorPowerUp`, `HeroDocked`, `HandoffFinished`, ...).
Only the red eye slits and stripes of the visor glow: a baked mask (`assets/Body/textures/Image_0_visor_mask.png`,
made by `tools/visor_mask`, loaded by the hidden boot stage `visor_glow`) is the emissive texture of the
front-end head; without it the visor simply does not glow.
The lobby becomes interactive when the cinematic ends (`HubIntro::Ready`); coming back from the game
shows everything in place with no cinematic. With *reduced motion* the cinematic is a quick crossfade
(no camera push-in, no pulsing). Particles and sounds are stub hooks for now.

With `cargo run --features dev`, environment variables can drive it without a keyboard (for captures):
`SENTINEL_AUTO_CONTINUE_SECS`, `SENTINEL_AUTO_READY_SECS`, `SENTINEL_AUTO_RETURN_SECS`,
`SENTINEL_REDUCED_MOTION=1`.

### Loading screens

Both loading screens run from one data file, `assets/config/loading_plan.ron` (embedded at compile time;
schema in `src/sdk/assets/plan.rs`). Each screen is a list of **stages** with a label, a weight (its share
of the bar), `after` dependencies and a failure policy (automatic retries, stall timeout, skippable), plus
a minimum display time, fade times and an `exit` (`Fade`, or `AwaitContinue` for the boot title
moment). The runner in `src/logic/loading/` starts stages when their
dependencies are done, counts real loaded files per stage, and sends a message for every step
(`LoadingStageStarted`, `LoadingStageCompleted`, `LoadingStageFailed`, `LoadingFinished`,
`LeaveLoadingRequested`, ...). The UI in `src/scene/ui/menus/loading/` only reads the progress:

- bar and percent (eased, never moving backwards), the running stage's headline, "N / M parts - file";
- a checklist with one icon shape per state (done, running, waiting, skipped, blocked);
- an error panel when a stage is blocked: **Retry** (Enter / A), **Skip** (S / X, only if allowed),
  **Quit** (Esc / B). A skipped stage installs a fallback (for example the built-in font).

The *reduced motion* accessibility setting (`AccessibilitySettings`) turns off easing, spinners and fades.

To add a stage: add a `CollectionKey` variant and an `AssetCollection` in `src/sdk/assets/handles/`
(dispatched in `src/sdk/assets/stages.rs`), then a stage entry in the RON file.

## Quick start

Requirements: Rust via `rustup` (the pinned toolchain **1.97.1** installs automatically from
`rust-toolchain.toml`), Git LFS (for the `.blend` files), and on Windows the MSVC build tools.

```
git lfs install
git clone https://github.com/tonytranrp/Bevy-game.git
cd Bevy-game
cargo run
```

The first build takes about 20 minutes because every library is compiled with optimisations; later builds
are incremental and fast.

| Command | What it does |
|---|---|
| `cargo run` | Play the demo |
| `cargo run --features dev` | Adds the camera tuning panel, physics debug drawing and a console log of every game event |
| `cargo run --release --features profiling` | Profiling with Tracy (GUI v0.15.0) |
| `cargo clippy` / `cargo build` | Must pass before every commit |
| `cargo run -p mesh_lod --release -- sentinel` | Regenerate the Sentinel's LODs + shadow proxy (`assets/Rig/export/lod/`) |
| `cargo run -p visor_mask` | Regenerate the visor glow mask from `Body/textures/Image_0.jpg` (`--check` compares) |

### Demo controls

| Input | Action |
|---|---|
| Any key, click or gamepad button (boot, at 100 %) | Continue to the hub |
| Enter, Space / gamepad A (hub) | Ready / cancel ready |
| Esc / gamepad B (hub) | Cancel ready / countdown |
| W A S D / left stick | Move |
| Mouse / right stick | Look |
| Left Shift / left stick click | Sprint |
| Mouse wheel, Up / Down arrows | Zoom (field of view) |
| Esc / Start | Pause; Esc or **Resume** continues, **Quit** exits |
| Left click | Lock the mouse again (after Alt-Tab) |

The on-screen hint is built from the live key bindings, so it stays correct if bindings change.

## How the code is organised

`src/main.rs` only starts Bevy and five plugins, one per layer. Each layer only uses the layers to its left:

```
utils  <-  sdk  <-  events  <-  logic  <-  scene
```

| Layer | Purpose |
|---|---|
| **utils** | Small helpers with no game rules (math, ECS helpers, debug, diagnostics). |
| **sdk** | Our toolkit: system order and states, input, cameras, physics, cloth, assets, audio, rendering, saves, settings. The **only** place outside libraries are used, so swapping a library only touches `sdk`. |
| **events** | The game's event types and their registry. No logic here. |
| **logic** | Game rules and gameplay components: states and pause, the player, later combat and AI. |
| **scene** | What you see: the level, characters, HUD and menus. |

### How input flows

```
keyboard / mouse / gamepad
  -> bindings   (sdk/input/bindings.rs: W -> Move, Esc -> Pause ...; rebindable)
  -> actions    (sdk/input/actions.rs: Move, Look, Sprint, Zoom, Pause, MenuBack)
  -> intents    (logic/player/input.rs: MoveIntent, LookIntent, WantsSprint on the player)
     or events  (PauseRequested, FovStepRequested ...)
  -> rules      (logic/player: look, movement, fov; logic/state: pause)
  -> screen     (scene: cameras, HUD, pause menu)
```

Only `sdk/input` knows about keys. Gameplay reads actions and intents, so AI, replays or networking can
drive the same player later.

### Events

- **Requests** (`PauseRequested`, `FovStepRequested`): orders, each handled by exactly one system.
- **Facts** (`GamePaused`, `PlayerSpawned`, `MovementModeChanged`): anything may listen.
- Queued messages live in `src/events/messages/` (`app`, `loading`, `frontend`, `lobby`, `input`, `player`, `combat`, `world`, `ui`, `settings`);
  instant entity events (`Damage`, `Footstep`, the front-end clip keyframes) live in `src/events/triggers/`.
- All of them are registered in `src/events/mod.rs`, which also keeps an `EventCatalog` and, with
  `--features dev`, prints every event as it happens.
- Values that change every frame (position, move direction) are components, not events.

### Pausing

| | Playing | Paused |
|---|---|---|
| Mouse | locked and hidden | free |
| Gameplay input | on | off (nothing queues up) |
| Game time (movement, physics, cloth, animation) | runs | frozen |
| HUD | crosshair, status, controls hint | hidden; pause menu shown |
| UI, settings, saving, quitting | work | work |

Losing window focus (Alt-Tab) pauses automatically.

## File tree

```
Bevy game/
├── Cargo.toml                 dependencies (all verified for Bevy 0.20.1) + workspace
├── .github/workflows/ci.yml   clippy + tests (default and dev), tools; checks out without Git LFS
├── tests/architecture.rs      architecture guard (layers, crates, lint suppressions, folders, file size, unused events)
├── rust-toolchain.toml        rustc 1.97.1
├── CLAUDE.md                  rules for AI assistants working in this repo
├── src/
│   ├── main.rs                App + DefaultPlugins + the 5 layer plugins (nothing else)
│   ├── utils/                 UtilsPlugin
│   │   ├── math/              (planned) curves, springs, rng, noise
│   │   ├── ecs/               (planned) ECS helpers
│   │   ├── debug/             (planned) gizmos, inspector
│   │   ├── diagnostics/       stats.rs (percentiles), budget.rs (PASS / FAIL / N/A verdicts) for the perf harness
│   │   └── testing.rs         test helpers (assert_exact_eq!, Git LFS pointer detection)
│   ├── sdk/                   SdkPlugin
│   │   ├── schedule/          sets.rs (GameSet: Input -> Logic -> Presentation), states.rs (AppState, GameState,
│   │   │                      HubIntro, FrontEnd)
│   │   ├── assets/            embedded.rs (the one embedded-config loader), plan.rs + plan_validate.rs (loading plan),
│   │   │                      ui_tuning.rs, lobby_tuning.rs, perf_budget.rs, frontend/ (frontend.ron schema + validation),
│   │   │                      tracking.rs (asset counts), stages.rs (stage operations),
│   │   │                      handles/ (ui, character + CharacterParts, cloth, menu, game, visor mask), loaders/ (parts_manifest, cloth_spec)
│   │   ├── input/             actions.rs, bindings.rs (gameplay, menu, hub, loading), cursor.rs (mouse lock), devices/ (active device),
│   │   │                      prelude.rs (input vocabulary for other layers), rebind.rs + apply.rs (BindingProfile), settings.rs (input_bindings section)
│   │   ├── camera/            layers.rs (render layers), rigs/first_person.rs (world + view-model cameras)
│   │   ├── physics/           (planned) bevy_rapier3d, bevy-tnua
│   │   ├── cloth/             (planned) Rapier soft-body cape: solver/, colliders/
│   │   ├── animation/         timeline.rs (eased keyframe tracks), channel.rs (driver fields as AnimatableProperty)
│   │   ├── audio/             cues.rs (sound cue STUB); (planned, not a dependency yet) bevy_seedling mixer
│   │   ├── render/            warmup/ (pipeline warm-up probe, off by default), vfx.rs (particle STUB); (planned) materials/, post/
│   │   ├── save/              dto/ (WorldSaveV1, GameSaveV1), storage/ (envelope + FNV-1a checksum, atomic writes,
│   │   │                      backups, migrations, SaveRoot/SettingsRoot), policy.rs (save.ron)
│   │   └── settings/          accessibility.rs, camera.rs, registry.rs (settings sections), sections.rs (camera,
│   │                          accessibility, graphics), persist.rs (settings.ron file), policy.rs
│   ├── events/                EventsPlugin + EventCatalog + register_messages!
│   │   ├── messages/          app, loading, frontend, lobby, input, player, combat, world, ui, settings, save
│   │   └── triggers/          damage, interaction, animation, frontend (clip keyframes)
│   ├── logic/                 LogicPlugin
│   │   ├── state/             app_state.rs (hub -> loading -> game -> hub), pause.rs (pause / resume / quit)
│   │   ├── loading/           stage runner: run, stages, policy, requests (retry / skip), progress, input
│   │   ├── frontend/          title input (any key), lobby intro (cinematic start/finish, watchdog), dev automation
│   │   ├── lobby/             ready flags per seat, start countdown (lobby.ron)
│   │   ├── input/             the RebindRequested handler
│   │   ├── world/             regions, travel, unlocks, persist, placement (PlacePlayerRequested), grounding
│   │   ├── time_weather/      world clock, sun, weather, wind, sky (clock + weather -> SunState / FogBlend)
│   │   ├── save/              save / load orders, IO jobs, autosave
│   │   ├── settings/          settings file load (startup), debounced writes, ChangeSettingRequested
│   │   ├── player/            components, input (actions -> intents), look, movement, fov, view, query (PlayerQuery)
│   │   ├── character/         (planned) rig/, animation/, cape
│   │   ├── combat/            (planned) weapons/
│   │   ├── interaction/       (planned)
│   │   └── rules/             (planned)
│   └── scene/                 ScenePlugin
│       ├── world/             frontend/ (front-end camera, lights, background stub), levels/ (hub.rs pedestal,
│       │                      test_level.rs no-region fallback), lighting/lights.rs, props/, regions/ (ground +
│       │                      placeholder ground, sky, placeholder visuals, pad sensor), feedback.rs (toasts)
│       ├── characters/        player/ (spawn.rs, view_model.rs), sentinel/ (frontend.rs shared character + visor,
│       │                      assembly.rs boot build-up)
│       ├── ui/                frontend/ (shared elements, spots, hand-off clips), hud/ (crosshair, controls hint, status),
│       │                      menus/ (hub, pause, loading/: boot, entering_world, progress_bar, checklist, error_panel,
│       │                      veil), notifications/ (toast stack), theme.rs, widgets/ (button, display_text, fade)
│       ├── diagnostics/       (dev) perf harness: SENTINEL_PERF_RUN=1
│       ├── vfx/               particle burst handler (STUB effect)
│       └── audio/             sound cue handler (STUB sound)
├── assets/                    the character, split into parts (see below), config/loading_plan.ron + frontend.ron
│   ├── Arms/                  48 parts
│   ├── Legs/                  85 parts
│   ├── Body/                  head + torso rebuilt under the cape
│   └── Cape/                  hood, static mantle, Cloth/ (simulation-ready cape + cloth_spec.json)
├── tools/
│   ├── part-viewer/           browser viewer: index.html (all parts), cape.html (cape motion replay)
│   ├── mesh_lod/              offline LOD + shadow-proxy generator for skinned glTF (meshopt), not part of the game
│   └── visor_mask/            offline generator of the visor glow mask (see its README), not part of the game
└── .claude/
    ├── skills/                Bevy 0.20 coding guides used by Claude Code
    └── launch.json            dev servers (part viewer)
```

Folders marked *(planned)* exist with a short `mod.rs` describing what goes there.

## The character assets

The original model (`Mesh_0`, a Meshy AI export) is never modified. Each region is cut out of it along the
real armour plate seams:

- `assets/<Region>/` holds one glTF per part (with shared textures), `manifest.json` (part list, pivots,
  what each part moves with), `README.md` (how it was made and measured), `_inspection/` (check pictures)
  and `<Region>_Separated.blend` (stored with **Git LFS**).
- Orientation: the character faces **-Y** in Blender; the character's **left is +X**.
  Blender (x, y, z) becomes glTF/Bevy (x, z, -y).
- **Cape:** `assets/Cape/Cloth/Cape_Mantle_Cloth.gltf` (4,184 cloth points) and `cloth_spec.json`
  (pinned points, 20 sphere + 24 convex-hull colliders, tested simulation settings). Its vertex colour
  holds the pin weights, not a tint.

## Part viewer

```
python -m http.server 8765 --bind 127.0.0.1
```
Then open `http://127.0.0.1:8765/tools/part-viewer/index.html` (explode, isolate and inspect every part)
or `.../cape.html` (replay of the Blender cloth tests). The cape replay data in `tools/part-viewer/cape_motion/`
is generated and not committed.

## Libraries

| Area | Crate | Wrapped in |
|---|---|---|
| Physics, collision, cloth | `bevy_rapier3d` 0.37 | `sdk/physics`, `sdk/cloth` |
| Character controller | `bevy-tnua` 0.33 + `bevy-tnua-rapier3d` | `sdk/physics` |
| Input | `bevy_enhanced_input` 0.27 | `sdk/input` |
| Assets / data files | `bevy_asset_loader` 0.28, `bevy_common_assets` 0.18, `serde`, `ron` | `sdk/assets` |
| Audio | planned: `bevy_seedling` (not a dependency yet; Bevy's own audio is off) | `sdk/audio` (stub) |
| Particles, outlines | planned: `bevy_hanabi`, `bevy_mod_outline` (not dependencies yet) | `sdk/render` (stub) |
| Random, noise | `bevy_prng` + `rand`, `fastnoise-lite` | `sdk/world`, `utils/math` |
| Saves | `serde` + `ron`, `dirs` | `sdk/save` |
| Debug (dev only) | `bevy_egui` (camera panel), `tempfile` | `sdk/camera` |
| Mesh tools (offline) | `meshopt`, `gltf` | `tools/mesh_lod` |

Math comes from Bevy itself (`bevy::math`). Libraries are only used inside `sdk/` (pure math helpers in `utils/`).

## Contributing rules

- One plugin per feature folder; `main.rs` only adds the five layer plugins.
- No `.unwrap()` or panics in systems; use `let ... else { return };`.
- No hard-coded keys outside `sdk/input`, no hard-coded tuning numbers in systems.
- New events: add the type under `src/events/` and register it in `src/events/mod.rs`.
- `cargo clippy` and `cargo build` must pass before committing.
