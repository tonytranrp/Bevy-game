# 03 — First region: Verdant Valley (vertical slice)

The first region proves the whole pipeline (terrain, forest, rocks, paths, water, a huge
structure, the home base, day/night + weather) before any other region is made.
Schematic map: [images/valley_layout.svg](images/valley_layout.svg).

## Layout (1,536 x 1,536 m, north = up, river flows north -> south)

```
 N   ┌──────────────────────────────────────────────────────────┐
     │  peaks / cliffs (region edge)        reservoir lake       │
     │        ▲▲▲            ┌───────────────────────┐           │
     │   pine forest         │       LAKE            │  ridge    │
     │                       └──────────┬────────────┘           │
     │   waterfall ⌇                    █  HYDRO DAM  (TP)        │
     │        \                        ║║  spillway              │
     │   fire-lookout (TP)    river ~~~║║~~~ rapids               │
     │                              ~~~~~~~                       │
     │   mixed forest          ~~~~~~~~~      HOME BASE LAB (TP)  │
     │                   old stone bridge ═╪═   (terrace, view    │
     │   meadow                ~~~~~~~~          to the dam)      │
     │                        ~~~~~~~      village outpost (NPC)  │
     │   boulder field      ~~~~~~~                               │
     │                     ~~~~~~   valley mouth (entry TP)       │
 S   └──────────────────────────────────────────────────────────┘
       TP = teleport point
```

## Zones

| Zone | Size (approx.) | Content |
|---|---|---|
| Valley mouth (south) | 300 x 300 m | Entry teleport pad, gravel road start, signposts, first resource nodes |
| River corridor | 1.3 km long, 15–40 m wide | Gravel banks, rapids, the old stone bridge, fishing spots (wildlife) |
| Home base terrace (east) | 150 x 120 m | Lab, workshop, storage, main teleport pad, lookout deck facing the dam = **lobby vista** |
| Village outpost (south-east) | 120 x 100 m | NPC engineers, small houses, a workshop yard, task board |
| Mixed forest (west) | ~500 x 900 m | Birch/oak/spruce mix, ferns, fallen logs, mushrooms, hiking paths |
| Pine forest + peaks (north-west) | ~600 x 500 m | Dense pines, cliffs, the waterfall, the fire-lookout tower (TP) |
| Meadow + boulder field (south-west) | ~400 x 400 m | Open grass, wildflowers, large mossy boulders, quartz outcrops |
| Dam + reservoir (north/north-east) | dam ~200 m long, lake ~700 x 350 m | The hero structure: crest road, spillway, intake towers, turbine hall, control room, tunnels |
| East ridge | ~300 x 1,200 m | Rocky ridge, viewpoints over the whole valley |

## Paths and roads

- **Gravel service road**: valley mouth -> village -> home base -> dam crest (switchbacks up the
  last 60 m). Generated from splines (see 06).
- **Hiking trails** (dirt, roots, stone steps): through both forests to the waterfall and lookout.
- **River crossings**: the old stone bridge, stepping stones at the rapids, the dam crest.
- Paths are visible from afar (light gravel/dirt colour), so the player reads the route network.

## Water

- **River**: flowing water with flow maps and foam at rapids, depth-tinted, shallow banks.
- **Reservoir lake**: calm surface, reflections of the dam and peaks, depth fade.
- **Waterfall + dam spillway**: particle + mesh VFX (spray, mist), loud ambient sound.

## The dam (hero structure)

- Built by hand in Blender (exact control), kit-based: wall segments, crest railings, spillway gates,
  intake towers, turbine hall interior, control room, stairs/ladders for parkour.
- **States:** broken (dark, water trickling, warning lights) -> repaired (lights on, spillway flowing,
  turbines humming). The state change is the region's big "power on" moment.
- Physics: trimesh colliders; separate interior cells for the turbine hall.

## Gathering and chemistry spots (first pass)

| Resource | Where | Chemistry use |
|---|---|---|
| Fresh water | River, lake | Electrolysis -> hydrogen / oxygen |
| Quartz (silica) | Meadow outcrops, cliffs | Silicon for solar cells (next region) |
| Limestone | Cliffs near the dam | Cement / repair compound for the dam |
| Copper ore | Mine entrance in the north-west cliffs | Wiring for turbines |
| Plants (resin, bark) | Forests | Bio-based binders, early biomass hints |

## What the lobby shows

The home base lookout deck at golden hour: the lab building, the Sentinel on the deck, the river
below, the dam and peaks in the distance. A separate light "vista" scene, same assets.
