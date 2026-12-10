# 08 — Roadmap and open questions

Ordered milestones. Each ends with a checkable exit criterion; none is started yet.

| # | Milestone | Exit criterion |
|---|---|---|
| M0 | **Terrain spike**: `sdk/terrain` with a test heightmap (chunks, LOD, splat, heightfield collider) | 1.5 km test terrain at 60 fps on the target PC, no LOD seams, collider matches the mesh (automated test), unit tests for chunking |
| M1 | **Third-person grey-box**: third-person camera rig, tnua walking/sprint/jump/climb on the Verdant Valley heightmap (grey materials), day/night sky with `Atmosphere` | Walk the whole valley; slopes, steps and ledges feel right; sun moves; profiler capture within budget |
| M2 | **Look-dev slice**: one 300 x 300 m area (home base + river + forest edge) at final quality: splat materials, Poly Haven rocks, tree LODs + impostors, bevy_grass, gravel road, river material | Side-by-side with references; GPU budget table (06) met at 3 fixed camera spots |
| M3 | **Full Verdant Valley**: all zones, scatter tool, paths network, lake, waterfall, the dam (broken state), village, lookout tower | Whole region at budget; every zone screenshot set in `_inspection/` |
| M4 | **Systems**: weather (rain, fog, wind), world clock, energy-site simulation, dam repair -> power on, gathering nodes, home-base lab refining, teleport device UI + local teleport points | Play loop: gather -> refine -> repair dam -> power on -> next region unlocked |
| M5 | **Lobby vista** from the real base assets, replacing the background stub | Lobby shows the real base at golden hour; front-end budget still met |
| M6 | **Second region (Gale Ridge & Sunplains)** made with the same pipeline | Region built faster than the first, pipeline docs updated with what changed |
| M7+ | Ember Caldera, Tidebreak Coast (ocean), Mossgrove Lowlands; wildlife and NPCs pass | One region per milestone |
| A1 (do later) | **Music and voice**: `bevy_seedling` mixer, lobby music in stems, Verdant Valley theme + event cues, first voice lines with the friend's voice actors (plan: `Design/Audio/01_music_and_voice_plan.md`) | Lobby plays its layered piece through boot -> hand-off -> countdown; first voiced lines with subtitles; -24 LUFS over a 30 min capture |

## Open questions (to decide later)

1. Should Ember Caldera unlock Coast and Lowlands together (a branch) or in a line?
2. One shared world clock for all regions, or a time zone per region?
3. Length of an in-game day (e.g. 40 real minutes?) and whether the player can sleep/skip time.
4. Can the player build or place things (e.g. extra solar panels, pipes), or only repair existing sites?
5. Does pollution or damage exist visually in regions before they are powered (dark, dead trees),
   or are regions simply unpowered?
6. Swimming and diving in rivers, lakes and the sea?
7. Interiors: which buildings can be entered (dam turbine hall: yes; village houses?).
8. Photo mode?
9. How many NPCs per region, and do they have voices? (Voice acting with a friend's actors is planned:
   roles, recording spec and consent in `Design/Audio/01_music_and_voice_plan.md` section 4.)
10. A world map in the teleport device: 2D painted map or a 3D overview?

## Images to make next

This plan has one diagram (`images/valley_layout.svg`). Planned pictures, made when the work starts:
- Mood boards per region (reference photos, kept as links + small thumbnails with licences).
- Gaea heightmap previews and slope maps for Verdant Valley.
- Blender grey-box renders of the valley from the home base, the dam and the lookout.
- Look-dev captures from the game (M2) saved to `images/`.
