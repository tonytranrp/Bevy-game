# 04 — Art direction

## Target look

**Realistic PBR**, to match the realistic Sentinel armour: scanned rocks and ground textures,
realistic trees, physically based sky and sun, believable scale. Reference feel: the landscapes of
GTA 6 trailers and Elden Ring's open fields, at a smaller scale. The front end's green theme
(`Design/README.md`) stays for UI; the world itself uses natural colours.

## Per-region palette and mood

| Region | Ground / rock | Vegetation | Signature light |
|---|---|---|---|
| Verdant Valley | grey granite, brown soil, light gravel | deep greens, birch white, moss | golden hour through trees, mist over the river at dawn |
| Gale Ridge & Sunplains | ochre soil, pale limestone | dry yellow grass, olive shrubs | hard midday sun, long shadows at sunset, big skies |
| Ember Caldera | black basalt, red-brown ash, sulphur yellow | sparse grey-green | backlit steam, haze, orange evening |
| Tidebreak Coast | dark wet rock, pale sand | wind-bent pines, sea grass | fog banks, silver overcast, storm light |
| Mossgrove Lowlands | dark peat, mud | lush greens, reeds, giant trees | soft diffuse light, rain, god rays in mist |

## Light and atmosphere

- Physically based sky (`Atmosphere`) with a visible sun disk; the sky also lights the scene
  (environment map from the atmosphere).
- Shadows: sharp near the player (cascaded), terrain far away relies on atmosphere and fog for depth
  (see 06 for limits).
- Distance and aerial fog give depth over 1.5 km; volumetric fog only for weather (mist, rain, steam).
- Night: moonlight + stars, artificial lights at sites (the dam's lights turn on when powered).

## Scale and readability rules

- Real-world scale, 1 unit = 1 m (Sentinel ~1.9 m).
- Paths are lighter than their surroundings; energy sites are visible from most of the region.
- Each zone has one silhouette landmark (dam, waterfall, lookout tower, solar tower...).
- Interactive things (resource nodes, teleport pads, ladders, ledges) share a subtle visual language
  (e.g. a faint leaf-green glint matching the UI theme) so the player learns them once.

## Materials and texel density

- PBR metallic/roughness, KTX2 compressed textures (zstd), mipmaps.
- Target texel density: about **512 px per metre** for things near the player (props, rocks),
  **256 px/m** for terrain splat layers (with detail normal maps up close).
- Terrain: 4–8 splat layers per region (grass, dirt, gravel, rock, moss, sand/wet...), blended by a
  splat map + slope/height rules, with triplanar mapping on cliffs.

## Asset sources

| Source | Used for | Notes |
|---|---|---|
| **Poly Haven** (CC0) | Scanned rocks, ground textures, some trees/plants, HDRIs for look-dev | Free, realistic; credit not required but kept in a credits file |
| **Meshy** (newest model) | Props and variations (crates, pipes, machinery, small structures), filler rocks | Always cleaned, scaled, re-textured, LODs made; never used as-is for hero structures |
| **Blender, by hand** | Hero structures (dam, turbines, labs, plants), modular kits | Exact control, game-ready topology, LODs |

All assets keep a source + licence line in a per-folder `CREDITS.md` (see 07).
