# Environment design (plan, not implemented)

How the Sentinel's world is built: several realistic 3D regions, each a ~1.5 km biome around one
renewable-energy site, reached with a teleport device. Planned 2026-12-03 from the user's answers;
nothing here is implemented yet.

## Read in this order

| File | What it covers |
|---|---|
| [01_world_structure.md](01_world_structure.md) | Regions, teleport device, unlock chain, home base, lobby link |
| [02_regions.md](02_regions.md) | The five planned regions: biome, energy site, chemistry, landmarks |
| [03_first_region_verdant_valley.md](03_first_region_verdant_valley.md) | The first region in detail (river valley + hydro dam + home base lab) |
| [04_art_direction.md](04_art_direction.md) | Realistic look: palette, light, scale, materials, asset sources |
| [05_living_world.md](05_living_world.md) | Day/night, weather, energy output, gathering, wildlife, NPCs |
| [06_tech_plan.md](06_tech_plan.md) | What Bevy 0.20 gives us, what we build, code layout per layer, performance budget, risks |
| [07_asset_pipeline.md](07_asset_pipeline.md) | Gaea/Blender -> heightmaps, glTF scenes, Poly Haven, Meshy; folders and naming |
| [08_roadmap.md](08_roadmap.md) | Milestones with exit criteria, open questions |
| `images/` | Diagrams. `valley_layout.svg` = schematic map of the first region |

## Decisions (from the user, 2026-12-03)

| Topic | Decision |
|---|---|
| World shape | Several separate regions, each ~1.5 x 1.5 km and one biome; loaded one at a time |
| Getting between regions | A player teleport device with a UI; local teleport points inside a region |
| Biomes | Mixed valley plus several biomes (one per region) |
| First region | Green river valley + hydro dam |
| Home base | A lab base in the first region; the lobby background is a real view of it |
| Energy sites | Hydro dam + river, wind + solar farms, geothermal / volcanic, tidal / wave + biomass |
| Chemistry | Gather + refine materials, use chemistry to power renewables, chemistry abilities for the Sentinel |
| Progression | Powering a region's energy site unlocks the next region in the teleport device |
| Look | Realistic PBR (matches the realistic Sentinel armour) |
| Sky | Dynamic day/night + weather that also drives energy output |
| Moving around | Third person on foot with parkour; local teleport points. No vehicles planned |
| Life | Wildlife and friendly NPCs (engineers, scientists). No enemies planned |
| Terrain | Heightmap from a terrain tool + hand-placed detail |
| Assets | Free CC0 libraries (Poly Haven), Meshy generation, hand-made Blender models |
| Target PC | Mid-range (RTX 3060 class), 1080p, 60 fps |
| Players | Single player only |

## Is it possible?

Yes. Bevy 0.20.1 already has the realistic sky (`Atmosphere`), sun disk, cascaded shadows, distance
and volumetric fog, light probes, decals, occlusion culling, GPU instancing and distance-based LOD
(`VisibilityRange`). What it does not have, and what we build in `src/sdk/`, is: heightmap terrain
with LOD and a splat material, tree LOD/impostors and wind, lake/river water, clouds, world/region
loading and foot IK. Details and sources in [06_tech_plan.md](06_tech_plan.md).
