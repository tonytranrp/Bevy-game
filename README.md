# Bevy game

A 3D first/third-person action game in Rust on **Bevy 0.20.1**, built around the *Crimson Shadow Sentinel*:
an armoured, hooded character split into ~140 rigid parts plus a simulated cloth cape.

The game starts in a **hub / ready screen**: the full character turns on a pedestal while you get
ready. Press **Ready** (Enter / gamepad A), a 3-second countdown runs, a loading screen appears, and you
drop into a first-person test level: walk, look, change the field of view and pause with Esc. The pause
menu can take you back to the hub. The code is laid out in five layers so features can grow without tangling.

### Screen flow

```
Boot loading screen        fonts, character manifests, armour parts, cape cloth, valley scene
                           (the character builds up feet first in 3D while its parts load)
  -> Hub / ready screen      Ready -> countdown 3..2..1   (Esc / B or Cancel stops it)
  -> "Entering the world"  game assets, with the controls as key chips
  -> In game                 Esc -> Pause -> Resume | Main menu (back to the hub) | Quit
```

Every step is an event (`ReadyChanged`, `CountdownTick`, `MatchStarting`, `PlayRequested`,
`LoadingStarted/Finished`, `MenuOpened/Closed`, ...), so UI, sound and later multiplayer can hook in
without touching the rules. The lobby already keeps one ready flag per seat for future multiplayer.

### Loading screens

Both loading screens run from one data file, `assets/config/loading_plan.ron` (embedded at compile time;
schema in `src/sdk/assets/plan.rs`). Each screen is a list of **stages** with a label, a weight (its share
of the bar), `after` dependencies and a failure policy (automatic retries, stall timeout, skippable), plus
a minimum display time and fade times. The runner in `src/logic/loading/` starts stages when their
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
| `cargo run --features dev` | Adds the debug inspector, physics debug drawing and a console log of every game event |
| `cargo run --release --features profiling` | Profiling with Tracy (GUI v0.15.0) |
| `cargo clippy` / `cargo build` | Must pass before every commit |
| `cargo run -p mesh_lod` | Offline mesh tool (stub; for triangle trimming later) |

### Demo controls

| Input | Action |
|---|---|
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
- Queued messages live in `src/events/messages/` (`app`, `loading`, `lobby`, `input`, `player`, `combat`, `world`, `ui`, `settings`);
  instant entity events (`Damage`, `Interacted`, `Footstep`) live in `src/events/triggers/`.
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
├── rust-toolchain.toml        rustc 1.97.1
├── CLAUDE.md                  rules for AI assistants working in this repo
├── src/
│   ├── main.rs                App + DefaultPlugins + the 5 layer plugins (nothing else)
│   ├── utils/                 UtilsPlugin
│   │   ├── math/              (planned) curves, springs, rng, noise
│   │   ├── ecs/               (planned) ECS helpers
│   │   ├── debug/             (planned) gizmos, inspector
│   │   └── diagnostics/       (planned) metrics, frame stats
│   ├── sdk/                   SdkPlugin
│   │   ├── schedule/          sets.rs (GameSet: Input -> Logic -> Presentation), states.rs (AppState, GameState)
│   │   ├── assets/            plan.rs (loading plan), tracking.rs (asset counts), stages.rs (stage operations),
│   │   │                      handles/ (ui, character + CharacterParts, cloth, menu, game), loaders/ (parts_manifest, cloth_spec)
│   │   ├── input/             actions.rs, bindings.rs (gameplay, menu, hub, loading), cursor.rs (mouse lock), devices/
│   │   ├── camera/            layers.rs (render layers), rigs/first_person.rs (world + view-model cameras)
│   │   ├── physics/           (planned) bevy_rapier3d, bevy-tnua
│   │   ├── cloth/             (planned) Rapier soft-body cape: solver/, colliders/
│   │   ├── animation/         (planned) animation graphs
│   │   ├── audio/             (planned) bevy_seedling mixer
│   │   ├── render/            warmup/ (pipeline warm-up probe, off by default); (planned) materials/, post/, vfx
│   │   ├── save/              (planned) dto/, storage/
│   │   └── settings/          accessibility.rs (reduced motion); (planned) graphics, controls
│   ├── events/                EventsPlugin + EventCatalog + register_messages!
│   │   ├── messages/          app, loading, lobby, input, player, combat, world, ui, settings
│   │   └── triggers/          damage, interaction, animation
│   ├── logic/                 LogicPlugin
│   │   ├── state/             app_state.rs (hub -> loading -> game -> hub), pause.rs (pause / resume / quit)
│   │   ├── loading/           stage runner: run, stages, policy, requests (retry / skip), progress, input
│   │   ├── lobby/             ready flags per seat, start countdown
│   │   ├── player/            components, input (actions -> intents), look, movement, fov, view, query (PlayerQuery)
│   │   ├── character/         (planned) rig/, animation/, cape
│   │   ├── combat/            (planned) weapons/
│   │   ├── interaction/       (planned)
│   │   └── rules/             (planned)
│   └── scene/                 ScenePlugin
│       ├── world/             levels/ (hub.rs backdrop, test_level.rs), lighting/lights.rs, props/
│       ├── characters/        player/ (spawn.rs, view_model.rs), sentinel/ (assembly.rs boot build-up, showcase.rs hub turntable)
│       ├── ui/                hud/ (crosshair, controls hint, status), menus/ (hub, pause, loading/: boot, entering_world,
│       │                      progress_bar, checklist, error_panel, veil), theme.rs, widgets/ (button, display_text)
│       ├── vfx/               (planned)
│       └── audio/             (planned)
├── assets/                    the character, split into parts (see below), config/loading_plan.ron
│   ├── Arms/                  48 parts
│   ├── Legs/                  85 parts
│   ├── Body/                  head + torso rebuilt under the cape
│   └── Cape/                  hood, static mantle, Cloth/ (simulation-ready cape + cloth_spec.json)
├── tools/
│   ├── part-viewer/           browser viewer: index.html (all parts), cape.html (cape motion replay)
│   └── mesh_lod/              offline mesh tool crate (meshopt + gltf), not part of the game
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
| Audio | `bevy_seedling` 0.9 (Bevy's own audio is off) | `sdk/audio` |
| Particles, outlines | `bevy_hanabi` 0.20, `bevy_mod_outline` 0.14 | `sdk/render` |
| Random, noise | `bevy_rand` + `bevy_prng`, `fastnoise-lite` | `utils/math` |
| Saves | `serde` + `ron`, `dirs`, `tempfile` | `sdk/save` |
| Debug (dev only) | `bevy-inspector-egui`, `bevy_egui`, `bevy_mod_debugdump` | `utils/debug` |
| Mesh tools (offline) | `meshopt`, `gltf` | `tools/mesh_lod` |

Math comes from Bevy itself (`bevy::math`). Libraries are only used inside `sdk/` (pure math helpers in `utils/`).

## Contributing rules

- One plugin per feature folder; `main.rs` only adds the five layer plugins.
- No `.unwrap()` or panics in systems; use `let ... else { return };`.
- No hard-coded keys outside `sdk/input`, no hard-coded tuning numbers in systems.
- New events: add the type under `src/events/` and register it in `src/events/mod.rs`.
- `cargo clippy` and `cargo build` must pass before committing.
