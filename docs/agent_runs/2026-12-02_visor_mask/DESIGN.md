# DESIGN — visor glow mask

## 1. What the head really is (measured, see LOG.md §2)

- `Body_Head.gltf` = one mesh, two primitives:
  - prim 0, material `Material.001`, base colour **`Body/textures/Image_0.jpg`** (2048², the original Meshy atlas,
    shared with `Body_Torso`): the kept original faces = face plate, eye slits, temples (8 UV islands, 36,138 texels =
    0.86 % of the atlas) + the neck cap (all its UVs on one texel).
  - prim 1, material `Body_Armour_Head`, base colour `Body_Armour_Head_basecolor.jpg` (512²): the rebuilt helmet / neck.
    **No red at all** (dark grey only; picture `analysis/head_basecolor_x2.png`).
- So the eye slits are red glows painted into `Image_0.jpg`, inside the face islands. Today's clone multiplies the
  emissive by the base colour of BOTH materials: the whole face plate (and the helmet) glows.
- The painted glows have **white-hot cores** (centre R≈G≈B≈200/255, red ring around): a per-pixel redness score
  alone gives a ring with a dark hole. The core must be filled from its neighbourhood.

## 2. Bevy 0.20.1 facts that decide the method

- `bevy_pbr/src/render/pbr_fragment.wesl:325-327`:
  `emissive = vec4(emissive.rgb * textureSampleBias(emissive_texture, emissive_sampler, uv, bias).rgb, emissive.a);`
  -> the emissive texture is a per-channel MULTIPLIER of `StandardMaterial::emissive`; sampled through the texture
  view, so an `*UnormSrgb` texture is decoded to linear first, an `*Unorm` one is used as stored.
- `bevy_pbr/src/render/pbr_functions.wesl:821,832`: `emissive_light = emissive.rgb * alpha;
  emissive_light *= mix(1.0, view.exposure, emissive.a)` with `emissive.a = emissive_exposure_weight` (default 0,
  `pbr_material.rs:1210-1211`): the emissive goes into the HDR target unscaled by exposure, then bloom (threshold 1.0)
  and tonemapping.
- `bevy_image` 0.20.1: `ImageLoaderSettings::default()` = `is_srgb: true`, `expand_grayscale: true`,
  `asset_usage: MAIN_WORLD | RENDER_WORLD`; a Luma8 PNG is expanded to RGBA8 and `is_srgb` picks
  `Rgba8UnormSrgb` / `Rgba8Unorm` (`image_texture_conversion.rs:26-75`).
- `bevy_gltf` 0.20.1: glTF images load with `is_srgb = !linear_textures` and `asset_usage = load_materials`
  (default MAIN|RENDER): the base colour pixels are in the main world (method B is possible).
- `bevy_asset` 0.20.1: `load_builder().with_settings(..)` stores a meta transform on the handle; `reload` reuses it
  (`server/mod.rs:576-586`), so a retried load keeps the linear setting.
- `bevy_asset_loader` 0.28 derive: its `image(..)` attribute only sets sampler / array layers, not `is_srgb`
  -> the mask collection implements `AssetCollection` by hand (two small fns).

## 3. Methods compared

| | A. Baked mask file (generator in `tools/`) | B. Runtime CPU mask from the loaded image | C. Shader (`ExtendedMaterial`) |
|---|---|---|---|
| Correctness | Any neighbourhood op offline: hole fill of the white cores (bounded size), soft edges. Verified texel by texel against the 3D UVs before shipping. | Same maths possible, but hole fill = flood fill over 4 M texels in a system | **Per pixel only**: cannot fill the white-hot cores without many extra taps -> rings. Must also re-derive sRGB->linear thresholds. |
| Colour space | Mask = linear weight: loaded `is_srgb = false` -> `Rgba8Unorm`, value 128 = x0.5 | Created as `Rgba8Unorm` in code | n/a (computed) |
| Runtime cost | One ~40 KB PNG decode (2048² luma) in a boot stage; zero per frame | 4 M texel pass + flood fill (~50-200 ms in this dev profile, opt-level 1) at boot, on the main thread or a task | Extra material type + pipeline compile at the power-up (a hitch at the title moment unless warmed up); per-pixel maths every frame |
| Retune | Rerun the generator (thresholds are its CLI args, defaults in source + README); colour/nits in RON | Thresholds in RON, rebuild | Thresholds in RON, uniforms |
| Repo layers | New asset + collection in `sdk/assets/handles`, presentation in `scene`; nothing else | Image processing code in sdk + scene | New material plugin in `sdk/render` + WESL asset + material swap in scene |
| Texture changes | Regenerate; a test fails if the committed mask no longer matches the regenerated one | Automatic | Automatic |
| Depends on | nothing at runtime | base colour pixels staying in the main world (breaks silently if someone sets `load_materials = RENDER_WORLD` to save RAM) | shader import paths (WESL, changes every Bevy release) |

**Decision: A.** It is the only one that gets the white-hot cores right without heavy runtime work, it keeps
`StandardMaterial` (no new pipeline, no hitch), it is one small asset + a few lines of code, and its result can be
inspected and proven offline (overlays, 3D mapping) before it ships. Its one weakness (regenerate when the texture
changes) is covered by a regenerate-and-compare test.

Generator in **Rust** (`tools/visor_mask`, a workspace member like `tools/mesh_lod`, not linked into the game):
same toolchain, no Python/numpy/scipy needed by the next person, and its tests run with `cargo test -p visor_mask`
(score maths on synthetic pixels, parameter validation, and "regenerated == committed file" pixel by pixel).
The Python in the scratchpad was only for the analysis.

## 4. The mask

- Source: `assets/Body/textures/Image_0.jpg` (unchanged). Output: `assets/Body/textures/Image_0_visor_mask.png`,
  2048² 8-bit greyscale, same UV space as the source (texel-aligned), value = linear emissive weight 0..1.
- Score per texel (sRGB-encoded 0..1 values as stored in the JPEG):
  `red = smoothstep(red_lo, red_hi, R - max(G, B)) * smoothstep(bright_lo, bright_hi, R)`.
  The first factor keeps red hues only (grey/white -> 0), the second drops dark red grime (dull red rings and
  scratches have R < 0.45).
- Core fill: texels with `red <= 0.5` that are fully enclosed by `red > 0.5` texels (4-connected flood fill from the
  border) and whose enclosed region is at most `max_hole_texels` get `smoothstep(bright_lo, bright_hi, max(R,G,B))`:
  the white-hot centre of a slit glows, a big enclosed grey area never does.
- Defaults (chosen from 4 candidate sets, `analysis/overlay_*`): `red 0.15..0.30`, `bright 0.45..0.70`,
  `max_hole_texels 256`, no blur (the smoothsteps already follow the painted falloff over 2-3 texels).
- Material match: the mask belongs to the texture it was made from. The front-end clone gets the mask only for
  materials whose base colour texture path is `Body/textures/Image_0.jpg`; the helmet material (`Body_Armour_Head`)
  keeps its shared material untouched (it has no red; Image_0's mask in its UV space would light random spots).

## 5. Runtime

- `sdk/assets/handles/visor.rs`: `VisorMask { texture }` (manual `AssetCollection`: linear load) + the path pair
  (mask, source base colour) + `texture_for(base_colour_path)`. `CollectionKey::VisorMask`, dispatched in
  `stages.rs` (load / finish; skip = nothing).
- `loading_plan.ron` Boot: stage `visor_glow` (Collections([VisorMask]), weight 0.5, no deps, hidden from the
  checklist, skippable, 1 retry), placed before `valley_scene` so the 100 % headline stays "Preparing the valley".
- `scene/characters/sentinel/frontend.rs`: `clone_visor_materials` clones only the matching materials, sets
  `emissive_texture = mask`, `emissive = visor_color * visor_peak_nits * power` (0 = black while loading).
  Without the mask (stage skipped/failed, or not loaded): no clone, no glow, one warning when the visor should
  power up. The in-game character never gets a clone (front-end only, as before).
- `frontend.ron`: retuned `visor_peak_nits` (the old 400 multiplied a dark base colour; the mask is 1.0 in the slits).

## 6. Colour space (the line checked)

`pbr_fragment.wesl:327` multiplies `emissive.rgb` by the sampled texel. With `is_srgb = false` the mask is
`Rgba8Unorm`: the sampled value is the stored byte / 255, i.e. the generator's weight exactly (128 -> 0.50).
Loaded as sRGB it would be decoded (128 -> 0.22), steepening the soft edge and dimming partial texels.

## 7. Deviations / notes

- No new `frontend.ron` fields: the thresholds are baked, so they live in the generator (`Params`, CLI flags) and are
  validated there (`ParamError::{OutOfRange, LowNotBelowHigh}`, tested). `visor_color` / `visor_peak_nits` keep
  their existing validation; `number_errors` now covers them (NaN / negative / infinite nits, colour > 1).
- Peak retuned 400 -> 12 nits (the old value multiplied a dark base colour; the mask is 1.0 in the slits).
- A missing mask file blocks boot with the standard error panel like every other skippable stage (FailurePolicy has
  no auto-skip); Skip -> no glow. Changing that would touch the loading policy (out of scope).
- Memory: the mask is 2048² expanded to RGBA8 (16 MB, main + render world, default usage) for texel-exact UV
  alignment with Image_0; a 1024² mask would save 12 MB at the cost of softer edges.
- The schema doc said the peak is "scaled by the camera exposure": wrong for `emissive_exposure_weight` 0; fixed.
