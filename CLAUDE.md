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
  `triggers/world.rs` (`TeleportPadEntered`, `ResourceNodeDepleted`, `ResourceNodeRespawned`),
  `messages/save.rs` (orders `SaveGameRequested`, `AutosaveRequested`, `LoadGameRequested`, `NewGameRequested`; facts `GameSaved`, `GameLoaded`, `NewGameStarted`, `NewGameRefused`,
  `SaveRefused`, `LoadRefused`), `messages/settings.rs` (order `ChangeSettingRequested`; facts `SettingsChanged`,
  `SettingRefused`, `SettingsFileProblem`, `SettingsSaveFailed`). Every refused order sends a `...Refused` fact
  with a reason (`Display` = short player text; `scene/world/feedback.rs` turns them into `ShowNotification`
  toasts). Each order's handler is named in its module doc; `scene/order_handlers_tests.rs` builds the
  whole game headless, walks every schedule's system access and fails unless each `...Requested` in the
  `EventCatalog` has exactly one reader system (planned orders excepted).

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
- Code outside `sdk` imports the input vocabulary from `sdk::input::prelude` (`Start`, `Action`, `ActionEvents`,
  `Actions`, `ActionOf`, `Binding`, `Bindings`, the game's contexts/actions, `binding_label`, `CursorLock`), never
  `bevy_enhanced_input` directly (`tests/architecture.rs` enforces it, no exceptions).
- Rebinding (`sdk/input/rebind.rs`, `apply.rs`; handler `logic/input`): button actions have stable ids
  (`gameplay.jump`, `menu.back`, `hub.ready`, `loading.retry`, ...; table `bindings::button_actions`) and the
  `BindingProfile` resource (action id -> bindings, serde RON, version 1, `validate`). Order
  `RebindRequested { action, binding: "key:KeyF" | "mouse:Right" | "pad:South" | "clear:keyboard_mouse" |
  "clear:gamepad" }` -> `BindingsChanged`, or `RebindRefused { reason }` (unknown action, axis action not
  rebindable yet, bad text, conflict in the same context, last binding of a required action). Action entities
  carry `InputActionId`; newly spawned actions get the active profile. Prompts: `gameplay_prompts(&profile)`,
  `loading_prompts_for(&profile)`; the HUD hint reads the live binding entities. Saved in the settings file as
  section `input_bindings` (`sdk/input/settings.rs`: only actions that differ from the defaults; a bad id or binding
  refuses the section with a warning + `SettingsFileProblem`, defaults stay; loading rebinds live actions).
- Active device: `sdk/input/devices` keeps `ActiveInputDevice` (keyboard/mouse vs gamepad button; sticks ignored);
  `logic/input` sends `InputDeviceChanged` when it switches.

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
  `ParticleBurstRequested` / `SoundCueRequested` (handlers in `scene/vfx` (STUB), `scene/audio` (see Audio)).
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
  checks separate). Embedded + validated configs (error resource `DataError<T>` + fallback, `sdk/assets/embedded.rs`):
  `assets/config/regions.ron` (catalog: regions, manifest path, unlock `Always | SitePowered | RegionUnlocked`,
  entry point, start region, `arrival` = ground clearance + ground wait), `world_clock.ron` (+ moon cycle),
  `weather.ron` (+ `sky`: weather -> fog/dimming maps), `energy_sites.ron`, `recipes.ron`,
  `region_visuals.ron` (placeholder looks, pad sensor, placeholder ground, toast seconds; glow strengths are
  post-exposure screen units: ~1 = a glint, the old thousands flared), `lighting.ron`
  (no-region fallback level + light), `save.ron` (`sdk/save/policy.rs`), `settings.ron` (`sdk/settings/policy.rs`).
  Config TYPES live in `sdk` (serde only in sdk); `scene`/`logic` read the resources.
  Region manifests `assets/Regions/<Region>/region.ron` (terrain section, zones, teleport points, energy
  sites, resource nodes, stations, weather odds, latitude, ambience; terrain options `collider`,
  `lod_distances_m`) are assets: loaded + validated by `sdk/assets/loaders/region_manifest.rs`.
  `RegionGround` (`sdk/world/ground.rs`) marks a region's walkable ground root.
- Loading: stages `Collections([RegionCatalog])` then `Collections([RegionManifest])` (`sdk/assets/handles/region.rs`,
  target = `RegionLoadTarget`) on both "Entering the world" (start region) and `EnteringRegion`; `{region}` in a
  headline = `LoadingSubject`. Then stage kind `TerrainBuild` (`region_terrain` / `terrain`, owner P,
  `sdk/terrain/prebuild.rs`): the region's ground root is spawned with `PrebuiltGround` during the loading screen
  (`GroundPrebuildRequested`, answered by `scene/world/regions/ground.rs::prebuild_ground`), followed through
  `TerrainBuildProgress` (stall timer reset per mesh), done on `TerrainReady` (a failed build completes too:
  placeholder on arrival; no loaded target region, e.g. an invalid catalog skipped into the fallback level =
  nothing to build, done at once; `region_terrain` is skippable); `present_region` reuses that root. Foliage / zones stages are disabled extension points.
- `logic/world`: `CurrentRegion` / `PendingRegion` / `ResumeRegion`, region life cycle (`current.rs`), travel and
  local teleport handlers (`travel.rs`), `UnlockState` + `PointDirectory` (`unlocks.rs`), `persist.rs`
  (`capture` / `restore` <-> `WorldSaveV1`), `placement.rs` (contract C1: `RegionEntered` / `LocalTeleportCompleted`
  / a save's `ArrivalOverride` queue ONE pending placement, sent as `PlacePlayerRequested` once a `Player` exists
  and the region's `RegionGround` has its collider (or after `arrival.ground_wait_secs`), y snapped to the ground
  + clearance; logic never writes the player's transform). `RegionArrivalSet` (OnEnter InGame) for ordering.
  Logic spawns region data entities on `RegionEntered` (pads, `EnergySite`, `ResourceNode`, `RefineStation`).
- Region presentation (`scene/world/regions/`): on `RegionEntered` the terrain root (`TerrainDesc` from the
  manifest, `RegionGround`, `RegionScoped`) and a `Sky`; a failed terrain (heightmap not baked = today's
  Verdant Valley, LFS pointer, bad data) is replaced by the PLACEHOLDER ground (generated heightmap through the
  manifest's content heights, IDW) + `warn!` + toast. PLACEHOLDER visuals (child mesh per data entity, `On<Add<T>>`;
  finish follows `SiteLedger` state / node units / pad unlock). Pad sensor (pure distance + height band with
  re-arm margin) triggers `TeleportPadEntered`. No region at all (e.g. invalid catalog) -> the fallback level
  (`levels/test_level.rs`, `lighting.ron`) + toast.
- `logic/time_weather`: `WorldClock` (one clock, `Time<Virtual>` x `ClockRate`, every crossing reported once),
  `SunSample` (`utils/math/sun_position.rs`), `WeatherState` + `WeatherBlend` (seeded, per-region odds, smooth
  blends, wetness), `WindState`; `sky.rs` drives the sky: `SunState` (sun from `SunSample`, moon from its cycle,
  `illuminance_scale` from cloud cover) and `FogBlend` (haze from cloud + rain, fog from fog density), written
  only on change. Precedence: `TimeOfDayOverride` (dev `SENTINEL_TIME_OF_DAY`) > the clock's time of day, for
  sun, moon and `SunSample`; weather always drives fog and dimming. `logic/energy`: `SiteLedger`, `Broken -> Repairing -> Repaired -> Powered` (no
  `Faulted`), output models in `model.rs`. `logic/chemistry`: `Inventory` (stack limits + job reservations),
  `ResourceNode` + `NodeLedger` (respawn on the clock), `RefineJobs` (timed, run while away).
- Shared test harness: `logic/world/test_support.rs` (`world_app`, `enter_region`, `send`, `drain`).

## Saves and settings (`sdk/save`, `sdk/settings`, `logic/save`, `logic/settings`)

- Storage (`sdk/save/storage/`): envelope = text header (`SENTINELSAVE 1`, kind, payload version, game version,
  payload length, FNV-1a 64 checksum) + RON payload; reads check size, magic, versions, length, checksum, kind ->
  typed `StorageError` (`NotFound`, `Corrupt { reason }`, `UnsupportedVersion { found, supported }`, `Io { kind }`,
  `NoStorage`). Writes (`file.rs`): size limit, `<file>.tmp` + flush + `sync_all` + read-back, stage the current
  file (valid -> `.bak.tmp` + `sync_all`; damaged or newer -> a copy kept as `<file>.corrupt-<n>`, never a backup;
  unreadable -> stop), `std::fs::rename` over the target (Windows: `MoveFileExW(REPLACE_EXISTING)`), folder sync
  (Unix fsync; Windows `FlushFileBuffers` on a folder handle; best effort), THEN rotate `<file>.bak1..N` (a failed
  commit leaves the backups untouched; only the valid run before the first gap shifts, a damaged backup is set
  aside, never moved over a good one). Reads (`read_first_valid`) fall back to the
  newest backup that decodes, never past a newer-version file. Payload migrations: ordered text->text steps
  (`migrate.rs`). Blocking: run on `IoTaskPool`.
- Paths (`paths.rs`): `SaveRoot` = `dirs::data_local_dir()/Sentinel/saves/slot_<n>.sav`, `SettingsRoot` =
  `dirs::config_dir()/Sentinel/settings.ron`; injectable resources (tests use temp folders); dev
  `SENTINEL_DATA_DIR=<folder>` moves both (use a scratch folder under `target/`).
- Game saves (`logic/save`): `SaveGameRequested { slot }` (in `InGame`, also paused) -> exclusive capture in the
  request's frame (`GameSaveV2` = `GameId` + `WorldSaveV1` + player spot; v1 files migrate, their id derived from
  the text) -> write on `IoTaskPool` (a busy slot keeps the newest captured bytes) -> `GameSaved` after the commit;
  `LoadGameRequested` -> read/verify/migrate on `IoTaskPool` -> catalog check -> restore -> in game the saved region
  is re-entered (`PendingRegion` + `LoadingRegion`) and the player goes to the saved spot (`ArrivalOverride`);
  in the menu the next "Entering the world" goes there. One slot is never read and written at once. Saves still
  running at `AppExit` are finished synchronously (`OnAppExitSystems`). Autosaves (`save.ron`): interval of game
  time while playing + each region arrival (not the first of a new game) send `AutosaveRequested`; the slot
  (`logic/save/slots.rs`) is the autosave slot if empty or this game's, else a slot of this game, else the first
  empty one, else `AutosaveRefused { NoFreeSlot }` (slot-less fact; toast once per reason until a save
  succeeds); the write re-checks the owner (`OtherGame`). A new game never
  overwrites or rotates away another game's save. "Play = continue": the first menu visit of a session loads the
  newest save (a refused load tries the next newest) (`SlotDirectory` scan at startup) and Play waits for that decision and load (flow runs after
  `SaveSystems`); dev builds only with `SENTINEL_CONTINUE=1`, otherwise they start a new world under the newest
  save's game id (one slot for all dev runs). The hub shows "Continue: slot <n>" + NEW GAME (`NewGameRequested`, menu only ->
  fresh game id, `persist::reset_new_game`, start region; facts `NewGameStarted` / `NewGameRefused`); an explicit
  new game whose autosave finds every slot taken reuses the oldest save's slot.
- Settings sections (contract C5, `sdk/settings/registry.rs`): implement `SettingsSection` (`KEY`, `VERSION`,
  `Data: Serialize + DeserializeOwned`, `capture`, `validate` (clamp or `Err` -> defaults), `apply`, `set_field`
  via `settings_fields!`, optional `migrate`) and register it with `app.register_settings_section::<S>()`, or
  `app.register_settings_section_with::<S>(apply)` when applying needs a higher layer (e.g. an order message).
  Registered: `camera`, `accessibility` (`sdk/settings/sections.rs`), `graphics` (applied through
  `CameraProfileRequested`, `logic/settings`). The file is plain RON (`persist.rs`): unknown or newer sections are
  preserved verbatim, and so is a known section the loader refuses (defaults live, the stored text written back)
  until the player changes that section; loaded synchronously in the `LoadSettings` schedule (before the first state transition, so
  before the boot screen); a damaged file -> kept as `settings.ron.corrupt-<n>` + `warn!` + `SettingsFileProblem`,
  then the newest good `settings.ron.bak<k>` (rewritten as the main file) or the defaults; a file that exists but
  cannot be read -> defaults and no writes this session. Saved debounced (`settings.ron` policy) with the
  crash-safe writer, compared against the file's own text (no needless writes); a failed write stays pending
  (retried after `retry_secs`, doubling, at most `max_retries` times) and is flushed on exit.
  `ChangeSettingRequested { key: "<section>.<field>", value: <RON literal> }`: one handler (`logic/settings/change.rs`),
  out-of-range values refused (`SettingRefused`), the write then sends `SettingsChanged`.
- Dev (`logic/save/dev.rs`): `SENTINEL_AUTO_SAVE_SLOT=<n>` (+ `SENTINEL_AUTO_SAVE_SECS`, default 5),
  `SENTINEL_AUTO_LOAD_SLOT=<n>` (on the first arrival), `SENTINEL_AUTO_EXIT_SECS=<s>`; every save/load logs a world
  summary line ("dev saves: ...") for comparing runs. `logic/settings/dev.rs`: `SENTINEL_CHANGE_SETTING=<key>=<value>`
  (one `ChangeSettingRequested` on the first frame) and a "dev settings: ..." log at start and after each save.
  `scene/world/dev`: `SENTINEL_SCREENSHOT=<file.png>` (+ `SENTINEL_SCREENSHOT_SECS`) captures the window once after
  the first arrival (no input into the window needed). `scene/ui/menus/pause_dev.rs`:
  `SENTINEL_PAUSE_SCREENSHOT=<file.png>` (+ `_SECS`, `_EXIT=1`) pauses and captures the main, SETTINGS (first tab, its
  page 2, last tab) and SAVE GAME panels as `<stem>_<panel>.png`.
- Pause SETTINGS panel (`scene/ui/menus/pause_settings.rs`): one tab per flat settings section, pages sized to the
  text scale; bools TOGGLE, numbers - / +, choice fields < / > (a section lists them in `SettingsSection::choices`:
  `camera.shoulder`, `graphics.profile`, `graphics.aa_override`); each press = one `ChangeSettingRequested`.

## Terrain and sky (`sdk/terrain`, `sdk/sky`)

- Terrain: spawn `TerrainDesc::new(asset_server.load("Regions/<R>/terrain/heightmap.r16"))` on a new entity
  (requires `TerrainRoot`; root scale 1, translation/yaw ok; options: size override, layers, textures, holes,
  collider, LOD distances). The build runs on `AsyncComputeTaskPool` (`TerrainSystems` in `Update`): 128-cell chunks
  (`TerrainChunk`), 4 LOD children each (`TerrainLod`, `VisibilityRange`, skirts sized to the worst LOD crack;
  with `terrain.ron` `shadow_proxy` they cast no shadows: a `TerrainShadowProxy` child (LOD 1 lowered by its error,
  shadow-only render layer 7, added to directional lights) casts instead),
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
  own their exposure (EV100 14.5 day -> -1.5 night). Other cameras stacked on the same window must be `Hdr` too.
  Game cameras need a far plane beyond the region (~2.5 km+). Tuning `assets/config/sky.ron` (`SkyTuning`).
  The game camera gets `SkyCamera` whenever a `Sky` exists (`scene/camera/spawn.rs`); every region has a sky
  (`scene/world/regions/ground.rs`), driven by the world clock and weather (`logic/time_weather/sky.rs`).
- Water (`sdk/water`): `WaterSurfaces { data }` + a region `water.ron` (lakes: shore polygon + level; rivers:
  centreline x, z, surface, width) -> ear-clipped lake / river ribbon meshes with `WaterMaterial` (WESL
  `assets/shaders/water/water.wesl`: depth-prepass thickness -> colour/alpha, shore foam, scrolling ripples, PBR
  fresnel); look in `assets/config/water.ron`. Spawned by the region scene from the manifest's `terrain.water`.
- Terrain LOD hand-overs are per chunk from each LOD's measured error (`terrain.ron` `screen_error`: 2 px at
  1440p / 60 deg (COORD 2026-12-10), `error_quantile` 1 = largest error or e.g. 0.95;
  `heightfield::lod_interior_error_quantile`, `chunk::chunk_lod_distances`).
- Foliage (`sdk/foliage`, `bevy_grass` 0.20.6): `GrassCover { heightmap, density }` -> one `GrassField` over the
  terrain (normalised R16 copy of the heights, density mask R = density / G = height from `terrain_bake`), preset +
  quality tier + blade colours (matched to the terrain's grass layer) in `assets/config/foliage.ron`. Spawned by the
  region scene from the manifest's
  `terrain.grass_density` (no grass within 8-12 m of a pad, the lake, roads). The sky's `Sun` gets `GrassSun`
  (grass follows the sun, not the moon). Trees / rocks scatter: planned.
- Terrain LOD hand-overs and texture readiness are computed off the main thread / before the build
  (`sdk/terrain/prepare.rs`): a failed splat or array texture is dropped (procedural bands) + toast.
- Dev (`--features dev`, `scene/world/dev/`): `SENTINEL_TERRAIN_TEST=1` ("Entering the world" goes to the test
  region through the normal region path: its terrain + sky; render diagnostics + a perf log line every 2 s),
  `SENTINEL_TIME_OF_DAY=<0..24>` (freezes the sky's time of day, wins over the clock), `SENTINEL_TIME_SCALE=<x>`
  (clock speed), `SENTINEL_UNLOCK_ALL=1` (unlock cheat for every region on the first arrival),
  `SENTINEL_TERRAIN_SSE=<px>[,<quantile>]` and `SENTINEL_GRASS_BLADE=<r,g,b,r,g,b,occlusion>` (override the terrain
  LOD rule / grass blade colours for comparison captures). Camera spots: see Camera.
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

## Player and the Sentinel (`logic/player`, `logic/character`, `sdk/physics`, `sdk/animation`, `scene/characters/player`)

- Two entities: the **player** (`logic::player::Player`: feet + yaw, intents, what the camera follows and
  `PlayerView` reads) and its **physics body** (`PlayerBody(entity)` link; `sdk::physics::controller`:
  bevy-tnua 0.33 floating capsule over Rapier, all rotations locked, own group `PLAYER_BODY`, invisible to
  the camera probe). Rapier + Tnua run in `FixedUpdate` at `controller.ron` `physics.hz` (60);
  `logic/player/body.rs` moves the player to the body interpolated (`overstep_fraction`) minus a smoothed feet
  offset (ground distance while grounded, float height in the air). Facing (`logic/camera/facing.rs`) writes
  the player's yaw; the body never turns.
- Gameplay writes `CharacterCommand` (velocity m/s, jump held / latched press, crouch) in `GameSet::Logic`
  (`logic/player/movement.rs`); the fixed steps feed Tnua and write `CharacterMotion` (grounded, crouching,
  velocity, ground proximity, jump / landing counters). Facts: `MovementModeChanged` (Idle, Walk, Sprint,
  Crouch, Air), `PlayerJumped`, `PlayerLanded` (once each, from the counters). A player without a body walks
  kinematically (headless camera tests).
- `PlacePlayerRequested` (contract C1) has one handler, `logic/player/body.rs::handle_place_requests`
  (`PostUpdate`, before propagation): player transform (yaw only), body teleport, zero velocity / forces, a
  fresh controller, `PlayerPlaced`; unknown entities: `warn!`. After a spawn or a placement the body is held
  still (`SettleHold`) until ground is found below it (async terrain) or `settle.timeout_s`.
- The rigged Sentinel: stage `sentinel_rig` ("Entering the world", `sdk/assets/handles/sentinel_rig.rs`:
  `Rig/export/Sentinel_Rig.glb` + the two leg JSONs, loaded as validated `LegRig` assets by
  `sdk/animation/rig/asset.rs`). `scene/characters/player/spawn.rs` spawns the glTF scene under the player
  (`character.ron` `model`: raised 0.9514 m, turned 180 degrees); `sentinel.rs` binds it on
  `WorldInstanceReady` (missing bones -> error, instance removed, the capsule stays) and builds the graph
  (`sdk/animation/sentinel.rs`: body clips masked off the arms, relaxed arm poses masked to each arm,
  footstep event-only clips). Every clip keys all 100 bones; the clips start at key 1 (1/24 s), so clip time
  is driven by seeks over each loop's keys (no hold frame).
- Blend rule: `sdk/animation/locomotion.rs` (pure; a 1-D blend space over `character.ron` `cycles`, ordered by
  authored speed: slow walk 0.54, walk 1.5, jog 2.46, run 4.0, sprint 6.5 m/s; two neighbours share the weight inside
  each `hand_over_mps`; one shared phase at `speed / blended stride`, capped at the blended `max_rate` (+25 % walks,
  +15 % runs); air with cancelled root drop, landing by impact speed, crouch); cycles with `arms: true` (Loco_*)
  also drive the arms (second node masked to the arms; the relaxed arm pose gets what is left). State in
  `logic/character/animation` (`CharacterAnimation` on the player, + smoothed planar acceleration), applied by
  `scene/characters/player/sentinel.rs`. Strides and contacts measured by `tests/rig_golden/measure_clips.py`.
  `Loco_Walk/Run/Sprint` are authored by `assets/Rig/scripts/author_cycles.py` (headless Blender; README "Locomotion
  cycles"); export with `assets/Rig/scripts/export_rig.py` + `dedupe_glb.py`.
- Rig stages (`PostUpdate` after `AnimationSystems`, before propagation, `RigStage` chain in `rig/follow.rs`):
  `RootHeight` (root height cancel) -> `Lean` (`sdk/animation/secondary.rs`: whole-body lean into acceleration /
  turns about the feet, landing dip) -> `FootIk` (`rig/foot_ik.rs` + pure solver `rig/ik.rs`: a ray per foot via
  `sdk::physics::GroundProbe`, pelvis drops for the lower foot, knee in closed form, hip by Levenberg-Marquardt, ankle by CCD,
  inside the JSON joint ranges, planted soles turned to the ground) -> `Followers` (knee link from the knee through the JSON
  table, helpers = k x source) -> `Gaze` (`sdk/animation/gaze.rs`: the rigid `Body_Head` node turns about its origin
  toward `HeadLook.target`; targets chosen by `logic/character/gaze.rs`: aim > point of interest > camera in front >
  camera looking around > ahead while moving > idle glances). Rig maths ported from
  `tools/part-viewer/leg_rig.html` (`rig/maths.rs`); golden test `rig/golden.rs` vs `tests/rig_golden/leg_cycles.ron`
  (re-extract with `python -I -B tests/rig_golden/extract.py` after a rig export; no LFS needed by tests; the
  fixture's rest translations let `rig/foot_ik_tests.rs` pose the real legs on Rapier slopes).
- Movement (`logic/player/movement.rs`): gaits walk 1.5 (walk toggle `gameplay.walk` / stick tilt < 0.5), run 4.0
  (default), sprint 6.5, crouch 1.6 (`controller.ron`); the command is shaped from the body's actual velocity
  (`shaping`: per-gait acceleration / deceleration, 6 m/s^2 turn limit; Tnua itself tracks it). Fall speed capped at
  `physics.max_fall_speed_mps` + CCD on the body. Doc 06 feel: shaping 22 start / 9 sprint-up / 26 brake / 20 turn
  m/s^2, coyote `min(0.12 s, 0.45 m / speed)` (`CharacterMotion.unsupported_s` -> `CharacterCommand.jump_blocked`),
  jump buffer 0.12 s, stick dead zones 0.15 move / 0.12 + x^2 look, `MoveBasis.hold` keeps the walk basis across
  camera cuts / blends until the stick turns > 8 deg or is released. Traversal (`sdk/physics/traversal.rs` probes +
  `MantleMotion`, rules `logic/player/traversal.rs`, doc 04): walking into a 0.3-0.6 m step steps up, Jump at a
  0.6-1.2 / 1.2-2.2 m ledge mantles low / high (facts `MantleStarted`, `MantleFinished`; `JumpLatch`); landings carry
  `drop_height_m` + `LandingTier` (light landings show only the dip). Climbing (`sdk/physics/climb.rs`: `SurfaceKind`
  tags, `find_climb_surface`, `ClimbMotion` driven in the fixed steps; rules + stamina `logic/player/{climb,stamina}.rs`):
  walls tagged `Rock` / `Ladder` from 65 deg or untagged from 70 deg; walk into one 0.25 s (air: at once), stick moves
  0.8 up / 1.0 side / 1.2 down m/s, exits TopOut (`ClimbOver` mantle), Ground, LetGo (Crouch), JumpOff (Jump),
  Exhausted (0.5 s slip), SurfaceLost; stamina 100, 8/s climbing, 3/s holding, regen 25/s after 1.5 s on the ground.
  Slides (`logic/player/slide.rs`): steeper than `walk.max_slope_deg` for 0.1 s, out below 40 deg for 0.15 s, 8 m/s
  downhill +-2 m/s steer, no jumps. Facts `ClimbStarted`, `ClimbFinished { reason }`, `StaminaDepleted`,
  `StaminaRecovered`, `SlideStarted`, `SlideFinished`; modes `Climb`, `Slide`. Tuning `controller.ron` `climb`,
  `stamina`, `slide`. Footsteps: `scene/characters/player/footsteps.rs` (dust puff
  placeholder per contact, ground-kind hook).
- Self fade: `scene/characters/player/fade.rs` swaps the body's meshes to their dithered twins
  (`sdk/render/materials/dither_fade.rs`, WESL `assets/shaders/character/dither_fade*.wesl`, screen door in colour
  AND depth prepass) while the camera's `FadeAlpha` < 1; the shadow proxy keeps casting. Dev `SENTINEL_FORCE_PLAYER_FADE=<a>`.
- Body LOD (`scene/characters/player/lod.rs`, owner P): levels `LOD0..3` + `Shadow` of
  `assets/Rig/export/lod/Sentinel_Lod.glb` (stage `sentinel_lod`) are skinned to the instance's own joints (by name),
  `VisibilityRange` crossfades (`assets/config/player_lod.ron`: LOD0 80 k tris to 2.5 m, LOD1 28 k to 6 m, LOD2 9 k
  to 15 m, LOD3 4.6 k beyond; shadow proxy 5.4 k, sloppy simplifier), base glb meshes hidden; the shadow proxy is on
  render layer 7 (cameras: 0; shadow-casting lights get 7 added). Regenerate after every rig re-export:
  `cargo run -p mesh_lod --release -- sentinel` (`cargo test -p mesh_lod` fails while stale).
  Dev `SENTINEL_PLAYER_LOD=off|<n>`. Visor glow (doc 07): `player_lod.ron` `visor` puts the visor mask
  (`Body/textures/Image_0_visor_mask.png`) as emissive texture on the LOD materials that use the original head atlas
  (`Material.001`), emissive 4 x red, `emissive_exposure_weight` 0.15.
- Configs (embedded, validated, `DataError<T>` + fallback): `assets/config/controller.ron` (`ControllerTuning`:
  physics rate, capsule, speeds, jump, crouch, settle) and `assets/config/character.ron` (`CharacterTuning`).
- Dev (`--features dev`, `scene/characters/player/dev.rs`): `SENTINEL_AUTOWALK=idle:2,walk:3,sprint:2,jump:1,...`,
  `SENTINEL_PLAYER_AT=<x>,<z>` (place on the terrain), `SENTINEL_SCREENSHOTS=<s>,..` (+ `SENTINEL_SCREENSHOT_DIR`),
  `SENTINEL_EXIT_AFTER_SECS=<s>`, `SENTINEL_CAPSULE_ONLY=1`.
- Tests: `sdk/physics/controller_tests.rs` (settle, acceleration, slopes, steps, jump apex, landing once,
  placement, bumpy heightfield proptest), `logic/player/tests.rs` (C1 handler, facts), rig maths proptests,
  golden, follower ordering, locomotion proptests.

## Audio (`sdk/audio`, `logic/audio`, `scene/audio`; plan `Design/Audio/01_music_and_voice_plan.md`)

- Output: `sdk/audio/backend.rs` adds seedling (cpal) only when a default output device exists; never in unit
  tests (`cfg(test)`, CI has no audio hardware) or with `SENTINEL_AUDIO=off` (then `AudioOutput::Off`, info log,
  the deck keeps its state silently). A failed stream start would be a system error, hence the gate.
- Mixer (`mixer.rs`, seedling `Empty` template): buses `Master <- {Music, Ambience, Sfx, Ui, Vo}` (`VolumeNode` +
  `MixerBus`), `Master` -> peak meter -> limiter (ceiling `audio.ron`, -1.5 dBFS) -> output; pools `MusicDeckPool`
  (-> Music), `UiPool` (-> Ui), seedling's `DefaultPool` / `DynamicBus` (-> Sfx). Bus gains follow
  `AudioSettings` (settings section `audio`: `master music ambience sfx ui vo`, perceptual faders 0..=1).
- Music: `MusicDeck` (`music.rs`): one cue at a time, looped whole, real-time fades (a fade-in waits until the
  sample plays). Order `MusicCueRequested { cue: Option<String>, level, fade_secs }` (handler `scene/audio`).
  Cue files from `assets/config/audio.ron` `music` (first existing file plays). Lobby rules (`logic/audio`):
  Boot = intro level fading in, MainMenu = full, `MatchStarting` / leaving the menu = fade out, "Main menu" from
  pause = fade back in. `assets/Audio/Music/_local/` is git-ignored (bought tracks, public repo): without the
  file the cue is silent + one info log (CI, other machines).
- One-shot cues: `SoundCueRequested` -> `SoundCuePlayer` (Ui pool); silent until `audio.ron` `sound_cues` lists a file.
- Dev (`--features dev`): "dev audio: ..." log line every `dev_log_secs` (deck phase, playing + playhead, fader,
  master peak dBFS).

## Libraries (Cargo.toml)

Verified for Bevy 0.20.1 / rustc 1.97.1 on 2026-12-01. Wrap each in `src/sdk/<area>/`.
- Physics + collision + cloth (Rapier soft bodies): `bevy_rapier3d` 0.37 -> `sdk/physics`, `sdk/cloth`.
  Character controller: `bevy-tnua` + `bevy-tnua-rapier3d`. Input: `bevy_enhanced_input`.
- Assets: `bevy_asset_loader`, `bevy_common_assets` (json/ron), `serde`, `serde_json`, `ron`. Errors: `thiserror`.
  RNG: `bevy_prng` + `rand` (`sdk/world/random.rs`). Noise: `fastnoise-lite` (`utils/math`). Saves: `dirs`.
  Dev feature: `bevy_egui` (camera panel), `tempfile` (atomic RON save). Tests: `proptest`, `tempfile`.
- Audio: `bevy_seedling` 0.9 (the Bevy 0.20 line, Firewheel 0.15; features cpal, ogg, wav, flac) + `firewheel`
  0.15 (only its `peak_meter_node` feature) -> `sdk/audio`. Bevy's own `audio` feature stays OFF.
- Planned, NOT dependencies until their system is built (removed 2026-12-08 as unused; re-add with a Bevy 0.20
  check): particles `bevy_hanabi` (`sdk/render/vfx.rs` stub), outlines `bevy_mod_outline`, navigation
  `vleue_navigator`.
- Never add `glam`, `nalgebra`, `parry3d` or `rapier3d` directly: use `bevy::math` and `bevy_rapier3d::{parry, rapier}`.
- Prefer proven crates over custom solvers/math; check crates.io for Bevy 0.20 support before adding one.
- `tools/mesh_lod/` (workspace crate, `meshopt` + `gltf`): LOD + shadow-proxy generator for skinned glTF
  (`sentinel` = spec `assets/Rig/export/lod/lod_spec.ron`; generic `lod <in> <out> --ratios ..`): rigid parts become
  one-joint skinned parts, identical materials/textures merged, one primitive per material and level, meshopt
  simplification (permissive, absolute error), vertex cache/fetch optimised. Not linked into the game.
- `tools/visor_mask/` (workspace crate, `image`) bakes `assets/Body/textures/Image_0_visor_mask.png` from `Image_0.jpg`;
  rerun `cargo run -p visor_mask` if that texture changes (`cargo test -p visor_mask` checks it).
- `tools/terrain_bake/` (workspace crate, `image` + `fastnoise-lite`, shares `utils/math/{heightfield,noise}.rs`):
  `generate-test` writes `assets/Regions/TestRegion/terrain/` (`heightmap.r16` + sidecar, `normal.png`, `slope.png`,
  `chunk_bounds.ron`; seed fixed, 1537 x 1537, 0..450 m); `bake <Region> [--paths] [--water]` reads
  `terrain/source/heightmap_src.png` (16-bit grey) + `heightmap_src.ron`; road/river steps are planned `HeightModifier`s.
  `generate-verdant` (`src/procedural/`, recipe `assets/Regions/VerdantValley/terrain/source/procedural.ron`): valley
  prior + mountains + lake/dam/river carving + droplet/thermal erosion + pads + graded roads -> source PNG, report
  (`bake_report.ron`: pads, river, roads, lake, walkability, manifest heights, hash), bake, splat maps, `water.ron`.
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
  `src/sdk/` (test code may use `[dev-dependencies]`), no `#![allow]` / module-level `expect(dead_code)` at all (use
  item-level `#[expect(dead_code, reason)]` for deliberate planned API), `mod.rs` in every folder, no systems in
  `src/events/`, files <= 600 lines, every event type sent/read/handled outside `src/events/` or listed as planned.
  Its exception lists are exact. "Exactly one handler per order" is checked on the built game by
  `src/scene/order_handlers_tests.rs` (system access of `Messages<T>`).
- CI (`.github/workflows/ci.yml`) runs without Git LFS data: a test that needs an LFS binary must skip with
  `utils::testing::lfs_asset_available(path)`.
- Run `cargo fmt --all`, `cargo clippy` and `cargo build` before committing (`cargo clippy --features dev` for
  dev-only code). Formatting is `rustfmt.toml` (width 120); CI fails on unformatted files.
- First build is slow (~20 min, all crates optimised); later builds are incremental.

## Commands

```
cargo run                        # play the demo
cargo run --features dev         # + camera tuning panel, physics debug, event logging
# perf harness (dev): budget assets/config/perf_budget.ron, writes <target>/perf/<unix secs>/{perf.csv,summary.ron}
SENTINEL_AUTO_CONTINUE_SECS=1 SENTINEL_AUTO_READY_SECS=1 SENTINEL_TERRAIN_TEST=1 SENTINEL_PERF_RUN=1 cargo run --features dev
cargo test --test architecture   # the architecture guard only
cargo run --release --features profiling   # Tracy profiling
cargo run -p mesh_lod --release -- sentinel   # Sentinel LODs + shadow proxy (after a rig re-export)
cargo run -p terrain_bake -- generate-test   # TestRegion terrain files (bake <Region> for real ones)
```
Part viewer: `.claude/launch.json` config `part-viewer` (python http.server on 127.0.0.1:8765),
then `tools/part-viewer/index.html` or `cape.html`.
