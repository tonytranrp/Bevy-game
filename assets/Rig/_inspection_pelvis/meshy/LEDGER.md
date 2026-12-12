# Meshy ledger — v7 pelvis (agent R, 2026-12-09/10)

Client: `assets/Rig/scripts/pelvis_meshy.py` (headless Blender; the key is read from the Blender MCP add-on
preference `meshy_api_key` inside the Blender process and never printed, logged or written). API: v1 endpoints
(`/openapi/v1/...`, still served until 2027-03-15; v2 is GA since 2026-12-02 and renames fields). Models: geometry
`latest` = `meshy-7.5` (newest; docs/api/models + changelog 2026-12-04, read 2026-12-10); texture `meshy-7` (the
default and only PBR texture model for 7.5; retexture `latest` = Meshy 7). Prompts describe the robot part only;
no personal data is sent. Downloads: only the result URLs of these tasks, into `scratchpad/rig_R/meshy/<task_id>/`,
imported into Blender as data. Times are UTC 2026-12-10 (local HST 2026-12-09 14:49-14:58).

Balance at the start: 2112 credits (monthly 362 + permanent 1750). Balance at the end: 2047 (after v7.1). Spent: 65.

| # | Time | Endpoint | Model / settings | Input / prompt | Task id | Status | Credits (balance before -> after) | Result files | Used | Reason |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 00:49 | multi-image-to-3d | `latest` (ran as meshy-7.5: response `geometry_resolution 4k`, `ultra_mode true`), texture meshy-7, `enable_pbr`, `texture_resolution 2k`, `should_remesh false` | 4 blockout renders of the actuator (`motor/ref_front, ref_threequarter, ref_side, ref_back.jpg`, made by `pelvis_motor_blockout.py`) + texture_prompt: "Compact robotic hip actuator drum for an armoured sci-fi combat robot. Outer stator ring in dark gunmetal satin painted armour with scuffed worn edges showing bare steel, eight machined steel hex bolts around the rim, a thin crimson red accent line ring inside the rim. Inner rotor disc in near-black anodised metal with six radial spokes and a polished machined steel hub with small bolts. Cylindrical housing in dark gunmetal with fine panel lines, two short steel cable ports at the back. Hard-surface mech part, crisp bevels, realistic PBR materials, no text, no logos." | 01a25d6d-0b2d-7660-906a-5193c9e1309c | SUCCEEDED (138 s) | 35 (2112 -> 2077) | model.glb 50.9 MB (1,555,568 tris), base / metallic / roughness / normal 2048 | geometry yes | Clean drum, rim bolts, spokes, hub, cable ports as designed. Its texture came out light steel grey, too bright next to the armour -> task 2 |
| 2 | 00:53 | retexture | `latest` (Meshy 7), `input_task_id` = task 1, `enable_original_uv true`, `enable_pbr`, 2k | style image `motor_retexture/style_reference.jpg` (a 400 px crop of the EEVEE render of the left hip armour, before/zoom_side_L_rest) + text_style_prompt: "Robotic hip actuator in the same finish as the reference armour: very dark gunmetal satin paint, near black, subtle scratches, worn lighter steel on the bevelled edges, thin crimson red accent line ring, machined bare-steel bolts and hub, black rotor disc. Realistic PBR." (the v1 API uses the image when both are sent) | 01a25d71-55f7-7515-8d19-0d2c9ea1ae82 | SUCCEEDED | 10 (2077 -> 2067) | model.glb 52.0 MB + 4 maps 2048 | YES: both hip motors (decimated to 18,000 tris per side, split stator / rotor) | Matches the armour: dark gunmetal crackle, worn edges, a red light in the hub like the sculpt's hip boss |
| 3 | 00:54 | retexture | `latest` (Meshy 7), `model_url` = our proxy (data URI, 4.8 MB glb, 67,699 tris: every wall / lip / liner / window fill + the 4 hip ball / socket spheres in ONE smart-UV atlas), `enable_original_uv true`, `enable_pbr`, 2k | same style image + text_style_prompt: "Inner under-structure of an armoured robot hip, seen through the gaps between armour plates: very dark gunmetal machined metal and black rubberised joint lining, fine panel seams, small recessed bolts, subtle edge wear, a few thin crimson accent lines, matte and dark like the reference armour. Realistic PBR, no text, no logos." | 01a25d72-3fb7-74c5-9d5c-13f5021c0329 | SUCCEEDED | 10 (2067 -> 2057) | 4 maps 2048 painted in our atlas (model.glb not used) | YES: material `Pelvis_Fill` on every fill object and the hip ball / socket | Dark speckled gunmetal, panel grid on the spheres; reads as dark machinery in every gap, no grey / untextured surface left |
| 4 | 2026-12-10 (v7.1) | retexture | `latest` (Meshy 7), `model_url` = v7.1 proxy (8.9 MB glb, 101,103 tris: double-sided walls, plate skins, belt / centre inner shells, cuff caps, motor bezels, window cups, hip ball / socket in one smart-UV atlas), `enable_original_uv true`, `enable_pbr`, 2k | same style image + text_style_prompt: "Inner structure and edge thickness of armoured robot hip plates: very dark gunmetal machined metal, black rubberised joint lining, thin machined bezel rings with small bolts, fine panel seams, subtle edge wear, a few thin crimson accent lines, matte and dark like the reference armour. Realistic PBR, no text, no logos." | 01a25e25-2214-72e6-9eba-1510d7d74c36 | SUCCEEDED | 10 (2057 -> 2047) | 4 maps 2048 in our atlas | YES: material `Pelvis_Fill` (v7.1 replaces task 3's maps: the atlas changed with the new fill geometry) | |

Not started (with reasons): no text-to-3d (good reference images existed); no remesh (Blender decimate to the
budget kept the Meshy UVs); no separate side-card job: the "grey card" is the planar stump cap of the right back
belt pouch, an internal face between the pouch and its stump; v7 deletes both caps (pouch and torso stump now meet
seamlessly, both rigid on Pelvis), so there is no card left to texture or replace.

v7.2 (2026-12-10, round 3): no new Meshy task. COORD asked for fills in the ARMOUR material and texture ("Meshy
retexture to match"); the exact match is the armour itself, so every fill now uses the armour's own materials and
maps (Material.050 / Body_Armour_Torso / Material.001, UVs projected from the armour it sits under; the round hip
balls and cuff caps use mirrored tiles of a plain cuff-texture patch). Task 3 / 4 maps (Pelvis_Fill) are no longer
used and were removed from the blend; tasks 1 / 2 (the hip motors) are unchanged. Credits spent in v7.2: 0
(balance stays 2047).

Round 4 (2026-12-11, agent R): no task started. `pelvis_meshy.py` now speaks API v2 (`/openapi/v2/...`, tasks read
from `/openapi/v2/tasks/<id>`, model data URIs as `model/gltf-binary`); docs read: models (meshy-7.5 = `latest`,
texture `meshy-7`), changelog to 2026-12-11, image / multi-image / text-to-3d, retexture (`texture_prompt`,
`texture_image_url`, `uv_mode`), remesh, balance. Balance read via v2: 2,047 (monthly 297 + permanent 1,750); spent 0.
Why none: the part that would have had a Meshy texture (a ball-joint housing) failed its geometry test (LOG "B2"), and
the pouch-mount face was fixed with the armour's own maps (brief D7).
