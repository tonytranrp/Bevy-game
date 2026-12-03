# 02 — The regions

Five regions, one biome and one renewable-energy site each. Names are working titles.
Chemistry entries are game ideas grounded in real chemistry, to be tuned by the gameplay design.

## 1. Verdant Valley — hydro (FIRST, home base)

- **Biome:** temperate green river valley: mixed forest (pine, spruce, birch, oak), meadows, mossy
  boulders, rocky cliffs, a river with rapids, a reservoir lake behind the dam.
- **Energy site:** **Hydro dam** (concrete arch/gravity dam, ~200 m long, ~75 m high): crest road,
  spillway, intake towers, turbine hall, control room, maintenance tunnels. Explorable inside.
- **Goal:** repair and restart the dam's turbines.
- **Chemistry:** water electrolysis (H2 + O2), quartz/silica gathering (feeds solar cells later),
  limestone -> cement repair compound, copper ore -> wiring.
- **Landmarks:** home base lab terrace, the dam, a waterfall, an old stone bridge, a fire-lookout
  tower, river rapids.
- Detailed in [03_first_region_verdant_valley.md](03_first_region_verdant_valley.md).

## 2. Gale Ridge & Sunplains — wind + solar

- **Biome:** high grassy ridges and wind-bent shrubs on one side, a dry, sunny plain (semi-arid
  grassland, cracked earth, sparse acacia-like trees) on the other.
- **Energy sites:** **wind farm** on the ridgeline (climbable turbine towers, nacelle interiors) and
  a **solar field** on the plain (rows of panels, inverter station, a concentrated-solar tower as
  the hero landmark).
- **Goal:** raise the turbines and bring the solar field online.
- **Chemistry:** silicon refining for solar cells, rare-earth magnets (neodymium) for generators,
  anti-reflective / anti-dust coatings.
- **Landmarks:** the solar tower, a canyon cut through the ridge, a wind-carved rock arch.

## 3. Ember Caldera — geothermal / volcanic

- **Biome:** dark basalt fields, ash slopes, sulphur-yellow crusts, steaming hot springs, sparse
  hardy plants, a crater lake.
- **Energy site:** **geothermal plant** (wells, steam pipelines across the lava fields, cooling
  towers, turbine building).
- **Goal:** drill/cap the wells and restart the plant.
- **Chemistry:** sulphur and sulphuric acid, lithium-rich brines (batteries), heat-resistant alloys
  and ceramics, scale (mineral deposit) removal.
- **Landmarks:** the crater rim, a geyser field, a lava tube cave.

## 4. Tidebreak Coast — tidal / wave

- **Biome:** sea cliffs, beaches, tide pools, rocky headlands, wind-swept coastal forest, the sea.
- **Energy site:** **tidal barrage / tidal stream turbines** in a narrow channel, plus wave-energy
  converters off the headland; a lighthouse control station.
- **Goal:** restore the barrage and connect the wave farm.
- **Chemistry:** salt/brine and desalination, corrosion-resistant coatings, magnesium from seawater.
- **Landmarks:** the lighthouse, a sea arch, a shipwreck at low tide.
- **Tech note:** needs ocean water (bevy_water 0.20 exists for the sea; see 06).

## 5. Mossgrove Lowlands — biomass / biogas

- **Biome:** wet lowlands: dense old forest, wetlands and reed beds, farm fields, a slow river delta.
- **Energy site:** **biomass/biogas plant** (digesters, gas holders, a wood-chip power station).
- **Goal:** start the digesters and the power station.
- **Chemistry:** fermentation (biogas = methane), biochar, compost chemistry, bio-based plastics.
- **Landmarks:** a giant ancient tree, boardwalks over the wetland, a windmill-era farm.

## Shared across all regions

- A **teleport pad** at the region entry and at each landmark.
- **Resource nodes** (ore veins, plants, water/air sample points) matching the region's chemistry.
- **NPC outpost** with engineers/scientists who give the region's tasks.
- **Wildlife** fitting the biome (see 05).
- The same **day/night + weather system**, with each region's typical weather (valley: mixed
  showers; ridge: windy, clear; caldera: haze/ash; coast: fog and storms; lowlands: mist, rain).
