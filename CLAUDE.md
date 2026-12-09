# Bevy game

Rust 3D action game on **Bevy 0.20.1**. Toolchain pinned to **rustc 1.97.1** (`rust-toolchain.toml`).
Human-facing overview and full file tree: `README.md`.

## Skills (read first)

Project-local Bevy skills live in `.claude/skills/` (from github.com/chrisgliddon/bevy-skills, MIT).
Load the `bevy` router skill first on any Bevy task; it points to the right sibling skill.
Bevy changes fast: trust the skills and the crate sources in `~/.cargo/registry` over memory of older Bevy
(e.g. `MessageReader` not `EventReader`, `On<Add<T>>` not `On<Add, T>`, `ui_widgets::Button` + `Hovered`/`Pressed`,
`FontSize::Px`, WESL shaders, `DespawnOnExit`, `set_if_different`).

## Architecture: five layers

```
utils  <-  sdk  <-  events  <-  logic  <-  scene        (arrow = "may be imported by")
```

| Layer | Owns | May import |
|---|---|---|
| `src/utils/` | pure helpers, no game rules | Bevy only (+ pure math crates) |
| `src/sdk/` | in-house toolkit: schedule/states, input, camera rigs, physics, cloth, assets, audio, render, save, settings | `utils`; **the only layer that imports third-party game crates** |
| `src/events/` | event TYPES + registration only (no handlers) | `utils`, `sdk` |
| `src/logic/` | game rules; owns gameplay components (player, states, combat...) | `events`, `sdk`, `utils` |
| `src/scene/` | spawning + presentation (level, characters, HUD, menus) | everything below; `logic` never imports `scene` |

- `src/main.rs` only builds the `App`: `DefaultPlugins` + the five layer plugins
  (`UtilsPlugin`, `SdkPlugin`, `EventsPlugin`, `LogicPlugin`, `ScenePlugin`). Nothing else lives in `src/` root.
  Before that it calls `sdk::schedule::task_pools::init_io_task_pool()` (8 MiB IO-thread stacks: asset
  loading overflowed the default 2 MiB on Windows).
- Every folder has a `mod.rs`. A parent plugin adds its children's plugins; one `Plugin` (or `pub fn plugin(app)`)
  per feature module.
- Folders whose `mod.rs` only has a doc comment are planned stubs; fill them when the feature arrives.

## Events

- Queued messages: `src/events/messages/<area>.rs`, `#[derive(Message)]`, read with `MessageReader`.
  Instant events: `src/events/triggers/<area>.rs`, `#[derive(Event/EntityEvent)]`, handled with `On<E>`.
- Naming: `...Requested` = an order, handled by exactly ONE system; past tense (`GamePaused`) = a fact, any reader.
- Register every new message with `register_messages!` in `src/events/mod.rs` (also adds it to `EventCatalog`
  and, with `--features dev`, logs it). Triggers go in `register_triggers!`.
- Per-frame values (move direction, look delta, position) are **components**, never events.
- Handlers go in `logic/` or `scene/`, never in `events/`.
- World areas: `messages/world.rs` (orders `RegionTravelRequested`, `LocalTeleportRequested`, dev cheat
  `RegionUnlockRequested`; facts region load/enter/leave/unlock, teleports, `DayPhaseChanged`, `NewDayStarted`,
  `WeatherChanged`, `WindChanged` on thresholds), `messages/energy.rs` (orders `SiteRepairRequested`,
  `SitePowerOnRequested`, `SiteRefuelRequested`; facts incl. `SitePoweredOn`, `SiteOutputChanged` on bands),
  `messages/chemistry.rs` (orders `GatherRequested`, `RefineRequested`; facts incl. `InventoryChanged`),
  `triggers/world.rs` (`TeleportPadEntered`, `ResourceNodeDepleted`, `ResourceNodeRespawned`). Every refused
  order sends a `...Refused` fact with a reason. Each order's handler is named in its module doc and in
  `logic/world/tests.rs::every_world_order_has_exactly_one_handler`.

## Input

- Library: `bevy_enhanced_input` 0.27 (wrapped in `src/sdk/input/`). Only `sdk/input` names keys/buttons.
- Actions (`sdk/input/actions.rs`) + default bindings (`sdk/input/bindings.rs`, spawned as entities with
  `ActionOf<C>` / `BindingOf`; the old `actions!`/`bindings!` macros are deprecated, don't use them).
- Contexts follow `GameState` via `sync_context_to_state`: `GameplayInput` (on the player) is active while
  `Playing`, `MenuInput` (global) while `Paused`, `HubInput` while `HubIntro::Ready`. `LoadingInput` and
  `TitleInput` (`Continue` bound to `Binding::AnyKey`) are active while their entity exists.
- Gameplay reads actions in `logic/player/input.rs` and writes intents (`MoveIntent` (camera-relative),
  `LookIntent`, `WantsSprint`, `CameraIntent` (zoom, aim, recenter, shoulder)) or requests (`PauseRequested`).
- Mouse lock: set `sdk::input::CursorLock.wanted`; `sdk/input/cursor.rs` applies it, releases on focus loss,
  re-locks only on a click.
- Code outside `sdk` imports the input vocabulary from `sdk::input::prelude` (`Start`, `ActionOf`, `Binding`,
  `Bindings`, the game's contexts/actions, `binding_label`, `CursorLock`), never `bevy_enhanced_input` directly
  (`tests/architecture.rs` enforces it; the one exception is `logic/player/input.rs` until the final pass).
- Rebinding (`sdk/input/rebind.rs`, `apply.rs`; handler `logic/input`): button actions have stable ids
  (`gameplay.jump`, `menu.back`, `hub.ready`, `loading.retry`, ...; table `bindings::button_actions`) and the
  `BindingProfile` resource (action id -> bindings, serde RON, version 1, `validate`). Order
  `RebindRequested { action, binding: "key:KeyF" | "mouse:Right" | "pad:South" | "clear:keyboard_mouse" |
  "clear:gamepad" }` -> `BindingsChanged`, or `RebindRefused { reason }` (unknown action, axis action not
  rebindable yet, bad text, conflict in the same context, last binding of a required action). Action entities
  carry `InputActionId`; newly spawned actions get the active profile. Prompts: `gameplay_prompts(&profile)`,
  `loading_prompts_for(&profile)`; the HUD hint reads the live binding entities. Persisting the profile = final
  pass (`input_bindings` settings section).

## States and pause

- Types in `src/sdk/schedule/states.rs`: `AppState { Boot, MainMenu, LoadingGame, InGame, LoadingRegion }`,
  sub-states `GameState { Playing, Paused }` (only in `InGame`) and `HubIntro { Cinematic, Ready }` (only in
  `MainMenu`), computed state `FrontEnd` (= Boot or MainMenu; scopes the shared front-end elements;
  `ALLOW_SAME_STATE_TRANSITIONS = false` so Boot -> MainMenu keeps them).
- Flow: `Boot` (boot loading screen: fonts, character manifests, armour parts, cape cloth, valley scene)
  -> title moment ("PRESS ANY KEY") -> `MainMenu` + `HubIntro::Cinematic` (~3 s hand-off, no skip) ->
  `HubIntro::Ready` (lobby) -> `LoadingGame` ("Entering the world": `GameAssets`) -> `InGame`;
  pause menu "Main menu" -> `MainMenu` + `HubIntro::Ready` directly (no cinematic).
  Region travel: `InGame` -> `LoadingRegion` ("Entering <region>", screen `EnteringRegion`) -> `InGame`
  (everything scoped to `InGame` and the old region is despawned on the way).
- Front end: title, subtitle, version, the 3D character, camera and background stub are spawned once per
  front-end visit and carried from boot into the lobby. Layouts (`boot.rs`, `hub.rs`) only place
  `HeroSlot` spots; `scene/ui/frontend/` docks the shared elements and plays the clips (Bevy animation graph
  animating driver components, `sdk/animation`); 3D side in `scene/world/frontend/` and
  `scene/characters/sentinel/frontend.rs`. Rules (title input, intro start/finish, watchdog) in
  `logic/frontend/`. All tuning (camera poses, DoF, bloom, visor, timelines) in `assets/config/frontend.ron`
  (embedded, validated in `sdk/assets/frontend/`, invalid -> error resource + instant fallback).
  Messages in `events/messages/frontend.rs`: `ContinueRequested`, `TitleMomentStarted`, `HandoffStarted`,
  keyframe facts `GlowPulse`, `VisorPowerUp`, `HeroDocked`, `HandoffFinished`, orders
  `ParticleBurstRequested` / `SoundCueRequested` (STUB handlers in `scene/vfx`, `scene/audio`).
  Dev-only (`--features dev`) env vars: `SENTINEL_AUTO_CONTINUE_SECS`, `SENTINEL_AUTO_READY_SECS`,
  `SENTINEL_AUTO_RETURN_SECS`, `SENTINEL_REDUCED_MOTION=1` (`logic/frontend/dev.rs`).
- Loading is data-driven: `assets/config/loading_plan.ron` (embedded at compile time, schema in
  `sdk/assets/plan.rs`) lists each screen's stages (label, weight, `after`, failure policy), its min display
  and fade times, its `exit` (`Fade`, or `AwaitContinue` = title moment, Boot only) and the presentation tuning. The runner in `logic/loading` starts stages, tracks real
  per-asset progress (`sdk/assets/tracking.rs`), retries or blocks failed stages and sends
  `LeaveLoadingRequested`; `logic/state/app_state.rs` changes the state. The UI (`scene/ui/menus/loading/`)
  only reads `LoadingProgress` / `LoadingStageState` and sends retry / skip / quit orders.
  Add a stage = a `CollectionKey` variant + an `AssetCollection` in `sdk/assets/handles/` (dispatched in
  `sdk/assets/stages.rs`) + a RON entry.
- Lobby (`logic/lobby`, only in `HubIntro::Ready`): `ReadyToggleRequested` -> `ReadyChanged` -> `AllPlayersReady` + `CountdownStarted`
  -> `CountdownTick` -> `MatchStarting` + `PlayRequested`. Built for several seats (`LobbySlot`), one today.
  Countdown length: `assets/config/lobby.ron` (`LobbyTuning`).
- Notifications: `ShowNotification { text, seconds }` (one handler, `scene/ui/notifications`): a toast stack,
  newest on top, shown in `MainMenu` and `InGame` (also paused), queued during loading screens, real time; text
  cleaned to printable ASCII; limits, fades and layout in `assets/config/ui.ron` (`UiTuning`, also the pause menu
  and HUD text sizes). Menus report `MenuOpened` / `MenuClosed` (`scene/ui/menus::report_closed`).
- Rules in `src/logic/state/`: `app_state.rs` handles Play / Return-to-menu, `pause.rs` handles Pause/Resume/Quit.
- Paused = `Time<Virtual>` paused, gameplay context off, cursor released, HUD hidden, pause menu shown.
- Game systems: `.in_set(GameSet::Input | Logic | Presentation)` (chained, `sdk/schedule/sets.rs`) and
  `.run_if(in_state(GameState::Playing))` when they simulate gameplay. Scope spawned entities with `DespawnOnExit`.
  World rules use `WorldSet::{Clock, Weather, Energy, Chemistry, Travel}` (chained, inside `GameSet::Logic`).

## World: regions, time, energy, chemistry

- Design: `Design/Environment Design/` (01 world, 02 regions, 03 Verdant Valley, 05 living world).
- Data (`sdk/world/`, data + validation only): stable string ids (`ids.rs`: `RegionId`, `TeleportPointId`,
  `SiteId`, `ItemId`, `RecipeId`, `NodeKindId`, `NodeId`, `StationId`, ...; 1-64 of `a-z 0-9 _ -`, first a
  letter; save identities, never rename), `kinds.rs` enums, `RegionScoped` (despawned when the region is left),
  `random.rs` (counter-based draws on `bevy_prng::WyRand`), `validate.rs` (typed error lists; file-existence
  checks separate). Embedded + validated configs (error resource `DataError<T>` + fallback, `embedded.rs`):
  `assets/config/regions.ron` (catalog: regions, manifest path, unlock `Always | SitePowered | RegionUnlocked`,
  entry point, start region), `world_clock.ron`, `weather.ron`, `energy_sites.ron`, `recipes.ron`.
  Region manifests `assets/Regions/<Region>/region.ron` (terrain section, zones, teleport points, energy
  sites, resource nodes, stations, weather odds, latitude, ambience) are assets: loaded + validated by
  `sdk/assets/loaders/region_manifest.rs`. Save DTO: `sdk/save/dto/world.rs` (`WorldSaveV1`, versioned).
- Loading: stages `Collections([RegionCatalog])` then `Collections([RegionManifest])` (`sdk/assets/handles/region.rs`,
  target = `RegionLoadTarget`) on both "Entering the world" (start region) and `EnteringRegion`; `{region}` in a
  headline = `LoadingSubject`. Terrain / foliage / zones stages are disabled extension points in the RON.
- `logic/world`: `CurrentRegion` / `PendingRegion` / `ResumeRegion`, region life cycle (`current.rs`), travel and
  local teleport handlers (`travel.rs`), `UnlockState` + `PointDirectory` (`unlocks.rs`), `persist.rs`
  (`capture` / `restore` <-> `WorldSaveV1`). Logic spawns region data entities on `RegionEntered` (pads,
  `EnergySite`, `ResourceNode`, `RefineStation`); the scene adds visuals and moves the player (`RegionEntered.at`,
  `LocalTeleportCompleted.at`); `TeleportPadEntered` is sent by the scene.
- `logic/time_weather`: `WorldClock` (one clock, `Time<Virtual>`, every crossing reported once), `SunSample`
  (`utils/math/sun_position.rs`), `WeatherState` + `WeatherBlend` (seeded, per-region odds, smooth blends,
  wetness), `WindState`. `logic/energy`: `SiteLedger`, `Broken -> Repairing -> Repaired -> Powered` (no
  `Faulted`), output models in `model.rs`. `logic/chemistry`: `Inventory` (stack limits + job reservations),
  `ResourceNode` + `NodeLedger` (respawn on the clock), `RefineJobs` (timed, run while away).
- Shared test harness: `logic/world/test_support.rs` (`world_app`, `enter_region`, `send`, `drain`).

## Terrain and sky (`sdk/terrain`, `sdk/sky`)

- Terrain: spawn `TerrainDesc::new(asset_server.load("Regions/<R>/terrain/heightmap.r16"))` on a new entity
  (requires `TerrainRoot`; root scale 1, translation/yaw ok; options: size override, layers, textures, holes,
  collider, LOD distances). The build runs on `AsyncComputeTaskPool` (`TerrainSystems` in `Update`): 128-cell chunks
  (`TerrainChunk`), 4 LOD children each (`TerrainLod`, `VisibilityRange`, skirts sized to the worst LOD crack),
  meshes uploaded within a per-frame byte budget, Rapier heightfield (`FIX_INTERNAL_EDGES`, holes = removed
  cells) on the root. Status: `TerrainBuildProgress`, then `TerrainReady` (or `TerrainFailed`). Heights:
  `TerrainQuery` (`height_at`, `normal_at`, `is_inside`, `sample`) = LOD 0 mesh = collider (one cell split,
  `utils/math/heightfield.rs`). Terrain-local space is centred; sample row = +Z, column = +X.
- `.r16` = raw little-endian u16 + sidecar `<file>.r16.ron` (`HeightmapLayout`: samples, size_m, height range),
  or loader settings. Material: `TerrainMaterial` = `ExtendedMaterial<StandardMaterial, TerrainSplatExt>`,
  `assets/shaders/terrain/terrain_splat.wesl` (+ `shaders/common/{noise,triplanar}.wesl`): 8 layers from 2 splat
  maps + albedo/normal/ORM 2D arrays (triplanar on slopes, height blend), or procedural height/slope bands when
  absent. Forward only. Tuning `assets/config/terrain.ron` (`TerrainTuning`: chunking, LOD vertices/distances,
  crossfade (0: dithered LODs looked dotted), skirts, upload budget, tasks in flight, layers).
- Sky: spawn `Sky` (atmosphere one Earth radius below Y = 0, `Sun` with cascaded shadows, `Moon`) and add
  `SkyCamera` to a `Camera3d` (adds `AtmosphereSettings` + `Hdr`, `AtmosphereEnvironmentMapLight`, `Exposure`,
  `AmbientLight`, `DistanceFog`). Drive it with resources `SunState` (elevation/azimuth, north = -Z, east = +X;
  `illuminance_scale`; moon) and `FogBlend` (clear -> haze -> fog). The sun is physical (~100 klx), so sky cameras
  own their exposure (EV100 13.5 day -> -1.5 night). Other cameras stacked on the same window must be `Hdr` too.
  Game cameras need a far plane beyond the region (~2.5 km+). Tuning `assets/config/sky.ron` (`SkyTuning`).
  The game camera gets `SkyCamera` whenever a `Sky` exists (`scene/camera/spawn.rs`); the plain demo level
  has no sky (`scene/world/lighting/lights.rs` lights it).
- `sdk/foliage`, `sdk/water`: planned stubs.
- Dev (`--features dev`, `scene/world/dev/`): `SENTINEL_TERRAIN_TEST=1` (TestRegion terrain + sky in `InGame`,
  render diagnostics + a perf log line every 2 s), `SENTINEL_TIME_OF_DAY=<0..24>`. Camera spots: see Camera.
  E.g. `SENTINEL_AUTO_CONTINUE_SECS=1 SENTINEL_AUTO_READY_SECS=1 SENTINEL_TERRAIN_TEST=1 SENTINEL_CAMERA_SPOT=0
  cargo run --features dev`.

## Camera (`Design/GAME-Camera.md`)

- Third person only. Virtual cameras (`VirtualCamera`: mode + state, priority, enabled, blend-in) are picked by
  the `CameraBrain` on the real camera (highest enabled priority; blends with `blends` from the config; cuts on
  `CameraCutRequested`: springs reset, TAA history reset, short settle). Modes are pure `solve`s
  (`sdk/camera/modes/`, input = `RigInput`), modifiers are pure (`sdk/camera/modifiers/`). Layers:
  `sdk/camera` (data, pure maths, ECS stages in `systems.rs`), `logic/camera` (mode rules, mixed facing,
  travel cuts, order handlers, facts), `scene/camera` (spawn, crosshair, fades, dev tools).
- Sets in `Update` inside `GameSet::Presentation`: `CameraSet::Input -> Targets -> Solve -> Modify -> Collide ->
  Blend -> Apply -> Effects`; all but `Apply` only while `GameState::Playing` (pause freezes the camera).
- REAL: orbit (zoom 1.8-6 m, shoulder L/C/R, pitch limits, auto-recenter), aim (RMB: closer, narrower,
  crosshair, strafe facing), fixed spots, dev free fly (dev, F4); smoothing (critically damped springs),
  Rapier sphere-sweep collision (`sdk/physics::CameraProbe`, groups: `CAMERA_BLOCKER`; plain colliders and the
  terrain block), target-capsule guard, terrain clamp (`TerrainQuery`), shake + impulses, sprint FOV kick.
  STUB (tested pure maths): interaction, authored shot, inspect, cinematic, traversal, framing, photo; look-ahead,
  framing bias, obstruction fade, volumes, wind, self fade (`scene/camera/fade.rs` computes `FadeAlpha` only).
- Mixed facing (`logic/camera/facing.rs`): exploring, the body turns toward its walk direction (walk is
  camera-relative, `MoveBasis`); aiming strafes; the dev free camera locks the body. `PlayerView.eye`/`aim` are
  the game camera's lens and view direction (third person).
- Render: `game_camera(profile)` (`sdk/camera/render.rs`): `Hdr`, `DepthPrepass`, `Msaa::Off`; presets
  Low (SMAA) / Medium / High (default) / Ultra (TAA, occlusion culling, bloom, contact shadows) applied by
  inserting `GameRenderProfile` (an observer swaps the components). Graphics setting / `CameraProfileRequested`.
- Config `assets/config/camera.ron` (`CameraTuning`, embedded, validated, `DataError<CameraTuning>` +
  fallback; dev builds reload it when it changes on disk). Player settings `sdk/settings/camera.rs`
  (`CameraSettings`: look feel, view, comfort, graphics; reduce motion = no shake / FOV kick / wind / auto swing).
- Messages `events/messages/camera.rs`: orders `CameraModeRequested`, `CameraCutRequested`,
  `CameraShakeRequested`, `CameraImpulseRequested`, `CameraProfileRequested` (real), `CameraInteractionRequested`,
  `CinematicRequested`, `CameraPresetRequested`, `PhotoModeRequested` (refused until built); one handler each in
  `logic/camera/orders.rs`. Facts `CameraModeChanged`, `CameraCutHappened`, `CameraBlendFinished`,
  `CameraObstructed`, `CameraRequestRefused { request, reason }` (+ `CameraInteractionFinished`,
  `CinematicFinished` later). Travel (`LocalTeleportCompleted`, `RegionEntered`) -> cut.
- Dev (`--features dev`): `SENTINEL_CAMERA_MODE=<orbit|aim|fixed|dev_free>`, `SENTINEL_CAMERA_SPOT=<n>` (fixed spot
  of `camera.ron` `spots`; `SENTINEL_INSPECTION_SPOT` is an alias), `SENTINEL_CAMERA_PROFILE=<low..ultra>`,
  `SENTINEL_CAMERA_GIZMOS=1` (pivot, wanted/actual lens, sweep + hit, framing box). The egui tuning panel shows
  while paused ("Save to RON" writes `camera.ron`). F4 toggles the free camera.
- Tests: pure + proptest per mode/modifier, headless app tests `logic/camera/tests.rs`, replay goldens
  `src/sdk/camera/golden.rs` vs `tests/camera_golden/*.ron` (`CAMERA_GOLDEN_UPDATE=1` regenerates on purpose).

## Libraries (Cargo.toml)

Verified for Bevy 0.20.1 / rustc 1.97.1 on 2026-12-01. Wrap each in `src/sdk/<area>/`.
- Physics + collision + cloth (Rapier soft bodies): `bevy_rapier3d` 0.37 -> `sdk/physics`, `sdk/cloth`.
  Character controller: `bevy-tnua` + `bevy-tnua-rapier3d`. Input: `bevy_enhanced_input`.
- Assets: `bevy_asset_loader`, `bevy_common_assets` (json/ron), `serde`, `serde_json`, `ron`. Errors: `thiserror`.
  RNG: `bevy_prng` + `rand` (`sdk/world/random.rs`). Noise: `fastnoise-lite` (`utils/math`). Saves: `dirs`.
  Dev feature: `bevy_egui` (camera panel), `tempfile` (atomic RON save). Tests: `proptest`, `tempfile`.
- Planned, NOT dependencies until their system is built (removed 2026-12-08 as unused; re-add with a Bevy 0.20
  check): audio `bevy_seedling` (Bevy's `audio` feature stays OFF; `sdk/audio` is a log-only stub), particles
  `bevy_hanabi` (`sdk/render/vfx.rs` stub), outlines `bevy_mod_outline`, navigation `vleue_navigator`.
- Never add `glam`, `nalgebra`, `parry3d` or `rapier3d` directly: use `bevy::math` and `bevy_rapier3d::{parry, rapier}`.
- Prefer proven crates over custom solvers/math; check crates.io for Bevy 0.20 support before adding one.
- `tools/mesh_lod/` is a separate workspace crate for offline mesh work (planned: meshopt + gltf); not linked into the
  game. Today a stub without dependencies that exits with "not implemented".
- `tools/visor_mask/` (workspace crate, `image`) bakes `assets/Body/textures/Image_0_visor_mask.png` from `Image_0.jpg`;
  rerun `cargo run -p visor_mask` if that texture changes (`cargo test -p visor_mask` checks it).
- `tools/terrain_bake/` (workspace crate, `image` + `fastnoise-lite`, shares `utils/math/{heightfield,noise}.rs`):
  `generate-test` writes `assets/Regions/TestRegion/terrain/` (`heightmap.r16` + sidecar, `normal.png`, `slope.png`,
  `chunk_bounds.ron`; seed fixed, 1537 x 1537, 0..450 m); `bake <Region> [--paths] [--water]` reads
  `terrain/source/heightmap_src.png` (16-bit grey) + `heightmap_src.ron`; road/river steps are planned `HeightModifier`s.
  `*.r16` and `assets/Regions/**/terrain/**/*.png` are Git LFS.

## Assets

- `assets/<Region>/` (Arms, Legs, Body, Cape): glTF parts split from the original model (`Mesh_0`, never modified),
  plus `manifest.json`, `README.md`, `_inspection/` pictures and `<Region>_Separated.blend` (Git LFS).
- Character faces -Y in Blender, character Left = +X. Blender (x,y,z) -> glTF (x, z, -y).
- Cape cloth: `assets/Cape/Cloth/Cape_Mantle_Cloth.gltf` + `cloth_spec.json` (pins, colliders, sim settings).
  COLOR_0 holds pin weights: remove it before rendering or it tints the cape.
- Visor glow mask: `Body/textures/Image_0_visor_mask.png` (linear greyscale, Image_0's UV space) = emissive texture of
  the front-end head clone only (`sdk/assets/handles/visor.rs`, `scene/characters/sentinel/frontend.rs`).

## Rules

- No `.unwrap()` / `expect()` / panics in systems: use `let ... else { return };` or `Result`.
- No hard-coded keys outside `sdk/input`; no hard-coded tuning numbers in systems (use settings components).
- Tuning files: `assets/config/<name>.ron`, embedded with `include_str!` and installed by the one loader
  `sdk::assets::embedded` (`EmbeddedConfig` + `install_config`: own error type, error resource, optional fallback;
  `EmbeddedData` / `DataError<T>` / `install` for world data). Tuning structs need serde, so they live in `sdk`
  (e.g. `sdk/assets/{ui_tuning,lobby_tuning,perf_budget}.rs`), never in `logic`/`scene`.
- `tests/architecture.rs` (`cargo test --test architecture`) guards: layer imports, third-party crates only in
  `src/sdk/` (test code may use `[dev-dependencies]`), no `#![allow]` / module-level `expect(dead_code)` beyond the
  listed legacy ones, `mod.rs` in every folder, no systems in `src/events/`, files <= 600 lines, every
  `...Requested` has a `MessageReader` in `logic`/`scene` or is listed as planned. Its exception lists are exact.
- CI (`.github/workflows/ci.yml`) runs without Git LFS data: a test that needs an LFS binary must skip with
  `utils::testing::lfs_asset_available(path)`.
- Run `cargo clippy` and `cargo build` before committing (`cargo clippy --features dev` for dev-only code).
- First build is slow (~20 min, all crates optimised); later builds are incremental.

## Commands

```
cargo run                        # play the demo
cargo run --features dev         # + camera tuning panel, physics debug, event logging
# perf harness (dev): budget assets/config/perf_budget.ron, writes <target>/perf/<unix secs>/{perf.csv,summary.ron}
SENTINEL_AUTO_CONTINUE_SECS=1 SENTINEL_AUTO_READY_SECS=1 SENTINEL_TERRAIN_TEST=1 SENTINEL_PERF_RUN=1 cargo run --features dev
cargo test --test architecture   # the architecture guard only
cargo run --release --features profiling   # Tracy profiling
cargo run -p mesh_lod            # offline mesh tool (stub)
cargo run -p terrain_bake -- generate-test   # TestRegion terrain files (bake <Region> for real ones)
```
Part viewer: `.claude/launch.json` config `part-viewer` (python http.server on 127.0.0.1:8765),
then `tools/part-viewer/index.html` or `cape.html`.
