# 01 — World structure

## Regions instead of one huge map

The world is a set of **regions**. Each region:

- is about **1,536 x 1,536 m** (1.5 km; a multiple of the 128 m terrain chunk, see 06),
- has **one biome** and **one big renewable-energy site** as its landmark and goal,
- is centred on its own origin (0, 0, 0), so float precision is never a problem,
- is loaded on its own (only one region is in memory at a time).

Why: a GTA-sized single map is far beyond a small team. Five dense 1.5 km regions give the feeling
of a large varied world (about 11.8 km² in total) while each one stays small enough to fill with
detail and to run at 60 fps on a mid-range PC.

## Teleport device

- A **player device** (worn on the Sentinel's forearm) opens a full-screen **region map UI**:
  a list/globe of regions (locked ones greyed out with the requirement shown), and inside the
  current region its **teleport points**.
- **Between regions** = a load: the device UI sends `TeleportRequested { region, point }`; the game
  fades into an "Entering <region>" loading screen (the existing data-driven loading pipeline, one
  screen per region), then spawns the player at the chosen point.
- **Inside a region** = instant (or a short effect): unlocked teleport points (pads at landmarks)
  move the player without loading.
- Teleport points are **unlocked by visiting** them on foot (a classic "activate the pad" moment).

## Unlock chain (progression)

Powering a region's energy site unlocks the next region in the device.

```
Verdant Valley (dam)  ──►  Gale Ridge & Sunplains (wind + solar)
                                   │
                                   ▼
Mossgrove Lowlands (biomass)  ◄──  Ember Caldera (geothermal)  ──►  Tidebreak Coast (tidal)
```

Order rationale (tunable later): water/hydro is the most intuitive start; wind + solar need
materials refined in the valley (silicon, magnets); the caldera needs heat-resistant alloys;
the coast needs corrosion-resistant coatings; biomass ties everything together (fermentation,
biogas). Whether Caldera unlocks Coast and Lowlands together, or in a line, is an open question
(see 08).

## Home base

- The **home base lab** sits in the first region (Verdant Valley), on a terrace above the river
  with a view of the dam.
- It holds the **lab** (refining / crafting chemistry), the **workshop** (Sentinel upgrades),
  storage, and the **main teleport pad**.
- **The lobby background is a real view of the base** (same assets, same lighting system), shown
  through a separate "vista" scene: the base area at full detail plus the far valley at low LOD, so
  the lobby does not load the whole region (see 06, "Lobby vista").

## Player perspective

- **Third person** (the current game is first person; a third-person camera rig is planned in
  `sdk/camera/rigs/`), moving like Elden Ring / GTA: walk, sprint, jump, climb ledges and ladders.
- No vehicles. Long distances are covered by local teleport points.

## Scale guide

| Thing | Size |
|---|---|
| Region | 1,536 x 1,536 m, height range about 0–450 m |
| Walk across a region (sprint) | about 4–5 min edge to edge |
| Hydro dam | about 180–250 m long, 60–90 m high |
| Wind turbine | hub height about 80–100 m, blade about 50 m |
| Home base lab | building footprint about 40 x 25 m |
| Sentinel | about 1.9 m tall |
