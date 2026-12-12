# Phase 2 review (65f4d9f..infra/integration)

Read-only review of the Rust changes merged since 65f4d9f: save game id + slots, settings retries, loading
stall/retry, hub continue, player LOD + shadow proxy + dithered fade, terrain SSE LODs, water, tools/mesh_lod,
tools/terrain_bake procedural. No cargo was run. Each finding was traced end to end in the code (and, where it
matters, in the Bevy 0.20.1 sources in `~/.cargo/registry`).

Checked and found sound (no finding): the crash-safe writer (`sdk/save/storage/file.rs`: staging, gap-aware
rotation, Windows rename/sync), `read_first_valid` / `inspect_slot` owner rules, the autosave guard at write
time, per-slot queueing and the exit flush, v1 -> v2 game-id migration, save validation bounds, settings retry
back-off and `RejectedSections` write-back, input `salvage`, stall-timeout doubling and `retry_unfinished_items`
(Bevy's `reload` keeps the handle's settings), the shadow proxy's light layers (verified against
`bevy_light::check_dir_light_mesh_visibility`), the dither shaders' prepass/colour parity, the per-chunk SSE
formula (`distance = error / (2 tan(fov/2) / H * px)` + half diagonal), the mesh_lod rigid-part bind-space
transform, water depth/thickness maths (reverse-Z, view z negative).

---

## R2-1 Terrain becomes invisible when a splat map does not load (no fallback, not tracked by loading)

- Where: `src/scene/world/regions/ground.rs:26-38` and `:68` (splat maps loaded ad hoc on `RegionEntered`);
  `src/sdk/terrain/material.rs:134-136`, `:169-170` (`SPLAT` flag set and the handles bound as soon as the
  handles exist); `TerrainSplatExt` binds them with `#[texture(101/103)] Option<Handle<Image>>`.
- Severity: medium.
- Why: Bevy's `AsBindGroup` derive returns `AsBindGroupError::RetryNextUpdate` while a `Some(handle)` image is
  not in `RenderAssets<GpuImage>` (`bevy_render_macros-0.20.1/src/as_bind_group.rs:587`). A material that never
  prepares is skipped by the mesh queue, so every terrain chunk (and its shadow) is not drawn. The splat PNGs are
  not part of any loading stage and nothing checks their load state; only a failed *heightmap* leads to
  `TerrainFailed` -> placeholder.
- Failure scenario: `terrain_bake generate-verdant` bakes the heightmap and then fails in `write_splat` (or a
  splat PNG is deleted / damaged / an LFS pointer while the heightmap is real). Entering Verdant Valley: the
  collider is built, the player is placed and walks on an invisible ground, no shadows, no error toast; the
  material retries every frame forever. Even in the good case the whole terrain is invisible for the frames
  between arrival and the decode of both 1537 x 1537 RGBA PNGs.
- Fix: load the splat maps in the region loading stage (e.g. a `RegionTerrainTextures` collection after
  `RegionManifest`, skippable) so they are ready before arrival; and/or in `begin_terrain_builds` wait for the
  splat handles' load state and, on failure, drop them (`splat_maps = [None, None]` -> procedural bands) with a
  `warn!` + toast, the same way a failed heightmap is handled.

## R2-2 Dev runs fill every save slot after four sessions; from then on autosaves never work and toast every 5 min

- Where: `src/logic/save/dev.rs:67` (dev: `continue_pending = false` unless `SENTINEL_CONTINUE=1`, so every dev
  launch is a new `GameId`); `src/logic/save/slots.rs` `autosave_slot` (new game -> first empty slot);
  `src/logic/save/requests.rs:182-191` (`NoFreeSlot` refusal); `src/scene/world/feedback.rs:56-58`, `:111`
  (every `SaveRefused` becomes a toast); `assets/config/save.ron` (`slots: 4`, `autosave_interval_secs: 300`,
  `autosave_on_region_entry: true`).
- Severity: medium (dev workflow; also reachable in release through failed "continue" loads, see R2-3/R2-6).
- Failure scenario: a developer runs `cargo run --features dev` (default data dir, no `SENTINEL_DATA_DIR`) four
  times, each time playing > 5 min or travelling once. Each run is a different game, so each takes the next
  empty slot. From the fifth run on, every autosave is refused with `NoFreeSlot`, nothing is autosaved, and the
  toast "Cannot save slot 0: every slot holds another game" appears every 300 s of play and after every region
  arrival. The refusal also names slot 0 although no slot was chosen. A later release build on the same machine
  "continues" whichever dev game is newest.
- Fix: dev builds should either default `SaveRoot` to a scratch folder or adopt the newest save's id when
  `SENTINEL_CONTINUE` is unset (start at the start region but keep one game id), or let dev autosaves reuse the
  configured slot unguarded. For players: report `NoFreeSlot` once per session (not per interval) and use a
  slot-less text for autosave refusals (e.g. "Autosave off: every slot holds another game").

## R2-3 Play does not wait for the "continue the newest save" decision (race with the slot scan)

- Where: `src/logic/state/app_state.rs:43-47` (waits only on `SaveJobs::is_loading()`), `:25`
  (`handle_flow_requests` is in `GameSet::Logic`, unordered with the save chain in `src/logic/save/mod.rs:47-61`);
  `src/logic/save/slots.rs:143-163` (`continue_latest_save` waits for the scan, then sends `LoadGameRequested`).
- Severity: low.
- Failure scenario: the startup scan (every slot + backups, read and decoded on the IO pool) is still running
  when Play arrives (slow / cloud-synced disk, an antivirus holding files, or dev `SENTINEL_CONTINUE=1` with
  `SENTINEL_AUTO_READY_SECS=1`). `is_loading()` is false, so Play goes to `LoadingGame`; `continue_latest_save`
  only runs in `MainMenu`, and on the next menu visit `gate.arrivals > 0` clears `continue_pending`. The player is
  silently in a new game for the whole session. The same happens if Play and the `LoadGameRequested` land in the
  same frame and `handle_flow_requests` runs before `handle_load_requests` (ambiguous order): the load is then
  accepted, finishes in `LoadingGame`, and is refused `NotNow`. No save is destroyed (autosaves are guarded).
- Fix: treat "continue still pending" as loading: `wants_play = asked && !loading_save && !(continue_pending &&
  state == MainMenu)` (expose it from `SaveSession`), and order `handle_flow_requests` `.after` the save chain
  (e.g. a `SaveSystems` set).

## R2-4 Per-chunk SSE errors are computed on the main thread at region entry (and ignore the chunk's height)

- Where: `src/sdk/terrain/build.rs:189-199` (inside `begin_terrain_builds`, an `Update` system);
  `src/utils/math/heightfield.rs` `lod_interior_error`.
- Severity: low (perf hitch; slightly optimistic hand-over).
- Failure scenario: Verdant Valley = 12 x 12 chunks x 3 coarse LODs x 129 x 129 samples ~ 7.2 M evaluations,
  each with 5 clamped samples and a triangle-split interpolation, on the main thread, in game code built at
  `opt-level = 1` in dev. One long frame right after arrival (estimated 100-300 ms in dev builds), outside the
  loading screen. Separately, the hand-over adds only the horizontal half diagonal (`chunk_cells * spacing /
  sqrt 2`); the chunk origin sits at the middle of its height range, so for steep chunks (100+ m of relief) the
  camera can be up to half the relief closer to the nearest point than assumed and the error exceeds 1 px.
- Fix: compute the three errors in the existing per-chunk build tasks (or bake them into `chunk_bounds.ron` with
  `terrain_bake`) and fill `ranges` when the LOD meshes upload; use the 3D half diagonal (include half the chunk's
  height range).

## R2-5 Water ripples scroll along world +Z, not along the river (and the river UV v is not monotonic)

- Where: `assets/shaders/water/water.wesl:54-56` (`flow_offset = (0, time) * flow.xy` added to `world.xz`);
  `src/sdk/water/material.rs:131` (`flow = (0, flow_m_s, ..)`); `src/sdk/water/mesh.rs:127`
  (`v = along / width_i`).
- Severity: low (visual).
- Failure scenario: any river reach that does not flow towards +Z (south) shows ripples drifting sideways or
  upstream; the mesh comment says UV v exists "so the shader can scroll ripples with the flow", but the shader
  never reads `in.uv`. Verdant Valley's river runs mostly +Z, so it looks right today only by accident. If the
  shader is switched to UV v, `along / width_i` with a width growing from 16 to 35 m makes v go backwards in
  places (`d(along)/w - along * dw / w^2` is about 8/30 - 1100 * 0.2 / 900 near the mouth), stretching ripples.
- Fix: accumulate `v += segment_length / mean_width` per segment in `river_mesh`, and scroll the river ripples in
  (u, v) space (or pass the flow direction per vertex) instead of world z.

## R2-6 The Sentinel LOD path adds textures instead of saving them; the base glb's 153 textures stay resident

- Where: `src/scene/characters/player/lod.rs:178-188` (`StandardMaterial`s built from the LOD glb's own
  `GltfMaterial`s), `:239-243` (base meshes only hidden); assets: `Rig/export/Sentinel_Rig.glb` has 153 glTF
  textures over 9 images (checked from its JSON chunk), `Rig/export/lod/Sentinel_Lod.glb` has 9 more.
- Severity: low (VRAM / load time, not correctness).
- Failure scenario: Bevy decodes and uploads one `Image` per glTF texture (the tool's own `dedupe_materials` doc
  quotes ~2.3 GB of VRAM for the Sentinel export). Hiding the base meshes does not unload the base glb's images,
  so the full base texture set stays on the GPU and the LOD file's 9 textures (46 MB file) are uploaded on top.
  The perf numbers attributed to "player LOD" therefore do not include any texture saving.
- Fix: run `cargo run -p mesh_lod --release -- dedupe` on `Sentinel_Rig.glb` (or point the LOD materials at the
  base glb's deduplicated materials instead of the LOD file's), and consider loading the base glb's meshes only
  for the skeleton (`GltfLoaderSettings` without materials) once LODs are the only visible geometry.

## R2-7 No way to start a new game once any save exists (hub "Continue / New game" not implemented)

- Where: `src/logic/save/slots.rs:11-17` ("UI follow-up"), `:143-163`; no `NewGame` order exists anywhere in
  `src/`.
- Severity: low (known gap; recording it because the brief lists "hub Continue/New game" as merged).
- Failure scenario: in a release build every launch continues the newest save, and "Main menu" -> Play keeps the
  game in memory; a new game only happens when no save exists or the newest one fails to load (which then also
  spends a slot, feeding R2-2).
- Fix: add the hub choice (`NewGameRequested` -> fresh `GameId`, world reset, `continue_pending = false`), or
  confirm the gap is intended for this phase.
