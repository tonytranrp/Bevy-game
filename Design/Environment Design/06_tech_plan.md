# 06 — Tech plan (Bevy 0.20.1)

Researched 2026-12-03 against the local Bevy 0.20.1 crate sources (`~/.cargo/registry`), the project
skills in `.claude/skills/`, and the crates.io API (versions and their `bevy` dependency on that day).
"Built in" claims were checked in the crate source; crate claims are the crates' own.

## What exists vs what we build

| Topic | Built into Bevy 0.20.1 | Crates that support 0.20 | We build |
|---|---|---|---|
| Terrain | No terrain. `VisibilityRange` = per-entity LOD with crossfade (GPU-checked since 0.19); `ExtendedMaterial` + WESL for a splat material; KTX2/zstd textures | `jackdaw_editor_terrain` 0.20 (part of the very early Jackdaw editor). Others (bevy_heightmap, bevy_clipmap, bevy_mesh_terrain) are on older Bevy | Heightmap import -> 128 m chunks, LOD meshes with seam skirts, splat material, holes (dam, caves), heightfield collider |
| Vegetation | Automatic batching/instancing (GPU preprocessing), `OcclusionCulling` (no baking), `NoCpuCulling`. Meshlets only behind a feature flag and marked experimental | **bevy_grass 0.20.6** (GPU compute grass on heightmaps, density masks, wind, trampling, Rapier); bevy_flora 0.48 (stylised trees, not our look) | Tree LODs + **impostors**, WESL wind sway, a scatter/placement tool |
| Paths / roads | `ForwardDecal`, `ClusteredDecal` (Cargo feature `pbr_clustered_decals`), splines in `bevy_curve` | none found | Spline -> road mesh, terrain flattening along roads, path splat painting |
| Water | `ScreenSpaceReflections` (deferred only), `ScreenSpaceTransmission` (opt-in), parallax-corrected reflection probes | **bevy_water 0.20** (ocean), bevy_simple_water 0.3 (unverified) | Lake + river material (flow maps, depth fade, foam), waterfall/spillway VFX |
| Sky / light / weather | **`Atmosphere`**, `AtmosphereEnvironmentMapLight`, `SunDisk`, `VolumetricFog`/`FogVolume`, `DistanceFog`, light probes, `IrradianceVolume`, `ContactShadows`, cascaded shadows (default 4 cascades, 150 m) | **bevy_hanabi 0.20** (rain, mist, sparks; already a dependency) | Time-of-day driver (sun/moon maths), clouds (port ideas from bevy_weather, which is on 0.19), rain occlusion + wetness, probe setup for a moving sun |
| Large world | f32 is fine at 1.5 km (~0.12 mm steps) when each region is centred on its origin; async `AssetServer`; `RenderAssetBytesPerFrame` throttles GPU uploads | — | Region loading/unloading, chunk streaming inside a region if needed |
| Level authoring | glTF scenes (`WorldAssetRoot`); BSN only as the `bsn!` macro (no `.bsn` files yet) | **bevy_skein 0.7** (Blender 4.2–5.2+ components in glTF), bevy_trenchbroom 0.16 (brush levels, not terrain), Jackdaw 0.20 (very early) | Region manifest (RON) + glTF scene per zone |
| Terrain physics | — | **bevy_rapier3d 0.37**: `Collider::heightfield_with_flags(.., FIX_INTERNAL_EDGES)`, trimesh for structures (already a dependency) | Collider generation in sync with the render mesh |
| Character on terrain | No IK in bevy_animation 0.20 | **bevy-tnua 0.33** (`max_slope`, floating spring for small steps, a `climb` builtin; already a dependency); vleue_navigator / bevy_landmass 0.13 for NPC navigation | Third-person camera rig, two-bone foot IK on uneven ground |

Sources: file paths and crates.io URLs are listed in the research notes kept with this plan's
history (agent report, 2026-12-03); re-check crate versions before adding any dependency.

## Recommended stack

- **Renderer:** forward + depth prepass, `OcclusionCulling`, `Hdr`, TAA. Deferred only if SSR on
  water turns out to be essential (deferred loses MSAA).
- **Sky:** `Atmosphere` + `AtmosphereEnvironmentMapLight` + `SunDisk`; 4 shadow cascades, max
  distance ~300–400 m; `DistanceFog` + atmosphere beyond; `VolumetricFog` only for weather.
- **Terrain:** new `sdk/terrain` (heightmap -> chunks, `VisibilityRange` LODs, splat
  `ExtendedMaterial` over KTX2 texture arrays, Rapier heightfield).
- **Grass:** bevy_grass 0.20.6 behind an `sdk/foliage` wrapper (swap-able if it disappoints).
- **Trees/rocks/props:** hand-picked glTF with LODs, our impostors and WESL wind.
- **Paths:** spline road meshes + decals/splat.
- **Water:** our lake/river material now; bevy_water for the sea when the coast region starts.
- **Weather:** bevy_hanabi rain, our cloud layer.
- **Authoring:** Blender + bevy_skein; each region = heightmap + glTF zone scenes + a RON manifest,
  loaded through the existing `loading_plan.ron` pipeline.

## Code layout (follows the five layers in CLAUDE.md)

| Layer | New modules (planned) |
|---|---|
| `sdk/` | `terrain/` (heightmap, chunks, LOD, splat material, collider), `foliage/` (bevy_grass wrapper, scatter, impostors, wind), `water/`, `sky/` (time of day, atmosphere, weather visuals), `world/` (region manifest types, region asset collections), `camera/rigs/third_person.rs`, `animation/ik.rs` (foot IK) |
| `events/` | `messages/world.rs`: `TeleportRequested`, `RegionLoadStarted`, `RegionEntered`, `RegionUnlocked`, `TeleportPointUnlocked`, `WeatherChanged`, `EnergySiteStateChanged`; per-frame values (time of day, wind) are resources/components, not events |
| `logic/` | `world/` (teleport rules, unlocks, region state), `time_weather/` (world clock, weather simulation), `energy/` (site output from sun/wind/water/tide), `chemistry/` (gathering, refining) |
| `scene/` | `world/regions/<region>/` (spawning + presentation per region), `world/vista/` (lobby vista), `ui/teleport/` (device UI), `vfx/` (rain, spray, steam), `audio/` (ambience) |
| `assets/` | `config/regions.ron` (region list, unlock chain, teleport points), `Regions/<Region>/...` (see 07) |

## Region loading

- A region = one loading screen in `loading_plan.ron` ("Entering Verdant Valley"): stages for
  terrain (heightmap + splat maps), foliage data, zone scenes (glTF), water, ambience.
- Leaving a region despawns everything scoped to it (`DespawnOnExit`) and drops its asset handles.
- Inside a region, all 144 terrain chunks stay loaded (1.5 km is small); only LOD changes with
  distance. Chunk streaming is a later option if memory demands it.

## Lobby vista

A small scene, not the whole region: the home base terrace at full detail + the valley as a
low-poly backdrop (low LOD terrain + impostor forest + the dam) + the same sky system at golden
hour. It replaces today's background stub (`FrontEndBackground` in `scene/world/frontend/stage.rs`).

## Performance budget (RTX 3060 class, 1080p, 60 fps = 16.6 ms)

| GPU item | Budget |
|---|---|
| Shadows (4 cascades) | 3.0 ms |
| Terrain | 1.5 ms |
| Grass + trees + rocks | 4.5 ms |
| Structures + props + characters | 2.5 ms |
| Water | 1.0 ms |
| Sky, fog, volumetrics | 1.5 ms |
| Post (TAA, bloom, tonemap) + UI | 1.5 ms |
| Headroom | 1.1 ms |

CPU main thread under 8 ms. VRAM for the environment under ~5 GB (of 8–12 GB). Measured with
`RenderDiagnosticsPlugin` and Tracy (`--features profiling`) at fixed camera spots per region.

### Measured (2026-12-10, dev perf harness, see `docs/agent_runs/2026-12-09_perf/LOG.md`)

First numbers from `SENTINEL_PERF_RUN=1` (TestRegion, 5 spots, p95 GPU pass times, ablation = frame with - without
the content). Caveats: dev build, 1280 x 720, RTX 4070 Laptop shared with Blender and parallel builds; two runs
differ by up to 2x where nothing changed, so read these as orders of magnitude, not a baseline.

| GPU item | Budget | Measured (p95, range over spots) | Notes |
|---|---|---|---|
| Shadows | 3.0 | 1.0-4.4 | over budget only at the orbit spot with the full-detail body (LOD off) |
| Terrain | 1.5 | 3.7-8.0 (TestRegion), 5.9-10.1 (Verdant Valley) | **worst offender**: the 1 px @ 1440p rule keeps LOD 0 out to ~1.6 km on the eroded 1 m grid (~4.7 M triangles per pass). Shadows now come from lowered LOD 1 proxies (shadow-pass time 4.3-5.3 -> 2.2 ms where rough terrain fills the view, noisy); a 2 px rule or a percentile error metric would cut the visible passes too |
| Characters (player) | 2.5 | 2.4 (LODs) / 3.1 (LODs off) at 4 m | LODs + 5.4 k shadow proxy save ~2 ms of body + shadow at the default camera |
| Sky, fog | 1.5 | 0.8-2.5 | |
| Post + UI | 1.5 | 0.3-1.4 | |
| Grass (bevy_grass) | 4.5 | 0-0.6 (Verdant Valley) | near field only, far grass fades |
| Water | 1.0 | not measured | no ablation group yet |

Next: a release baseline on a quiet machine; terrain shader cost split (main vs prepass vs shadow) and a cheaper
procedural branch (shared noise for all layers).

## Biggest risks (and the answer)

1. **Terrain is ours to build** (LOD seams, splat, holes, collider sync) -> build it first in a
   small spike with tests, before any art.
2. **Dense forests at 60 fps** (no impostor crate, leaf overdraw, shadows) -> tree LOD + impostor
   system early, strict per-zone density budgets, measure from day one.
3. **Shadows over 1.5 km with a moving sun** (cascades reach ~300–400 m, no baked GI) -> distance fog
   + atmosphere for far depth, contact shadows near, probes updated with the sun.
4. **Water quality** (SSR needs deferred; lakes/rivers custom) -> custom material with planar-ish
   tricks and reflection probes; keep forward rendering.
5. **Tooling and Bevy version churn** (no mature 0.20 editor, many crates behind) -> Blender +
   bevy_skein as the editor, wrap every crate in `sdk/` so it can be swapped.
