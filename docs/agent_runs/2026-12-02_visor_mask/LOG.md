# LOG — visor glow mask

## 1. Mandatory reading

- `CLAUDE.md`: five layers utils <- sdk <- events <- logic <- scene; third-party crates only in sdk; no unwrap/expect/panic in systems; tuning in settings/RON; never modify Mesh_0 / existing glTF/texture files.
- `README.md`: front-end flow (boot -> title moment -> hand-off -> lobby), loading plan stages (add a stage = CollectionKey + AssetCollection + RON entry), dev env vars `SENTINEL_AUTO_CONTINUE_SECS` etc., Pictures/ git-ignored.
- skill `bevy` (router): 0.20 rules (MessageReader, WESL, no unwrap).
- skill `bevy-pbr-materials`: StandardMaterial, custom `Material` + WESL (`import bevy_pbr::render::...`), bloom luma linear.
- skill `bevy-assets`: `load_builder().with_settings(|s: &mut ImageLoaderSettings| s.is_srgb = false)`; `load_with_settings` is gone in 0.20.
- skill `bevy-custom-assets`: `LoadContext::load_builder` for dependencies with settings.
- skill `bevy-rendering` / `bevy-cameras`: Hdr is `bevy::camera::Hdr`; no emissive specifics.
- skill `bevy-testing`: minimal App + `update()`, no sleeps.
- skill `bevy-migration-0-19-to-0-20`: WESL; JPEG joins default processor list (only with asset processing; this repo runs unprocessed: `DefaultPlugins` default AssetMode).
- bevy_pbr 0.20.1 `render/pbr_fragment.wesl:325-327`: `emissive = vec4(emissive.rgb * textureSampleBias(emissive_texture, ...).rgb, emissive.a)` -> the texture MULTIPLIES `StandardMaterial::emissive` per channel.
- bevy_pbr 0.20.1 `render/pbr_functions.wesl:821,832`: `emissive_light = emissive.rgb * output_color.a; emissive_light *= mix(1.0, view.exposure, emissive.a)` with `emissive.a = emissive_exposure_weight` (`pbr_material.rs:1210-1211`, default 0.0) -> with the default weight the emissive is NOT scaled by exposure (value goes straight into the HDR target before tonemapping).
- bevy_image 0.20.1 `image_loader.rs:171-181`: `ImageLoaderSettings::default()` = `is_srgb: true`, `asset_usage: MAIN_WORLD | RENDER_WORLD`, `expand_grayscale: true`; `image_texture_conversion.rs:26-33,55-75`: Luma8 is expanded to RGBA8 and then `is_srgb` picks `Rgba8UnormSrgb` vs `Rgba8Unorm`.
- bevy_gltf 0.20.1 `loader/mod.rs:1210,1255-1262,2030-2035`: glTF images are loaded with `is_srgb = !linear_textures` (base colour and emissive sRGB; normal/MR/occlusion linear) and `asset_usage = settings.load_materials` (default `MAIN_WORLD | RENDER_WORLD`, `bevy_asset render_asset.rs:40-48`) -> the head's base colour pixels ARE readable in the main world at runtime.
- `src/scene/characters/sentinel/frontend.rs`: `clone_visor_materials` (Update, FrontEnd) clones every StandardMaterial under the `VisorPart` (`Body_Head`), sets `emissive_texture = base_color_texture`, `emissive = visor_emissive(power)`; `glow_visor` (PostUpdate, on `Changed<GlowDriver>`) updates `emissive`.
- `src/sdk/assets/frontend/{mod,schema,validate}.rs`: `CharacterTuning { lobby_yaw_degrees, visor_part, visor_color, visor_peak_nits }`, `validate_character` (unit colour, non-negative nits, ASCII name), `FrontEndError::{BadNumber, BadText, ...}`, `fallback()` (peak 0).
- `assets/config/frontend.ron`: `visor_color (1.0, 0.1, 0.06)`, `visor_peak_nits 400.0`; bloom rest 0.08, pulse 0.25, threshold 1.0, softness 0.4.
- `src/scene/ui/frontend/drivers.rs`: `GlowDriver { visor, pulse }` animated by the clips; `VisorGlow` boot rest 0, lobby rest 1.
- `src/scene/world/frontend/camera.rs`: Camera3d + Hdr + Bloom(Additive, threshold) + DoF; no `Exposure` component (default).
- `src/sdk/assets/handles/*`, `stages.rs`, `plan.rs`: collections `UiFonts`, `CharacterManifests`, `ClothAssets`, `MenuSceneAssets`, `GameAssets`; `CollectionKey` dispatched in `stages.rs` (load/finish/skip).
- `assets/config/loading_plan.ron`: Boot stages fonts, manifests, armour_parts (after manifests, skippable), cape_cloth, valley_scene (after armour_parts, MenuScene, currently empty, skippable).
- `F/DESIGN.md` §9-14, `F/LOG.md` §3: old visor = base colour as emissive (deviation noted: "a real emissive mask would be an asset task"); capture with `capture.sh` / `capture_fast.ps1`; env `SENTINEL_AUTO_CONTINUE_SECS`.
- Head asset `assets/Body/Head/Body_Head.gltf`: ONE mesh, TWO primitives:
  - primitive 0 (7415 verts, 13427 tris) material 0 `Material.001`: base colour `../textures/Image_0.jpg` (2048², the ORIGINAL Meshy atlas, shared with Body_Torso), normal `Image_2.png`, MR `texture_0_metallic-texture_0_roughness.png`;
  - primitive 1 (33348 verts, 45405 tris) material 1 `Body_Armour_Head`: `Body_Armour_Head_basecolor.jpg` (512²), `_normal.png`, `_metallicRoughness.png`.
  - Both TEXCOORD_0 only; no emissive texture/factor in the file.
- md5 before (must stay identical): Body_Head.gltf 49d49538a7eee4996e44f44366739ace, Body_Head.bin faafeb1795f9c7eec7fcd3db29a97e45,
  Body_Armour_Head_basecolor.jpg 2bc7a42b1af63b388202af53b4c69b25, _metallicRoughness.png 130152eb974f364ae9990e92ed281164,
  _normal.png 9ff0a7860757c1ae04a751c1537b60f0, Image_0.jpg 57e35b67a4794213ad4b9d17da3e9b6d, Image_2.png 2182585314a02ab6dfce0fc47299b7e4,
  texture_0_metallic-texture_0_roughness.png 5ebcca22cdc43b3f59a4bffd3ddd4a3a.

## 2. Texture analysis (scripts in W/scripts, pictures in W/analysis; every picture opened)

- Image_0.jpg 2048x2048 RGB (JFIF, no ICC -> sRGB), Body_Armour_Head_basecolor.jpg 512x512 RGB.
- `head_basecolor_x2.png` (opened): the 512² helmet texture is dark grey noise / smeared projection, NO red at all.
- `uvcover_prim0_small.png` (opened): prim 0 uses 8 small islands of Image_0 (36,138 texels = 0.86 % of the atlas;
  + the neck cap, 2176 tris collapsed on texel (1200,16)). prim 1 covers 50.2 % of the 512² texture.
- Islands -> 3D (barycentric texel->position, local head coords: +x = character left, +y up from the 0.662 pivot,
  +z = front): i7 = face front x -0.047..0.036, y 0.094..0.16, z 0.134..0.161; i6 = left face/temple
  (x 0.005..0.086); i2 = right temple; i5 = right cheek side; i4/i3/i8/i10 = lower face/chin.
- Crops `island7_x6.png`, `island6_x3.png`, `island2_x4.png` (opened): soft red glows with a WHITE-HOT centre
  (eye slit, island 7 lower left; island 6 lower left), small red glows at the temples, a red streak on the
  island-7 edge; dark red grime/rivet rings in islands 2 and 6. i3/i4/i5 have no red.
- `old_boot_head_x7.png` (frame at 99 %, visor off) and `old_push74.png` (push-in, visor on), opened: unlit the
  face shows two red eye slits; lit, the WHOLE face plate is a pink-white blob, the eyes are white.
- Inside the head islands: value p50 0.17 / p90 0.24 / p99 0.78; red_excess (R - max(G,B)) p50 -0.01 / p99 0.36;
  red texels (red_excess > 0.1) have a bimodal value histogram [0,6,79,267,231,149,131,149,270,10] (bins of 0.1):
  dim red grime 0.2-0.5, glows 0.7-0.9.
- Eye blob texel dump (x 1829..1861, y 1183..1199): ring R 200-236 with red_excess 0.35-0.53, core R ~200 with
  red_excess 0.01-0.1 (white) -> per-pixel redness leaves a hole; hole fill needed.
- `redness_map.png` / `redness_map_head.png`: false colour of red_excess (black < 0, red 0.2, yellow 0.4, white 0.6).
- Candidates (score = smoothstep(r0,r1,red_excess) * smoothstep(v0,v1,R), + fill of enclosed holes with
  smoothstep(v0,v1,max)), texels > 0.5 inside the head / weight sum as % of the head's prim-0 texels:
  - loose r 0.05-0.20 v 0.30-0.50: 977 / 2.72 %  (no fill 889)
  - mid   r 0.10-0.25 v 0.35-0.60: 810 / 2.23 %  (no fill 697) - picks a dull rivet ring in island 6
  - tight r 0.15-0.30 v 0.45-0.70: 650 / 1.79 %  (no fill 514)
  - strict r 0.20-0.35 v 0.55-0.80: 516 / 1.42 % (no fill 357) - eats the soft rim of the slits
  Overlays opened (`overlay_<set>_<crop>_x<n>.png`): tight = both eye slits incl. white cores, the two temple
  glows, the island-7 edge streak; no grime, no grey metal.
- Holes of the tight solid mask (whole atlas): 7, sizes 74 (right eye core, mean value 0.81), 62 (left eye core,
  0.81), others 1-2 texels outside the head -> max hole size 256 is a safe guard.
- 3D of the tight mask blobs: eye slits at x -0.045..-0.021 and 0.021..0.046, y 0.098..0.116, z 0.141..0.154
  (front face, symmetric = the two eyes); temple glows at x +-0.08, y 0.12, z 0.096..0.106; small outer-eye
  extensions at x -0.047 / +0.07. World eye height = 0.9514 + 0.662 + 0.107 = 1.72 m (visor_point y 1.75).

## 3. Method (DESIGN.md §3): A, baked mask, generator in Rust (`tools/visor_mask`, workspace member)

- Generator output (`cargo run -p visor_mask`): 2048x2048 L8, 27.2 KB, md5 d991e856318a8691e057a66c0b077a9b;
  2335 texels > 0, 1252 > 0.5, weight 1288 texels (0.031 % of the atlas).
- vs the Python `tight` candidate: mean abs diff 6e-6 (25 texels differ > 0.1: JPEG decoder (zune vs libjpeg) and
  the final "lift the glow texels touching a core" step, added after seeing grey specks inside the cores in
  `final_eye_left_i6_x10.png` (first version); re-opened: cores now solid).
- Head stats: prim-0 UV islands 36,138 texels: 850 > 0, 650 > 0.5, weight 656 = 1.82 % of the face texels;
  soft-edge texels (0.02..0.98) 295; neck-cap texel = 0. 3D (7-point supersampled per triangle): 7.49 cm² glowing
  = 1.59 % of the face primitive (471 cm²) = 0.48 % of the whole head surface (1576 cm²).
- 3D blobs (> 0.5): right eye x -0.045..-0.021, left eye x 0.021..0.046 (y 0.098..0.116, z 0.141..0.154, front),
  temples x +-0.08 y 0.12, outer-eye streaks x -0.047 and 0.021..0.023.
- Pictures opened: `final_eye_right_i7_x7.png`, `final_eye_left_i6_x10.png`, `final_temple_right_i2_x7.png`,
  `final_face_front_i7_x6.png`: mask = the slits incl. white cores, temple glows; nothing on grey metal/grime.

## 4. Implementation

- Bevy: `server.get_path(base_color_texture)` for the face material = `Body/textures/Image_0.jpg` (test
  `real_head_material_and_mask` against the real glTF); helmet = `Body/textures/Body_Armour_Head_basecolor.jpg`.
- Mask loads as `Rgba8Unorm` (asserted), same size as Image_0 (asserted).
- Stage `visor_glow` completes in 0.06-0.10 s (4 runs), in parallel with fonts/manifests.

## 5. Tests / lint (final)

- `cargo clippy --all-targets`: Finished, 0 warnings. `cargo clippy --all-targets --features dev`: Finished, 0 warnings.
  `cargo clippy -p visor_mask --all-targets`: 0 warnings. `cargo build`: Finished.
- `cargo test`: 68 passed (64 before + visor.rs 2 + frontend.rs 2; validate.rs number_errors extended with the visor
  colour/nits cases). `cargo test -p visor_mask`: 5 passed (score, smoothstep, params, core fill, committed == regenerated).
  `cargo run -p visor_mask -- --check`: up to date.

## 6. Visual proof (captures in W/captures, capture.sh = F/capture_fast.ps1 first, then the dev exe; sheets opened)

- before1 (HEAD, 400 nits, base colour as emissive): whole face plate pink-white blob (title, push-in, lobby).
- Peak nits sweep (push-in hold crop 520..760 x 320..440, `cmp_push_nits.png` opened): pixels R>=180 / near-white
  (min channel >= 205..245): 6 nits 1460 / 0; 12 nits 1568 / 0; 20 nits 1751 / 395; 60 nits 2436 / 512.
  Chosen 12 nits: brightest without white clipping; lobby crop (`cmp_lobby_nits.png`) reads as red glowing slits.
- final (12 nits): sheet opened; ramp crops `ramp_final.png` vs `ramp_before.png` opened: frame 38 (loading 99 %)
  identical in both (no glow), glow ramps in 42 -> 45, holds in the lobby.
- Glowing pixels (R>=180 & R-max(G,B)>=30, or min(R,G,B)>=200) in the head crop, before -> after:
  loading 99 % 102 -> 102; title moment 1451 -> 146 (near-white 353 -> 6); push-in hold 28394 -> 3257
  (near-white 5960 -> 0; the 3257 include the red rim light on the hood, also in "before"); lobby 1461 -> 148.
- ingame run (auto continue/ready/return): in game = first-person test level, no Sentinel model, nothing glows;
  return trip: lobby head glows from its first frame (`return_trip.png`).
- nomask run (mask file moved away, then restored, md5 unchanged): stage visor_glow fails, 1 retry, blocked with the
  standard error panel (Retry/Skip/Quit); nomask_skip run (sent "s" to the game window): "skipped by the player",
  one warning "visor glow mask is not loaded ...", no panic, cinematic and lobby without any glow (sheet opened).
- Boot time ("loading screen Boot finished in"): before 3.90 / 3.20 / 2.99 / 3.68 s (mean 3.44);
  after 3.80 / 3.29 / 3.10 / 3.73 s (mean 3.48); nits runs 4.07 / 3.52 / 3.68 / 3.40. Same within run-to-run noise.
- Saved: REPO/Pictures/visor_mask_before_after.png (4 rows: loading, title, push-in, lobby; before | after, zoomed,
  with counts), visor_mask_pushin.png (final frame 76), visor_mask_lobby.png (final frame 150). All opened.
- md5 after: all original head/texture files identical to §1.
