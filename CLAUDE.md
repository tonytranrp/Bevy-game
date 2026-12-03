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

## Input

- Library: `bevy_enhanced_input` 0.27 (wrapped in `src/sdk/input/`). Only `sdk/input` names keys/buttons.
- Actions (`sdk/input/actions.rs`) + default bindings (`sdk/input/bindings.rs`, spawned as entities with
  `ActionOf<C>` / `BindingOf`; the old `actions!`/`bindings!` macros are deprecated, don't use them).
- Contexts follow `GameState` via `sync_context_to_state`: `GameplayInput` (on the player) is active while
  `Playing`, `MenuInput` (global) while `Paused`, `HubInput` while `HubIntro::Ready`. `LoadingInput` and
  `TitleInput` (`Continue` bound to `Binding::AnyKey`) are active while their entity exists.
- Gameplay reads actions in `logic/player/input.rs` and writes intents (`MoveIntent`, `LookIntent`,
  `WantsSprint`) or requests (`FovStepRequested`, `PauseRequested`).
- Mouse lock: set `sdk::input::CursorLock.wanted`; `sdk/input/cursor.rs` applies it, releases on focus loss,
  re-locks only on a click.

## States and pause

- Types in `src/sdk/schedule/states.rs`: `AppState { Boot, MainMenu, LoadingGame, InGame }`,
  sub-states `GameState { Playing, Paused }` (only in `InGame`) and `HubIntro { Cinematic, Ready }` (only in
  `MainMenu`), computed state `FrontEnd` (= Boot or MainMenu; scopes the shared front-end elements;
  `ALLOW_SAME_STATE_TRANSITIONS = false` so Boot -> MainMenu keeps them).
- Flow: `Boot` (boot loading screen: fonts, character manifests, armour parts, cape cloth, valley scene)
  -> title moment ("PRESS ANY KEY") -> `MainMenu` + `HubIntro::Cinematic` (~3 s hand-off, no skip) ->
  `HubIntro::Ready` (lobby) -> `LoadingGame` ("Entering the world": `GameAssets`) -> `InGame`;
  pause menu "Main menu" -> `MainMenu` + `HubIntro::Ready` directly (no cinematic).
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
- Rules in `src/logic/state/`: `app_state.rs` handles Play / Return-to-menu, `pause.rs` handles Pause/Resume/Quit.
- Paused = `Time<Virtual>` paused, gameplay context off, cursor released, HUD hidden, pause menu shown.
- Game systems: `.in_set(GameSet::Input | Logic | Presentation)` (chained, `sdk/schedule/sets.rs`) and
  `.run_if(in_state(GameState::Playing))` when they simulate gameplay. Scope spawned entities with `DespawnOnExit`.

## Libraries (Cargo.toml)

Verified for Bevy 0.20.1 / rustc 1.97.1 on 2026-12-01. Wrap each in `src/sdk/<area>/`.
- Physics + collision + cloth (Rapier soft bodies): `bevy_rapier3d` 0.37 -> `sdk/physics`, `sdk/cloth`.
  Character controller: `bevy-tnua` + `bevy-tnua-rapier3d`. Input: `bevy_enhanced_input`.
- Assets: `bevy_asset_loader`, `bevy_common_assets` (json/ron), `serde`. Audio: `bevy_seedling` (Bevy `audio`
  feature is OFF). VFX: `bevy_hanabi`. Outline: `bevy_mod_outline`. RNG: `bevy_rand`/`bevy_prng`. Noise: `fastnoise-lite`.
- Never add `glam`, `nalgebra`, `parry3d` or `rapier3d` directly: use `bevy::math` and `bevy_rapier3d::{parry, rapier}`.
- Prefer proven crates over custom solvers/math; check crates.io for Bevy 0.20 support before adding one.
- `tools/mesh_lod/` is a separate workspace crate (meshopt + gltf) for offline mesh work; not linked into the game.
- `tools/visor_mask/` (workspace crate, `image`) bakes `assets/Body/textures/Image_0_visor_mask.png` from `Image_0.jpg`;
  rerun `cargo run -p visor_mask` if that texture changes (`cargo test -p visor_mask` checks it).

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
- Run `cargo clippy` and `cargo build` before committing (`cargo clippy --features dev` for dev-only code).
- First build is slow (~20 min, all crates optimised); later builds are incremental.

## Commands

```
cargo run                        # play the demo
cargo run --features dev         # + inspector, physics debug, event logging
cargo run --release --features profiling   # Tracy profiling
cargo run -p mesh_lod            # offline mesh tool (stub)
```
Part viewer: `.claude/launch.json` config `part-viewer` (python http.server on 127.0.0.1:8765),
then `tools/part-viewer/index.html` or `cape.html`.
