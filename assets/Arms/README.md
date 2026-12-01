# Arms - separated arm parts of "Crimson Shadow Sentinel"

Both arms of the Meshy-AI character `Crimson Shadow Sentinel` (`Meshy_AI_Crimson_Shadow_Sentinel_20261201_texture.fbx`, object `Mesh_0`, 1,205,606 triangles, one watertight triangulated surface, one UV map, one PBR material) were cut into **21 parts per arm / 42 parts total**, each a watertight glTF 2.0 file (`.gltf` + `.bin`) that shares one texture folder. The original mesh was never edited (verified: same 602,779 verts / 1,205,606 faces, same bbox, same coordinate and UV checksums before and after).

## Conventions

* **Left / Right = the character's own left / right.** The character faces **-Y** in Blender, so **Left = +X**, **Right = -X** (see `_inspection/ZZ_02_left_right_convention_front_labels.png`).
* All coordinates in this README and in `manifest.json` are **Blender world space, metres, Z-up**. The glTF files are Y-up (exporter `export_yup=True`): `(x, y, z)_blender -> (x, z, -y)_gltf`. `pivot_gltf_yup` in the manifest is already converted.
* Every part keeps its **original world position**: load all 42 files at the origin and the arms reassemble exactly on the body. Each part's node origin (pivot) sits at the area-weighted centre of its **proximal cut face** (e.g. `Left_03_Elbow` pivots on the upper-arm/elbow cut, a finger segment on its proximal knuckle cut). No vertex was moved in world space to do this; max pivot-to-plane distance 0.00004 mm.

## Folder layout

```
Arms/
  README.md  manifest.json  Arms_Separated.blend
  textures/        Image_0.jpg (base colour), Image_2.png (normal), texture_0_metallic-texture_0_roughness.png (glTF metal/rough)
  _inspection/     evidence pictures (before/after, cut lines, isolated parts, exploded views, comparisons)
  Left/  01_Shoulder/ 02_UpperArm/ 03_Elbow/ 04_Forearm/ 05_Wrist/ 06_Hand/   (one Left_<part>.gltf + .bin each)
         07_Fingers/{Thumb,Index,Middle,Ring,Pinky}/Left_<Finger>_<NN>_<Segment>.gltf
  Right/ (same with the Right_ prefix)
```

Texture URIs inside the .gltf files are relative: `../../textures/...` for limb parts and `../../../textures/...` for finger parts (the brief suggested `../textures` for limb parts, but limb files are two folders deep, so `../../textures` is the path that actually resolves). All 42 files were parsed after export and every `images[].uri` resolves to a file in `Arms/textures/`; no duplicate texture copies exist.

In `Arms_Separated.blend` the parts live in collections `Arms/Left`, `Arms/Left/07_Fingers/<Finger>`, `Arms/Right`, ...; `Mesh_0` is untouched and hidden; the hidden collection `_arm_work` keeps `ARM_L_work` / `ARM_R_work` (each whole arm after the body cut, watertight, before the joint cuts - use it to redo cuts) and the removed cape flaps `CAPE_FLAP_L_removed` / `CAPE_FLAP_R_removed`. Mesh attributes `ofi` (original Mesh_0 face index, -1 on caps) and `capid` (cut id, see table below) are kept for traceability.

## Method decision (research summary)

Compared techniques for splitting a dense, triangulated, watertight AI/scan mesh:

| Technique | Verdict |
|---|---|
| Boolean modifier with cutter (EXACT / FLOAT / Manifold solver) | Rejected. EXACT is slow on a 1.2 M-tri operand and re-tessellates; FLOAT breaks on coplanar/self-overlapping input; any boolean cuts *everything* the cutter touches (neighbouring fingers, cape) unless every cutter is hand-shaped, and it rebuilds topology around the cut. |
| Select faces by region + `mesh.separate` | Rejected as the main tool: on irregular triangles the border is a jagged staircase, nothing is capped, and neighbouring parts do not meet on a clean plane. |
| `bmesh.ops.bisect_plane` on the whole mesh with `clear_inner/outer` | Rejected: an infinite plane also slices other limbs, fingers and the cape. |
| **Loop-selected bisect + cap (chosen)** | Compute the plane cross-section loops, keep only the loop(s) around the target limb/finger (point-in-polygon test, or nearest loop for the cape), run `bmesh.ops.bisect_plane` on just those faces, split the cut edges, flood-fill (must give exactly 2 pieces), cap each side. Exact planar cut, nothing else touched, original faces only split along the plane. |
| Cutting along concave plate seams | Used for *placement*: every plane was snapped to a cross-section neck / visible seam from close-up pictures and numeric profiles (elbow C3 and hand MCP planes are tilted to follow oblique seams). Free-form seam cuts were not used: there are no edge loops and the seams are partly texture-only. |

Details of the chosen pipeline (all on copies, never on `Mesh_0`):

1. A localized copy of one side (faces with x > 0.10 m or x < -0.10 m) is rebuilt with numpy, carrying UVs, the original face index and the original **corner normals** as a float3 corner attribute.
2. Each cut splits one watertight piece into two watertight pieces (hierarchical: body -> limb segments -> hand -> finger block -> fingers -> phalanges). `bisect_plane` interpolates UVs and the stored normals on the new cut vertices, so original faces keep their texture and shading exactly.
3. Caps: `bmesh.ops.triangle_fill` (beauty) per loop; loops nested inside another loop (an internal cloth/armour cavity on the right body cut) are filled as a polygon with a hole via `mathutils.geometry.tessellate_polygon`. Cap winding is fixed by a BFS against the neighbouring original faces; caps get flat normals, the same material, and UVs packed into a 32x32 px uniform dark patch of the base-colour texture (UV ~ (0.586, 0.992)), so they render as plain dark armour.
4. Custom normals are re-applied from the stored corner normals with `Mesh.normals_split_custom_set` (Blender 4.1+/5.x has no auto-smooth flag; custom normals are a corner attribute).
5. Export: `bpy.ops.export_scene.gltf(export_format='GLTF_SEPARATE', use_selection=True, export_yup=True, export_apply=True, export_texture_dir=<relative>, export_image_format='AUTO')` - AUTO keeps the PNG normal / metal-rough maps lossless and the base colour as the original JPEG.

Joint placement: per arm a centroid skeleton was traced (iterated plane sections, PCA axis), the cross-section area/perimeter was profiled every 1-3 mm, and cuts were put on area minima ("necks") and then checked against close-up pictures with the actual cut lines drawn on the surface. Hands: back-plate edge and palm lip found by ray-cast height maps; finger grooves by thickness minima; finger centre lines by tracking free-finger cross-sections; DIP = area minimum; PIP = centre-line bend.

Sources consulted: [Blender manual - Boolean modifier](https://docs.blender.org/manual/en/latest/modeling/modifiers/generate/booleans.html), [Blender manual - Mesh Boolean node (solver trade-offs)](https://docs.blender.org/manual/en/latest/modeling/geometry_nodes/mesh/operations/mesh_boolean.html), [BlenderNation - Exact boolean hole_tolerant performance](https://www.blendernation.com/2021/03/17/exact-boolean-gets-performance-improvements/), [Blender SE - bisect into two filled halves](https://blender.stackexchange.com/questions/228030/how-to-bisect-a-mesh-into-two-parts-but-filling-both-halves), [Blender SE - bisect_plane + fill in Python](https://blender.stackexchange.com/questions/127002/how-to-bisect-plane-with-use-fill-true-in-blender-2-79-using-python), [Blender Atlas - bisect_plane + holes_fill example](https://blender.solhun.com/en/mesh-editing/knife-bisect/), [Blender manual - glTF 2.0 add-on](https://docs.blender.org/manual/en/latest/addons/scene_gltf2.html), [Blender Python API - export_scene operators](https://docs.blender.org/api/current/bpy.ops.export_scene.html); plus live introspection of `bmesh.ops.bisect_plane / holes_fill / triangle_fill` and the `export_scene.gltf` RNA in Blender 5.3.

## The fused cape at the shoulders

The hood/cape drapes over both shoulders and hangs as a flap down the outer upper arm. Cross-section plots (`_inspection/L_00_...` and `R_00_shoulder_cross_sections_cape_fusion_plot.png`) show the flap is a separate sheet everywhere except a short band where its surface is merged with the deltoid armour (left: ~1.2 cm band, right: ~2.1 cm band). Handling:

* The **body cut** is placed where the arm cross-section first closes off from the torso (3.7 cm above the shoulder/upper-arm cut), so the cape over the top of the shoulder stays on the body.
* A **second cut through only the cape loop**, just below the fused band, detaches the hanging flap; the flap (10,923 faces left / 11,445 faces right) is *not* part of any arm part (kept as `CAPE_FLAP_*_removed` in `_arm_work`).
* Unavoidably a short **cape stub** (the fused band itself) remains on `*_01_Shoulder` (about 1.6 cm left, 2.9 cm right) with a flat cap.
* Right arm only: the tip of the flap is also fused to the elbow armour, so a second flap cut was made just above that fusion; a small cloth fin remains on `Right_03_Elbow`.
* On the right body cut a cavity between cape and arm is enclosed by the section, so that cap is an annulus (polygon with a hole).

## Cut planes (point / normal, Blender world coordinates; normal points distally)

| id | cut | point | normal | placement |
|---|---|---|---|---|
| 0 | `Left_C0_body` | (+0.2164, +0.0415, +0.4838) | (+0.5088, +0.0140, -0.8607) | body cut: where the arm loop separates from the torso (armpit), perpendicular to the upper-arm axis |
| 1 | `Left_CF_capeflap` | (+0.2245, +0.0417, +0.4701) | (+0.5088, +0.0140, -0.8607) | cape-flap cut: only the cape loop is cut, just below where the cape is fused to the deltoid |
| 2 | `Left_C1_shoulder_upper` | (+0.2352, +0.0420, +0.4520) | (+0.5088, +0.0140, -0.8607) | bottom edge of the shoulder plate / start of the upper-arm plates |
| 3 | `Left_C2_upper_elbow` | (+0.2891, +0.0431, +0.3583) | (+0.5390, +0.0460, -0.8410) | cross-section neck above the elbow joint (top of the olecranon plate) |
| 4 | `Left_C3_elbow_forearm` | (+0.3421, +0.0316, +0.2834) | (+0.5677, +0.0623, -0.8209) | below the elbow mechanism, tilted ~16 deg so it passes under the front hex block and the olecranon plate |
| 5 | `Left_C4_forearm_wrist` | (+0.4644, -0.0382, +0.1050) | (+0.5397, -0.3298, -0.7746) | seam between gauntlet and wrist cuff ring |
| 6 | `Left_C5_wrist_hand` | (+0.4812, -0.0484, +0.0810) | (+0.5397, -0.3298, -0.7746) | groove (cross-section minimum) between wrist cuff and hand |
| 7 | `Left_MCP_fingers` | (+0.5326, -0.0631, +0.0214) | (+0.8843, -0.0718, -0.4613) | tilted plane through the back-of-hand plate edge (dorsal) and the palm lip (palmar) |
| 8 | `Left_Thumb_root` | (+0.4765, -0.1171, +0.0307) | (-0.0211, -0.5842, -0.8113) | where the thumb cross-section separates from the palm |
| 9 | `Left_Thumb_MCP` | (+0.4762, -0.1300, +0.0132) | (-0.0064, -0.6022, -0.7983) | thumb knuckle: cross-section minimum at 2.5 cm along the free thumb |
| 10 | `Left_Thumb_IP` | (+0.4762, -0.1411, -0.0012) | (+0.0042, -0.6148, -0.7887) | thumb IP: proportional estimate at 4.4 cm (no clear seam) |
| 11 | `Left_Mid_Ring_Middle` | (+0.5324, -0.0715, -0.0181) | (-0.3619, -0.9302, +0.0612) | groove midline plane between ring and middle finger (fused zone only) |
| 12 | `Left_Mid_Pinky_Ring` | (+0.5379, -0.0472, -0.0130) | (-0.3503, -0.9359, +0.0384) | groove midline plane between pinky and ring finger (fused zone only) |
| 13 | `Left_Mid_Middle_Index` | (+0.5267, -0.0973, -0.0236) | (-0.3940, -0.9103, +0.1271) | groove midline plane between middle and index finger (fused zone only) |
| 14 | `Left_Pinky_PIP` | (+0.5419, -0.0368, -0.0215) | (+0.2369, -0.0460, -0.9704) | PIP: bisector plane at the centre-line bend of the finger (inside fused zone) |
| 15 | `Left_Pinky_DIP` | (+0.5423, -0.0382, -0.0381) | (-0.0936, -0.0898, -0.9916) | DIP: cross-section minimum (plate seam) on the free finger, perpendicular to the finger centre line |
| 16 | `Left_Ring_PIP` | (+0.5483, -0.0651, -0.0196) | (+0.2614, -0.2206, -0.9397) | PIP: bisector plane at the centre-line bend of the finger (inside fused zone) |
| 17 | `Left_Ring_DIP` | (+0.5494, -0.0673, -0.0474) | (-0.1211, -0.0822, -0.9892) | DIP: cross-section minimum (plate seam) on the free finger, perpendicular to the finger centre line |
| 18 | `Left_Middle_PIP` | (+0.5487, -0.0933, -0.0214) | (+0.2641, -0.2139, -0.9405) | PIP: bisector plane at the centre-line bend of the finger (inside fused zone) |
| 19 | `Left_Middle_DIP` | (+0.5505, -0.0966, -0.0491) | (-0.1174, -0.1166, -0.9862) | DIP: cross-section minimum (plate seam) on the free finger, perpendicular to the finger centre line |
| 20 | `Left_Index_PIP` | (+0.5436, -0.1190, -0.0206) | (+0.2535, -0.2739, -0.9277) | PIP: bisector plane at the centre-line bend of the finger (inside fused zone) |
| 21 | `Left_Index_DIP` | (+0.5452, -0.1234, -0.0398) | (-0.0620, -0.1977, -0.9783) | DIP: cross-section minimum (plate seam) on the free finger, perpendicular to the finger centre line |
| 22 | `Right_C0_body` | (-0.2164, +0.0415, +0.4838) | (-0.5088, +0.0140, -0.8607) | body cut: where the arm loop separates from the torso (armpit), perpendicular to the upper-arm axis |
| 23 | `Right_CF0_capeflap` | (-0.2311, +0.0419, +0.4589) | (-0.5088, +0.0140, -0.8607) | cape-flap cut (top): only the cape loop is cut, just below where the cape is fused to the deltoid |
| 24 | `Right_CF1_capeflap` | (-0.2907, +0.0432, +0.3558) | (-0.5390, +0.0460, -0.8410) | cape-flap cut (bottom): only the cape loop, just above where the flap tip fuses to the elbow armour |
| 25 | `Right_C1_shoulder_upper` | (-0.2352, +0.0420, +0.4520) | (-0.5088, +0.0140, -0.8607) | bottom edge of the shoulder plate / start of the upper-arm plates |
| 26 | `Right_C2_upper_elbow` | (-0.2896, +0.0431, +0.3575) | (-0.5390, +0.0460, -0.8410) | cross-section neck above the elbow joint (top of the olecranon plate) |
| 27 | `Right_C3_elbow_forearm` | (-0.3421, +0.0316, +0.2834) | (-0.5677, +0.0623, -0.8209) | below the elbow mechanism, tilted ~16 deg so it passes under the front hex block and the olecranon plate |
| 28 | `Right_C4_forearm_wrist` | (-0.4644, -0.0382, +0.1050) | (-0.5397, -0.3298, -0.7746) | seam between gauntlet and wrist cuff ring |
| 29 | `Right_C5_wrist_hand` | (-0.4812, -0.0484, +0.0810) | (-0.5397, -0.3298, -0.7746) | groove (cross-section minimum) between wrist cuff and hand |
| 30 | `Right_MCP_fingers` | (-0.5325, -0.0631, +0.0213) | (-0.8750, -0.0787, -0.4777) | tilted plane through the back-of-hand plate edge (dorsal) and the palm lip (palmar) |
| 31 | `Right_Thumb_root` | (-0.4776, -0.1173, +0.0301) | (+0.0555, -0.5513, -0.8325) | where the thumb cross-section separates from the palm |
| 32 | `Right_Thumb_MCP` | (-0.4766, -0.1297, +0.0125) | (+0.0319, -0.6010, -0.7986) | thumb knuckle: cross-section minimum at 2.5 cm along the free thumb |
| 33 | `Right_Thumb_IP` | (-0.4762, -0.1411, -0.0018) | (+0.0106, -0.6437, -0.7652) | thumb IP: proportional estimate at 4.4 cm (no clear seam) |
| 34 | `Right_Mid_Ring_Middle` | (-0.5348, -0.0722, -0.0226) | (+0.3820, -0.9185, +0.1020) | groove midline plane between ring and middle finger (fused zone only) |
| 35 | `Right_Mid_Pinky_Ring` | (-0.5380, -0.0467, -0.0129) | (+0.3561, -0.9331, +0.0498) | groove midline plane between pinky and ring finger (fused zone only) |
| 36 | `Right_Mid_Middle_Index` | (-0.5266, -0.0973, -0.0236) | (+0.3850, -0.9165, +0.1083) | groove midline plane between middle and index finger (fused zone only) |
| 37 | `Right_Pinky_PIP` | (-0.5414, -0.0363, -0.0159) | (-0.3122, -0.0094, -0.9500) | PIP: bisector plane at the centre-line bend of the finger (inside fused zone) |
| 38 | `Right_Pinky_DIP` | (-0.5430, -0.0378, -0.0388) | (+0.1064, -0.0606, -0.9925) | DIP: cross-section minimum (plate seam) on the free finger, perpendicular to the finger centre line |
| 39 | `Right_Ring_PIP` | (-0.5484, -0.0641, -0.0195) | (-0.2914, -0.1692, -0.9415) | PIP: bisector plane at the centre-line bend of the finger (inside fused zone) |
| 40 | `Right_Ring_DIP` | (-0.5498, -0.0675, -0.0475) | (+0.1361, -0.1128, -0.9843) | DIP: cross-section minimum (plate seam) on the free finger, perpendicular to the finger centre line |
| 41 | `Right_Middle_PIP` | (-0.5469, -0.0908, -0.0165) | (-0.3062, -0.2407, -0.9210) | PIP: bisector plane at the centre-line bend of the finger (inside fused zone) |
| 42 | `Right_Middle_DIP` | (-0.5508, -0.0965, -0.0473) | (+0.0786, -0.1380, -0.9873) | DIP: cross-section minimum (plate seam) on the free finger, perpendicular to the finger centre line |
| 43 | `Right_Index_PIP` | (-0.5421, -0.1187, -0.0156) | (-0.2804, -0.3045, -0.9103) | PIP: bisector plane at the centre-line bend of the finger (inside fused zone) |
| 44 | `Right_Index_DIP` | (-0.5454, -0.1233, -0.0395) | (+0.1081, -0.0967, -0.9894) | DIP: cross-section minimum (plate seam) on the free finger, perpendicular to the finger centre line |

The "point" of the elbow/wrist/finger cuts is the joint centre used (cross-section centroid on the limb or finger centre line).

## Parts

| object | tris | cap tris | pivot (Blender) |
|---|---|---|---|
| `Left_01_Shoulder` | 9,678 | 1,329 | (+0.2332, +0.0409, +0.4938) |
| `Left_02_UpperArm` | 16,894 | 764 | (+0.2339, +0.0450, +0.4513) |
| `Left_03_Elbow` | 21,812 | 811 | (+0.2903, +0.0455, +0.3592) |
| `Left_04_Forearm` | 27,944 | 676 | (+0.3410, +0.0340, +0.2828) |
| `Left_05_Wrist` | 5,122 | 528 | (+0.4641, -0.0394, +0.1053) |
| `Left_06_Hand` | 9,954 | 645 | (+0.4799, -0.0493, +0.0805) |
| `Left_Index_01_Proximal` | 2,502 | 368 | (+0.5266, -0.1038, +0.0164) |
| `Left_Index_02_Middle` | 1,238 | 236 | (+0.5436, -0.1190, -0.0206) |
| `Left_Index_03_Distal` | 1,302 | 90 | (+0.5458, -0.1239, -0.0397) |
| `Left_Middle_01_Proximal` | 2,956 | 522 | (+0.5298, -0.0795, +0.0186) |
| `Left_Middle_02_Middle` | 1,792 | 318 | (+0.5495, -0.0922, -0.0214) |
| `Left_Middle_03_Distal` | 1,272 | 89 | (+0.5515, -0.0968, -0.0492) |
| `Left_Pinky_01_Proximal` | 2,406 | 402 | (+0.5302, -0.0350, +0.0125) |
| `Left_Pinky_02_Middle` | 790 | 165 | (+0.5418, -0.0369, -0.0215) |
| `Left_Pinky_03_Distal` | 1,156 | 77 | (+0.5429, -0.0380, -0.0382) |
| `Left_Ring_01_Proximal` | 2,694 | 529 | (+0.5305, -0.0559, +0.0163) |
| `Left_Ring_02_Middle` | 1,622 | 271 | (+0.5484, -0.0647, -0.0197) |
| `Left_Ring_03_Distal` | 1,256 | 85 | (+0.5501, -0.0674, -0.0475) |
| `Left_Thumb_01_Metacarpal` | 1,434 | 229 | (+0.4770, -0.1169, +0.0306) |
| `Left_Thumb_02_Proximal` | 1,136 | 204 | (+0.4758, -0.1309, +0.0138) |
| `Left_Thumb_03_Distal` | 1,000 | 95 | (+0.4762, -0.1410, -0.0013) |
| `Right_01_Shoulder` | 12,826 | 1,529 | (-0.2384, +0.0349, +0.4967) |
| `Right_02_UpperArm` | 17,852 | 776 | (-0.2341, +0.0445, +0.4514) |
| `Right_03_Elbow` | 26,780 | 991 | (-0.2906, +0.0466, +0.3583) |
| `Right_04_Forearm` | 29,120 | 738 | (-0.3413, +0.0337, +0.2830) |
| `Right_05_Wrist` | 4,994 | 523 | (-0.4636, -0.0397, +0.1051) |
| `Right_06_Hand` | 10,164 | 604 | (-0.4797, -0.0502, +0.0807) |
| `Right_Index_01_Proximal` | 2,346 | 345 | (-0.5260, -0.1043, +0.0161) |
| `Right_Index_02_Middle` | 1,524 | 259 | (-0.5425, -0.1178, -0.0158) |
| `Right_Index_03_Distal` | 1,352 | 88 | (-0.5458, -0.1235, -0.0396) |
| `Right_Middle_01_Proximal` | 2,474 | 449 | (-0.5294, -0.0790, +0.0183) |
| `Right_Middle_02_Middle` | 1,902 | 305 | (-0.5466, -0.0910, -0.0166) |
| `Right_Middle_03_Distal` | 1,374 | 77 | (-0.5518, -0.0966, -0.0474) |
| `Right_Pinky_01_Proximal` | 1,698 | 344 | (-0.5302, -0.0347, +0.0124) |
| `Right_Pinky_02_Middle` | 1,428 | 279 | (-0.5415, -0.0373, -0.0159) |
| `Right_Pinky_03_Distal` | 1,124 | 77 | (-0.5436, -0.0382, -0.0389) |
| `Right_Ring_01_Proximal` | 2,334 | 475 | (-0.5311, -0.0540, +0.0173) |
| `Right_Ring_02_Middle` | 1,558 | 272 | (-0.5482, -0.0640, -0.0196) |
| `Right_Ring_03_Distal` | 1,372 | 82 | (-0.5507, -0.0677, -0.0476) |
| `Right_Thumb_01_Metacarpal` | 1,388 | 219 | (-0.4773, -0.1170, +0.0299) |
| `Right_Thumb_02_Proximal` | 1,150 | 204 | (-0.4762, -0.1307, +0.0132) |
| `Right_Thumb_03_Distal` | 930 | 94 | (-0.4760, -0.1410, -0.0018) |

Total: Left 115,960 tris, Right 125,690 tris (incl. caps).

## Verification (all numbers measured)

* **Left**: 21 parts, all watertight (0 non-manifold, 0 boundary, 0 inconsistent-winding edges). Arm copy `ARM_L_work` has 99,851 original-surface faces; the parts contain 103,444 original-surface faces + 8,345 cap faces (faces on a cut are split in two). Area of original surface: work 0.248140320 m^2 vs parts 0.248140319 m^2 (relative diff 3.9e-09; max per-source-face diff 3.2e-10 m^2). Source faces missing: 0, extra: 0; 96,276 source faces lie in exactly one part, 3,575 were split by a cut plane. Max distance of any part vertex from the source surface: 6.1e-08 m.
* **Right**: 21 parts, all watertight (0 non-manifold, 0 boundary, 0 inconsistent-winding edges). Arm copy `ARM_R_work` has 109,160 original-surface faces; the parts contain 112,744 original-surface faces + 8,641 cap faces (faces on a cut are split in two). Area of original surface: work 0.264034011 m^2 vs parts 0.264034009 m^2 (relative diff 8.1e-09; max per-source-face diff 2.5e-10 m^2). Source faces missing: 0, extra: 0; 105,610 source faces lie in exactly one part, 3,550 were split by a cut plane. Max distance of any part vertex from the source surface: 6.4e-08 m.
* All 42 `.gltf` files parsed: buffers match `byteLength`, indices in range, NORMAL + TEXCOORD_0 present, all image URIs resolve to `textures/`. All 42 re-imported into a scratch scene with Blender's glTF importer: world bounding boxes and pivots identical to the source objects (difference 0).
* `Mesh_0` after all work: 602,779 verts, 1,205,606 faces, bbox unchanged, vertex-coordinate and UV checksums identical, no modifiers.
* Backup of the untouched scene: `C:\Users\Tonyt\Downloads\Crimson_Shadow_Sentinel_extracted\Crimson_Shadow_Sentinel_ORIGINAL_backup.blend`.

## Approximations and flags

* **Thumb IP** (both hands): no seam visible or measurable; placed at 4.4 cm along the 6.2 cm free thumb.
* **Right index DIP**: no cross-section minimum on the right index; mirrored from the left index DIP.
* **Finger PIP joints** lie inside the zone where the proximal phalanges are fused side by side; placed at the measured bend of the finger centre line (lobe centres). There is no geometric crease there to snap to, so treat the PIP position as a best estimate.
* **DIP joints** are on the cross-section minimum. On the right ring and middle finger a painted/shallow seam on the back of the finger appears roughly 2-4 mm more distal than the cut in close-up pictures (`_inspection/R_06_...`); not corrected.
* **Fused fingers**: proximal phalanges (and the knuckle caps) of the four fingers are one surface; they were separated along planes through the measured grooves. A few small extra contact bridges between fingers were also cut (chosen automatically so that each cut gives exactly two pieces and no slivers). The 01_Proximal parts therefore have flat side caps.
* **Elbow C3** is tilted ~16 deg; the olecranon plate overlaps the forearm plates, so the plane still crosses the lower edge of that plate on the back.
* **Cape stubs** on both shoulders and a cloth fin on `Right_03_Elbow` (see above).
* Caps are flat, textured with a uniform dark patch; they are hidden when parts are assembled.
* On the right side the body-cut region crop contained one isolated triangle (a crop artefact, not on the arm); it was discarded.

## Loading in Bevy (illustrative, not compiled)

```rust
// illustrative only - not compiled. Loading all 42 parts at the origin reassembles both arms in place.
let elbow = asset_server.load(GltfAssetLabel::Scene(0).from_asset("Arms/Left/03_Elbow/Left_03_Elbow.gltf"));
// spawn `elbow` with the scene-root component of your Bevy version (Bevy 0.20: `WorldAssetRoot`)
```
Each glTF node already carries the pivot translation, so rotating a part's root entity rotates it about its proximal joint.

## File sizes

* `Left`: 3.07 MB
* `Right`: 3.32 MB
* `textures`: 11.21 MB
* `_inspection`: 50.38 MB
* `Arms_Separated.blend`: 84.43 MB
* `manifest.json`: 0.06 MB
* total `Arms/` (before this README): 152.49 MB
