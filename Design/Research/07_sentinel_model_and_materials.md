# 07 - The Sentinel model: topology, LODs, materials, visor, texel density, baking

Research input for the next pass on the player model (`assets/Rig/Sentinel_Rig.blend` -> `export/Sentinel_Rig.glb`,
`tools/mesh_lod` -> `export/lod/Sentinel_Lod.glb`, `assets/config/player_lod.ron`, the visor mask in
`assets/Body/textures/`). It turns published practice into numbers for this model and this camera. It does not cover
animation (docs 01, 04, 05) or terrain (doc 03).

Tags: **[R]** = from a cited source (URL inline), **[D]** = derived here (arithmetic shown), **[T]** = tuning proposal,
**[repo]** = measured in this repository.

## 0. Where the model stands today [repo]

- Source export `Sentinel_Rig.glb`: **2,510,060 triangles**, 3,158,376 vertices (1.26 vertices per triangle: the
  Meshy-derived mesh is fragmented, one 38 k-triangle group is pure triangle soup), 167 meshes / 306 primitives,
  53 materials, 153 textures (`docs/agent_runs/2026-12-09_perf/LOG.md`).
- LOD file (meshopt, merged to 5 primitives / 5 materials): LOD0 501,768 tris (0.84 mm error), LOD1 150,600 (1.12 mm),
  LOD2 50,198 (2.36 mm), LOD3 15,057 (10.9 mm), Shadow 25,067; switches at 2.2 / 5 / 20 m chosen so the geometric error
  stays under ~0.5 px at 1080p and 60 deg vertical FOV (`player_lod.ron`).
- Head 58,832 and torso 368,992 triangles after the v7 armour pass; new texture sets 512^2 (head) and 1024^2 (torso)
  next to the original 2048^2 atlas `Image_0.jpg`; the torso seam still shows a 4.14x texel-density jump
  (`assets/Body/README.md`).
- Rig decision (2026-12-04): hard parts rigid, plates in a band around each leg joint skin-weighted with half-angle
  helper bones; the arms (v3) are rigid with rebuilt surface-of-revolution hinges (`assets/Rig/README.md`).
- Bevy 0.20 skins with **linear blend skinning, 4 weights per vertex** (`bevy_pbr-0.20.1/.../skinning.wesl`: a
  weighted sum of four joint matrices) [repo].

---

## 1. Topology for deformation on hard-surface armour

### 1.1 Rigid parts vs skinned bands

Hard-surface ("mechanical") rigging moves parts without deforming them: each part follows one bone, either by bone
parenting or by a single vertex group at weight 1.0 [R]
(https://mersus-technologies.gitbook.io/mersus-knowledgebase/mersus-knowledgebase/creative-development/workflow/hard-surface-rigging).
Maya documents rigid skinning (one influence per vertex) as the standard for robots, vehicles and armour pieces [R]
(https://help.autodesk.com/cloudhelp/2025/ENU/Maya-CharacterAnimation/files/GUID-30415E88-797A-424E-95C5-8EDC79B25614.htm).
Practitioners split robot regions by intended behaviour: plates that keep their shape while following a joint (rigid
weights or bone parenting), connectors that must bend across a joint (skinned across the bones), fingers with their
own hand rig [R] (https://zenn.dev/martina/articles/766d14139d226c). In a game engine one skinned object with rigid
weights is usually cheaper than many bone-parented objects because each object costs a draw call [R]
(https://blender.stackexchange.com/questions/285026/robot-rigging-join-parent-bone-or-parent-to-empty-group). The repo's
LOD file already merges everything into 5 primitives, so the runtime cost question is settled: author rigid parts as
weight-1.0 islands of one skinned mesh.

### 1.2 Linear blend skinning artefacts

Linear blend skinning (LBS) loses volume when weights blend across a bend and collapses into the "candy-wrapper" under
twist; dual-quaternion skinning fixes these at small extra cost [R] (https://doi.org/10.1145/1230100.1230107). Bevy 0.20
uses LBS only [repo], so the mesh and rig must avoid the cases LBS handles badly:

- **Twist** across a skinned band: spread it over 2-3 bones so no single blended segment twists more than ~45 deg [T].
- **Large bends** across a band (knee 0-110 deg): use the half-angle helper bones (already in the leg rig) so each
  blend zone sees half the angle; LBS volume loss grows with the angle between the blended bone frames.

### 1.3 Plate clearance and overlap [D]

A plate of radius r (distance from the hinge axis) that must stay overlapped through an angle theta slides an arc of
r x theta. Example: a knee plate 0.08 m from the axis over 90 deg (1.571 rad) slides 0.126 m; its overlap with the
neighbour must be at least that plus clearance, or the gap opens. The rig logs show the cost of zero clearance: the v2
shoulder intersects at any angle beyond rest (up to ~2,200 intersecting triangle pairs) because "the sculpted plates
have no clearance" [repo, `assets/Rig/README.md`].

How much clearance can be seen? At 1080p and 60 deg vertical FOV one pixel spans 2 tan(30 deg) d / 1080 = 1.07 mm per
metre of distance (`player_lod.ron`): 1.9 mm at the closest orbit (1.8 m), 4.3 mm at the default ~4 m [D]. Clearances
of 1-2 mm are invisible in gameplay, but visible in the front-end visor push-in.

### For this game

1. Keep the 2026-12-04 decision and formalise it as a per-part table in the rig JSON: `rigid` (1 bone, weight 1.0),
   `band` (skinned across 2-3 bones), `cover` (rigid, exists only to hide a gap). Every vertex <= 4 weights; prune
   weights < 0.05 and renormalise (Bevy reads exactly 4).
2. Skinned bands: at least 3 edge loops across each bend zone (5 for knees at > 90 deg), weights stepping
   0 / 0.25 / 0.5 / 0.75 / 1.0, bend-zone width ~0.6-1.0 x the joint's radius [T].
3. Design overlaps by the r x theta rule with 2 mm clearance plus the arc; check the worst pose of each clean range
   (rig README "clean ranges") rather than rest.
4. Put a dark, rough backing surface (`Joint_DarkMetal`-style, base colour ~40 sRGB, roughness 0.6) behind every gap
   that can open, so a gap reads as depth, not as a hole into the hollow shell [T].
5. Do not plan dual-quaternion skinning: Bevy 0.20 has none, a custom skinning shader would touch every skinned
   material, and the rigid-part design avoids LBS twist on most of the body.

---

## 2. LOD budgets for a third-person hero

### 2.1 Screen size at each camera distance [D]

With 1080 vertical pixels and 60 deg vertical FOV: pixels per metre = 1080 / (2 tan 30 deg x d) = **935 / d**.
Sentinel height on screen = 1.857 x 935 / d. Silhouette area assumes ~0.75 m^2 projected area for the armoured body
[T, measure it from a screenshot: `SENTINEL_SCREENSHOT`].

| Camera distance d | px per m | Height (px) | Silhouette (px) | Total tris at 10 px / visible tri | Total tris at 3 px / visible tri |
|---|---|---|---|---|---|
| 1.8 m (closest orbit) | 520 | 965 | 203 k | 40 k | 135 k |
| 2.2 m (LOD0 -> 1 today) | 425 | 789 | 136 k | 27 k | 90 k |
| 4 m (default orbit) | 234 | 434 | 41 k | 8 k | 27 k |
| 5 m (LOD1 -> 2 today) | 187 | 347 | 26 k | 5 k | 17 k |
| 10 m | 94 | 174 | 6.6 k | 1.3 k | 4.4 k |
| 20 m (LOD2 -> 3 today) | 47 | 87 | 1.6 k | 330 | 1.1 k |
| 50 m | 19 | 35 | 260 | 50 | 175 |

"Total" doubles the visible count for back faces. The 10 px column is Arm's efficiency guideline: GPUs shade in 2x2
quads, small triangles produce partial quads that cost as much as full ones, so aim for at least 10 fragments per
primitive [R] (https://support.arm.com/documentation/101897/0400/Primitives/Triangle-density). Fatahalian et al. show
the cost curve: at pixel-sized triangles a GPU shades each covered pixel more than eight times [R]
(https://graphics.stanford.edu/papers/fragmerging/shade_sig10.pdf). The 3 px column is a hero-quality allowance [T]:
desktop GPUs can afford some over-shading for the one character always on screen.

### 2.2 Industry anchors

Practitioner reports for console heroes: Nathan Drake (Uncharted 2/3) ~35 k triangles with no LODs, Ryse's lead ~80-85
k, Killzone Shadow Fall 40 k at LOD1 and 150 at LOD7, Infamous Second Son ~120 k per character, Sunset Overdrive 40 k
[R, forum reports, treat as approximate] (https://polycount.com/discussion/141061/polycounts-in-next-gen-games-thread ;
https://polycount.com/discussion/135489/retopology-to-game-resolution). Sony's figures for Kratos's *face* alone: 32,000
polygons on PS4 [R] (https://blog.playstation.com/archive/2019/12/16/from-kratos-to-the-fearsome-rathalos-see-the-polygonal-evolution-of-5-iconic-playstation-characters).
Unreal selects LODs by "screen size" (projected bounding-sphere diameter as a fraction of the screen) with hysteresis
against flicker, and its reducer can stop at a triangle count, a percentage or a maximum deviation [R]
(https://dev.epicgames.com/documentation/en-us/unreal-engine/skeletal-mesh-asset-details?application_version=4.27 ;
https://dev.epicgames.com/documentation/en-us/unreal-engine/python-api/class/SkeletalMeshOptimizationSettings?application_version=5.7).

### 2.3 What this means for the current chain [D]

At the default 4 m orbit the game draws LOD1 = 150,600 triangles over ~41 k silhouette pixels: about 0.5 px per visible
triangle, ~6x denser than the 3 px allowance and ~20x denser than Arm's guideline. The error-based switch rule is
correct for *silhouette* fidelity, but the source is so dense that every error-safe level is still far over budget.
The cure is not a different switch distance: it is a **real game-resolution mesh with the detail moved into normal
maps**, so that a 25-30 k level has a small *silhouette* error and the shading detail comes from textures.

### For this game

1. Retopologise a game mesh from the 2.5 M source (keep the source as the bake target only). Budgets [T]:
   - **LOD0** (0-2.5 m, aim and close orbit): 70-90 k triangles.
   - **LOD1** (2.5-6 m, default orbit): 25-30 k.
   - **LOD2** (6-15 m): 8-10 k.
   - **LOD3** (15-40 m): 2.5-3 k.
   - **LOD4** (> 40 m, other Sentinels / cinematics): 0.6-1 k, or an impostor.
   - **Shadow proxy**: 5-8 k (today 25 k), closed, no UVs, no normals needed.
2. Keep the current 500 k LOD0 for the **front end only** (title, lobby, visor push-in), where the hero is alone and
   close: the front-end camera and LOD selection are already separate scenes.
3. Switch distances: keep the error rule (silhouette error <= 1 px at High, 2 px at Low/Medium, matching doc 02's
   terrain rule) and add a density check in `cargo test -p mesh_lod`: at each level's first distance, triangles per
   silhouette pixel x 2 must be <= 1/3 (the 3 px allowance) [T].
4. Retopology rules: rigid plates as clean closed islands (no internal faces), bevel loops only where the silhouette
   needs them, everything else flat + normal map; the triangle soup must not survive into the game mesh (the
   simplifier stalls on it, perf LOG).
5. Hysteresis 10 % of each switch distance (the crossfade fraction 0.1 already exists) to avoid LOD flicker at the
   default orbit, which sits between 3.5 and 4.5 m.

---

## 3. PBR material authoring for painted and worn metal

### 3.1 Value ranges

| Quantity | Range | Source |
|---|---|---|
| Dielectric base colour | not below 30-50 sRGB (30 tolerant, 50 strict), not above 240 sRGB; charcoal ~4 % albedo is the darkest common material | [R] Adobe/Allegorithmic PBR Guide part 2, https://www.adobe.com/learn/substance-3d-designer/web/the-pbr-guide-part-2 ; https://www.racoon-artworks.de/blog_PBRfromrulestomeasurements.php |
| Metal base colour (F0) | 70-100 % reflectance, i.e. 180-255 sRGB | [R] PBR Guide part 2 (as summarised at https://www.lazi-akademie.de/wiki/software-tools/substance/pbr-metallic-roughness/) |
| Measured metals (linear) | iron (0.560, 0.570, 0.580), aluminium (0.913, 0.921, 0.925), chromium (0.550, 0.556, 0.554), titanium (0.542, 0.497, 0.449), nickel (0.660, 0.609, 0.526) | [R] https://dev.epicgames.com/documentation/unreal-engine/physically-based-materials-in-unreal-engine |
| Measured dielectrics (intensity) | charcoal 0.02, worn asphalt 0.08, bare soil 0.13, fresh concrete 0.51, fresh snow 0.81 | [R] same page |
| Metallic | 0 or 1 for pure surfaces; greyscale only for blends such as corrosion or dust | [R] https://dev.epicgames.com/documentation/en-us/unreal-engine/material-inputs-in-unreal-engine |
| Dielectric F0 | ~0.04 (shaders hard-code 4 %); real 0.02-0.05 | [R] PBR Guide part 2 summary above |
| Metallic below ~235 sRGB in the mask | lower the base-colour reflectance accordingly (dirty or oxidised metal) | [R] PBR Guide part 2 (summary: https://x-wflo.github.io/2021/07/09/PBR%E5%85%A5%E9%97%A82/) |

Metal-to-dielectric transitions produce white fringe artefacts in metal/roughness when texel density is low or the
transition is a hard brush stroke [R] (PBR Guide part 2, section "Resolution and Texel Density").

### 3.2 Painted metal is a dielectric

Paint, powder coat, oxide and dirt are dielectrics: **metallic 0** with the paint's colour as base colour. Only exposed
bare metal (worn edges, scratches through the paint, unpainted mechanical parts) is metallic 1. Substance's painted
metal recipe: bare metal base (metallic 1, roughness 0.3-0.5) with a paint layer on top (metallic off, roughness 0.2-0.6
from gloss to matte) revealed by an edge-wear mask [R]
(https://surfacementor.com/2025/10/09/%f0%9f%8e%a8-creating-realistic-painted-metal-surfaces-in-substance-3d-painter/).

### 3.3 The "dark gunmetal" trap

A crimson-and-dark robot invites "dark metal" panels. Physically, a bare metal cannot be dark: its base colour must
stay in the 180-255 sRGB reflectance range (section 3.1). Dark metallic-looking armour is therefore one of:
(a) a **dark dielectric coating** (black paint, blued or black-oxide finish) at 30-50 sRGB, roughness 0.35-0.55, which
reflects 4 % F0 and looks like dark metal under sky light; or (b) a **real metal with high roughness** (0.5-0.7) whose
reflection of a bright sky still reads mid-grey. Painting a metallic-1 base colour at 60 sRGB breaks energy behaviour
and looks like plastic under the physical sun (~100 klx, CLAUDE.md "Sky").

### 3.4 Engine specifics (Bevy / glTF)

glTF metallic-roughness packs **roughness in G and metallic in B**, linear; occlusion in R of its own texture, so an ORM
texture (R occlusion, G roughness, B metallic) serves both slots [R] (glTF 2.0 spec, materials:
https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html ; Bevy's clustered-decal docs state the same G/B convention:
https://docs.rs/bevy/latest/bevy/light/struct.ClusteredDecal.html). Bevy's `StandardMaterial.reflectance` default 0.5
maps to the 4 % dielectric F0 (docs.rs `StandardMaterial`).

### For this game

1. Material palette for the Sentinel [T] (sRGB base colour, roughness, metallic):
   - Crimson paint: (135-160, 20-30, 18-26), roughness 0.38-0.5, metallic 0. Keep perceived value >= ~45 sRGB; do not
     let any channel hit 0.
   - Black/dark armour: dark coating (35-48 grey, slight cool tint), roughness 0.4-0.55, metallic 0.
   - Bare steel (worn edges, pistons, bolts): linear ~(0.56, 0.57, 0.58) = ~196 sRGB, roughness 0.25-0.4 edges, 0.15-0.25
     polished pistons, metallic 1.
   - Joint/inner metal: dark coating 35-45 sRGB, roughness 0.55-0.65, metallic 0 (or rough metal at 180 sRGB, roughness
     0.65, metallic 1).
   - Dust/mud (lower legs, feet): dielectric, 70-110 sRGB warm grey-brown, roughness 0.8-0.9, metallic 0 (blended
     metallic where it covers bare steel).
2. Add a validator to the texture pipeline (a small Rust or Python check in `tools/`) that fails if: dielectric texels
   are < 30 or > 240 sRGB, metallic texels are 0.1-0.9 over more than ~5 % of a set (transitions only), or metal texels
   have base colour < 170 sRGB [T].
3. Pack one ORM texture per set (R AO, G roughness, B metallic, linear) instead of separate metallic and roughness maps.
4. Re-check the v7 baked torso/head sets against item 2: the README matched their *statistics* to the original atlas,
   which itself may break the ranges.

---

## 4. Edge wear, grime and decals

### 4.1 Wear masks

Wear concentrates on convex edges that get knocked; procedural masks come from baked curvature (convex), AO
(protected crevices stay clean), world-space normal and position, broken up by grunge noise [R]
(https://experienceleague.adobe.com/en/docs/substance-3d-painter/using/effects/generators/metal-edge-wear ;
https://experienceleague.adobe.com/en/docs/substance-3d-designer/using/substance-graphs/nodes-reference-for-substance-graphs/node-library/mesh-based-generators/mask-generators/paint-wear).
Blevins's curvature method: black convex/concave, white flat, modulated by noise, blending paint over metal [R]
(https://artofsoulburn.com/art_lessons/curvature_edge_wear/curvature_edge_wear.htm).

### 4.2 Wear that survives distance [D]

A wear line must be at least ~2 texels wide to survive the first mip and at least ~1 screen pixel to avoid TAA shimmer.
At 1024 px/m (section 6) one texel is ~1 mm; at the default 4 m orbit one pixel is 4.3 mm. So a 2 mm chip line is
correct in the texture but sub-pixel in play: it turns into sparkle. Hence: fewer, wider chips on silhouette edges,
fine scratches only in roughness (roughness variation filters better than colour/metal flips).

### 4.3 Decals in Bevy 0.20

- `ForwardDecal`: a quad that alpha-blends onto geometry, any material; the camera needs `DepthPrepass`; steep angles
  distort (pad the texture); on Wasm only WebGPU with MSAA off [R]
  (https://docs.rs/bevy/latest/bevy/pbr/decal/struct.ForwardDecal.html). The game camera already has `DepthPrepass` and
  `Msaa::Off` (CLAUDE.md "Render").
- `ClusteredDecal`: a box projecting up to 4 textures (base colour, normal, metallic-roughness, emissive), works forward
  or deferred without a prepass, but needs bindless textures: not on WebGL 2 or WebGPU [R]
  (https://docs.rs/bevy/latest/bevy/light/struct.ClusteredDecal.html).

### For this game

1. Wear masks: curvature x (1 - AO) x grunge; chips 4-10 mm wide on major silhouette edges (shoulder rims, shin plates,
   helmet brow), scratches in roughness only (+0.1-0.2 over the paint value) [T].
2. Insignia, unit numbers and hazard stripes: bake into the texture set (they ride on deforming bands and need no
   runtime cost). Use runtime decals only for dynamic damage (scorch, impact dents), and prefer `ForwardDecal` (works on
   every platform the camera supports).
3. Grime by region: feet and shins dirtiest (dust 30-50 % coverage near the soles, fading by knee height), upper body
   mostly clean, rain streaks under horizontal ledges [T]; later, the weather's wetness value (`WeatherBlend`) can lower
   roughness by up to 0.3 on exposed top surfaces.

---

## 5. Emissive visor

### 5.1 How Bevy treats emissive

Bevy's `StandardMaterial.emissive` is in cd/m^2 (nits), may exceed 1.0, adds to the surface colour and drives bloom; it
does not light the surroundings [R] (https://docs.rs/bevy/latest/bevy/pbr/struct.StandardMaterial.html).
`emissive_exposure_weight` (default 0.0) sets how much camera exposure scales the emissive [R] (same page). In the 0.20
shader the emissive is multiplied by `mix(1.0, view.exposure, weight)` while lit light is multiplied by
`view.exposure` [repo, `pbr_functions.wesl` lines 832, 850], and exposure = 2^(-EV100) / 1.2 [repo,
`bevy_camera` `camera.rs` line 276]. Bevy's bloom example recommends a tonemapper that desaturates to white for very
bright emissives [R] (https://docs.rs/bevy/latest/bevy/color/prelude/struct.LinearRgba.html).

### 5.2 Numbers for this sky [D]

The sky cameras run EV100 13.5 by day and -1.5 by night (CLAUDE.md "Sky"):

- Day exposure = 2^-13.5 / 1.2 = 7.2e-5; night = 2^1.5 / 1.2 = 2.36.
- Weight 1 (physical nits): a visor must emit ~28,000 nits to reach an on-screen value of 2 by day, and then shows 66,000
  at night (blown out). Unusable for a gameplay readout.
- Weight 0: emissive is display-referred; the same value reads the same day and night.
- Weight 0.15: multiplier 0.85 by day, 0.85 + 0.15 x 2.36 = 1.20 at night: the visor is ~1.4x brighter at night, which
  reads natural without blowing out.

### 5.3 Readability [D]

At 4 m the head (~0.3 m) spans ~70 px; a 1 cm eye slit is ~2.3 px; at 10 m 0.9 px. The slits survive at range only
through bloom and a soft emissive falloff around them.

### For this game

1. In-game visor: emissive colour (1.0, 0.1, 0.06) as in `frontend.ron`, value 3-5 (post-exposure units) with
   `emissive_exposure_weight` 0.15 [T]. Keep red at least 8x green so TonyMcMapface's desaturation leaves a red rim
   around a hot core rather than turning pink.
2. Mask: keep the hard slit shapes, and add a soft 4-8 mm falloff band (10-25 % intensity) around them in the mask so
   the visor still reads as a glow at 10-20 m [T]. Design slits >= 1.5 cm high if the art allows.
3. States through the same channel: power-up (front end), damage flicker (<= 3 flashes/s, doc 06 section 7), low power
   dim to 30 %; drive them by a component, never by editing the material asset per frame.
4. Put the visor emissive on the game LOD0-LOD2 meshes (today only the front-end head clone has it); LOD3 can use a
   flat emissive colour on the visor triangles.

---

## 6. Texel density

### 6.1 Targets

Common targets: third-person games 512-1024 px/m (5.12-10.24 px/cm), first person and VR 1024-2048 px/m; props the
player inspects often get twice the target [R] (https://appliedmanifold.com/learn/texel-density/). Crytek aimed most
assets at 512 px/m in Crysis 3 and Ryse and ships a debug view for it [R]
(https://www.cryengine.com/docs/static/engines/cryengine-5/categories/23756816/pages/25535458). One reference lists
512 px/m as the default, 1024 for hero props within a metre of the camera, 2048 for first-person hands and cinematic
close-ups, and stresses consistency across seams over the exact value [R]
(https://vitchalany.com/reference/texel-density/).

### 6.2 What this camera needs [D]

Texture px/m should be >= screen px/m at the closest *common* view: closest orbit 1.8 m -> 520 px/m; aim mode around
1.2 m -> 780 px/m; the front-end visor push-in at ~0.5 m -> ~1,870 px/m.

### 6.3 Budget [D]

The armour shell's UV area is not measured yet; assume 4-6 m^2 [T]. At 1024 px/m that is 4.2-6.3 M texels, ~6-9 M with
70 % packing: two to three 2048^2 sets or one 4096^2 set (16.8 M texels) at ~1.4-1.7 k px/m. BC7 stores 16 bytes per
4x4 block (1 byte per texel) [R] (https://learn.microsoft.com/en-us/windows/win32/direct3d11/bc7-format); a 4096^2 BC7
texture is 16 MiB, ~21 MiB with mips. A full 4k set (base colour BC7, normal BC5, ORM BC7, emissive BC4) is ~70-75 MiB
[D]: fine for one desktop hero.

### For this game

1. Body 1024 px/m (10.24 px/cm); head, visor and chest emblem 2048 px/m (front-end close-ups); inner surfaces and the
   underside of plates 256-512 px/m [T].
2. Measure first: run a texel-density check in Blender on `Sentinel_Rig.blend` (per island px/m histogram) and record
   it in `assets/Rig/README.md`; target a p5-p95 spread within 0.7-1.4x (the bar the v7 body pass already used).
3. Texture sets for the retopologised mesh: 2 x 4096^2 (upper body incl. head; lower body) or 4 x 2048^2 split by body
   region, each with base colour + normal + ORM (+ emissive mask for the head) [T]. Ship as KTX2 with BC7/BC5 on desktop.
4. Fix the torso seam texel jump (4.14x today) as part of the re-UV; seams between sets should sit on plate borders.

---

## 7. Normal-map baking

### 7.1 Rules from sources

- **Tangent basis**: glTF uses tangent-space normal maps; when tangents are not supplied, clients SHOULD compute them
  with MikkTSpace [R] (https://github.com/KhronosGroup/glTF-Sample-Viewer/issues/466, quoting the spec;
  https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html). Bevy expects OpenGL-style (+Y / green up) normal maps
  (e.g. its decal docs: "OpenGL format (green channel up)") [R]
  (https://docs.rs/bevy/latest/bevy/light/struct.ClusteredDecal.html).
- **Synced workflow**: when baker and engine share MikkTSpace, a single smoothing group works and UV splits are
  optional; otherwise every hard edge needs a UV split [R]
  (https://polycount.com/discussion/164388/normal-maps-101-help-needed). Hard edges without UV splits give seam
  artefacts; hard edges at UV borders hold up better at low resolution, low mips and on LOD meshes [R]
  (https://docs.marmoset.co/docs/tips-tricks/).
- **Cage**: a pushed-out copy of the low poly that encloses the high poly controls ray direction and fixes split-normal
  seams; match meshes by name or explode them to stop projection onto neighbours [R]
  (https://support.arm.com/documentation/102449/0200/Normal-map-baking-best-practice).
- **Detail size**: details smaller than one texel do not bake; exaggerate bevels for distant viewing; the baker sees
  changes in direction, not depth [R] (https://docs.marmoset.co/docs/tips-tricks/).
- Mirrored tangent spaces need care ("Fix Mirrored Tangents"); tangent orientation is selectable per engine [R]
  (https://docs.marmoset.co/docs/baking-attributes/).

### 7.2 Numbers [D]

At 1024 px/m one texel is ~1 mm. A bevel should cover >= 3 texels (3 mm) to bake, and >= ~2 px at the closest orbit
(1.9 mm/px at 1.8 m) to read: so **3-5 mm bevels** on the high poly for plate edges, wider (8-15 mm) on the large
silhouette rims that must read at 4 m (4.3 mm/px).

### For this game

1. Bake from the 2.5 M source onto the retopologised LOD0 with a cage, MikkTSpace, +Y green, 16-bit output; compress to
   BC5 for the game [T].
2. Export tangents from Blender in the glTF (MikkTSpace, same as the baker) rather than relying on the loader to
   generate them, so the basis is identical by construction.
3. Hard edges only at UV island borders; one bake group per rigid part to stop projection between overlapping plates
   (the armour has many near-touching plates).
4. Padding (dilation) >= 8 px at 2048^2 and 16 px at 4096^2 so mips 3-4 do not bleed neighbouring islands [T].
5. Reuse the LOD0 normal map on LOD1 and LOD2 (shared UVs; meshopt already weighs UVs in `lod_spec.ron`); check the
   shading error on LOD2's large flat triangles and bake LOD2-specific normals only if it shows. LOD3 can drop the
   normal map.
6. Bake AO, curvature, position and world normal in the same pass: they feed the wear masks of section 4.

---

## References (inline above)

1. Hard surface rigging (Mersus). https://mersus-technologies.gitbook.io/mersus-knowledgebase/mersus-knowledgebase/creative-development/workflow/hard-surface-rigging
2. Autodesk Maya: rigid skinning. https://help.autodesk.com/cloudhelp/2025/ENU/Maya-CharacterAnimation/files/GUID-30415E88-797A-424E-95C5-8EDC79B25614.htm
3. Robot rigging: rigid attachments and skinning for armour. https://zenn.dev/martina/articles/766d14139d226c
4. Robot rigging: join + parent bone vs empties. https://blender.stackexchange.com/questions/285026/robot-rigging-join-parent-bone-or-parent-to-empty-group
5. Kavan et al. (2007). Skinning with dual quaternions. https://doi.org/10.1145/1230100.1230107
6. Arm GPU Best Practices: triangle density. https://support.arm.com/documentation/101897/0400/Primitives/Triangle-density
7. Fatahalian et al. (2010). Reducing shading on GPUs using quad-fragment merging. https://graphics.stanford.edu/papers/fragmerging/shade_sig10.pdf
8. Polycount: polycounts in next-gen games; retopology to game resolution. https://polycount.com/discussion/141061/polycounts-in-next-gen-games-thread ; https://polycount.com/discussion/135489/retopology-to-game-resolution
9. PlayStation Blog (2019). Polygonal evolution of iconic characters. https://blog.playstation.com/archive/2019/12/16/from-kratos-to-the-fearsome-rathalos-see-the-polygonal-evolution-of-5-iconic-playstation-characters
10. Unreal: skeletal mesh asset details (LOD screen size); SkeletalMeshOptimizationSettings. https://dev.epicgames.com/documentation/en-us/unreal-engine/skeletal-mesh-asset-details?application_version=4.27 ; https://dev.epicgames.com/documentation/en-us/unreal-engine/python-api/class/SkeletalMeshOptimizationSettings?application_version=5.7
11. Adobe / Allegorithmic. The PBR Guide part 2. https://www.adobe.com/learn/substance-3d-designer/web/the-pbr-guide-part-2
12. Racoon Artworks (2022). PBR - from rules to measurements. https://www.racoon-artworks.de/blog_PBRfromrulestomeasurements.php
13. Unreal: physically based materials; material inputs. https://dev.epicgames.com/documentation/unreal-engine/physically-based-materials-in-unreal-engine ; https://dev.epicgames.com/documentation/en-us/unreal-engine/material-inputs-in-unreal-engine
14. Painted metal in Substance Painter. https://surfacementor.com/2025/10/09/%f0%9f%8e%a8-creating-realistic-painted-metal-surfaces-in-substance-3d-painter/
15. Substance Painter Metal Edge Wear; Designer Paint Wear. https://experienceleague.adobe.com/en/docs/substance-3d-painter/using/effects/generators/metal-edge-wear ; https://experienceleague.adobe.com/en/docs/substance-3d-designer/using/substance-graphs/nodes-reference-for-substance-graphs/node-library/mesh-based-generators/mask-generators/paint-wear
16. Blevins. Curvature based edge wear. https://artofsoulburn.com/art_lessons/curvature_edge_wear/curvature_edge_wear.htm
17. Bevy docs: StandardMaterial, ForwardDecal, ClusteredDecal, LinearRgba (bloom example). https://docs.rs/bevy/latest/bevy/pbr/struct.StandardMaterial.html ; https://docs.rs/bevy/latest/bevy/pbr/decal/struct.ForwardDecal.html ; https://docs.rs/bevy/latest/bevy/light/struct.ClusteredDecal.html ; https://docs.rs/bevy/latest/bevy/color/prelude/struct.LinearRgba.html
18. glTF 2.0 specification. https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html ; MikkTSpace note: https://github.com/KhronosGroup/glTF-Sample-Viewer/issues/466
19. Texel density references. https://appliedmanifold.com/learn/texel-density/ ; https://www.cryengine.com/docs/static/engines/cryengine-5/categories/23756816/pages/25535458 ; https://vitchalany.com/reference/texel-density/
20. Microsoft: BC7 format. https://learn.microsoft.com/en-us/windows/win32/direct3d11/bc7-format
21. Marmoset Toolbag: baking tips; baking attributes. https://docs.marmoset.co/docs/tips-tricks/ ; https://docs.marmoset.co/docs/baking-attributes/
22. Arm: normal map baking best practice. https://support.arm.com/documentation/102449/0200/Normal-map-baking-best-practice
23. Polycount: normal maps 101 (synced vs split workflow). https://polycount.com/discussion/164388/normal-maps-101-help-needed
