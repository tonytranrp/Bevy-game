# 07 — Asset pipeline

## Terrain

1. **Shape**: make the region's land in a terrain tool (Gaea or World Machine; Blender as a fallback)
   at **1,537 x 1,537 samples = 1 m per sample** over 1,536 m (power-of-two chunks + 1 shared edge).
2. **Export**: 16-bit heightmap (PNG/RAW) + height range in metres, plus erosion/flow/slope masks
   used for splat painting and foliage density.
3. **Splat maps**: 2 RGBA maps = up to 8 material layers (grass, dirt, gravel, rock, moss, sand,
   wet mud, snow/ash per biome), painted on top of the tool's masks.
4. **Game import**: `sdk/terrain` cuts the heightmap into 12 x 12 chunks of 128 m (129 x 129
   vertices) with LOD levels (129 / 65 / 33 / 17 vertices per side), and builds a matching Rapier
   heightfield.

## Structures and props

- **Hero structures** (dam, turbines, labs, plants): modelled in Blender as modular kits, real scale,
  clean topology, 2–3 LODs, lightmap-free PBR materials, exported as glTF with bevy_skein components
  (colliders, interaction points, teleport pads, ladders).
- **Rocks, ground textures, plants**: Poly Haven CC0 scans, re-exported with LODs and KTX2 textures.
- **Meshy props**: generated with the newest Meshy model, then cleaned (retopology or decimation,
  UVs, scale, pivot), re-textured to match the region palette, LODs made. Rejected if they do not
  match the realistic look.
- **Trees**: realistic tree models (Poly Haven / hand-made), 3 mesh LODs + an impostor (pre-rendered
  views on a card) for far distance; vertex colours hold wind weights.

## Placement

- Zones are laid out in Blender on top of an imported low-poly copy of the region terrain, with
  bevy_skein components marking spawn points, teleport points, resource nodes, NPC spots.
- Mass foliage (grass, small plants, forest trees) is **not** placed by hand: a scatter step uses
  density masks (from the terrain tool) + rules (slope, height, distance to paths/water) and writes
  instance lists per chunk.

## Folders (planned)

```
assets/
  config/regions.ron                 region list, unlock chain, teleport points
  Regions/
    VerdantValley/
      region.ron                     manifest: heightmap, splat layers, zones, water, sky defaults
      terrain/heightmap.png          16-bit
      terrain/splat_0.png, splat_1.png
      terrain/masks/*.png            foliage density, wetness...
      scenes/<Zone>.gltf (+ .bin)    hand-placed zones (base, dam, village...)
      foliage/<chunk>.ron            scattered instances per chunk (generated)
      CREDITS.md
      _inspection/                   screenshots, maps
      VerdantValley.blend            layout source (Git LFS)
  Shared/
    foliage/  rocks/  props/  structures/  materials/  textures/   (+ CREDITS.md each)
```

Large binaries (`.blend`, `.glb`, big textures) go through Git LFS (`.gitattributes` already covers
`*.blend` and `*.glb`; add `*.ktx2` and big PNG folders when they appear).

## Naming

- Regions in PascalCase (`VerdantValley`), zones `<Region>_<Zone>` (`VerdantValley_Dam`).
- Assets `<Category>_<Name>_<Variant>` (`Rock_Granite_Boulder_03`, `Tree_Birch_Mature_02`).
- LOD suffixes `_LOD0.._LOD2`, impostor `_Impostor`.

## Credits and licences

Every asset folder has a `CREDITS.md`: name, source URL, licence (CC0 for Poly Haven), author,
Meshy task id for generated assets, date. Nothing without a known licence goes into the repo.
