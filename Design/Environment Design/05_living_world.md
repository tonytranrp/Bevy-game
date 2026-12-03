# 05 — Living world: time, weather, energy, gathering, life

## Day/night

- One in-game day = a tunable number of real minutes (e.g. 40 min); can be paused for photo mode.
- The sun follows a real path (azimuth/elevation from time of day and a per-region latitude), the
  moon at night, stars.
- Each region keeps its own clock? **No:** one world clock shared by all regions (teleporting does
  not change the time). Open question if regions should have different time zones (08).

## Weather

- States: clear, cloudy, overcast, light rain, heavy rain/storm, fog/mist, windy. Region-specific
  odds (see 02). Smooth transitions over minutes.
- Visuals: cloud cover, rain particles (bevy_hanabi), wet surfaces (darker, glossier), puddles on
  flat ground, fog density, wind strength on trees/grass.
- Sound: rain, wind, thunder, river louder after rain.

## Weather drives energy (gameplay link)

| Site | Output follows |
|---|---|
| Hydro dam | Reservoir level (rain raises it), demand |
| Wind farm | Wind speed (none in calm, cut-out in storms) |
| Solar field | Sun elevation and cloud cover (zero at night) |
| Geothermal | Steady (a reliable base load) |
| Tidal | The tide cycle (predictable, twice a day) |
| Biomass | Fuel stock gathered/produced by the player |

This makes storage chemistry (hydrogen from electrolysis, batteries from caldera lithium) matter:
store energy when there is plenty, use it when there is none.

## Gathering and refining

- **Resource nodes** in the world: ore veins, crystal outcrops, plants, water and air sample points.
  They respawn over time.
- **Gathering** uses short animations (the Sentinel kneels, scans, chips ore...), and the scanner
  (a chemistry ability) highlights nodes nearby.
- **Refining** happens at the home base lab or a field kit at outposts: reactions turn raw materials
  into products (hydrogen, silicon, magnets, alloys, coatings, biogas...).

## Chemistry abilities (environment hooks)

The environment must offer places for the Sentinel's chemistry abilities, e.g.:
- **Foam/sealant**: patch leaks in pipes and the dam wall (repair points on structures).
- **Catalyst burst**: clear blocked machinery, dissolve mineral scale (caldera wells).
- **Coolant spray**: cross steam vents or cool hot metal (caldera).
- **Scanner**: reveal resource nodes, read water/air quality, find hidden paths.
Exact ability design belongs to a later gameplay design; here we only reserve the world spots.

## Wildlife (ambient, no combat)

| Region | Animals |
|---|---|
| Verdant Valley | deer, birds (songbirds, a hawk), fish in the river, butterflies |
| Gale Ridge & Sunplains | eagles, hares, grasshoppers |
| Ember Caldera | few: lizards, crows |
| Tidebreak Coast | gulls, seals, crabs |
| Mossgrove Lowlands | frogs, herons, dragonflies, wild boar |

Simple behaviours: wander, graze, flee from the player, birds flock overhead. Low cost (few animated
agents near the player, distant ones culled).

## Friendly NPCs

- Engineers and scientists at each region's outpost and energy site.
- They give tasks, explain the chemistry, trade materials, and react when the site powers up.
- They follow simple routines (work spots, walk paths), more detail later.
