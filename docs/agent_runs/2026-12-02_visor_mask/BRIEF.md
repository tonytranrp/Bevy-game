# BRIEF — Visor glow mask: only the red eye slits and stripes glow

You are ONE strict implementation subagent. No time limit. Correct, clean, tested, and visually proven.
Every claim in your final report must be backed by a command output, a test, a number you measured,
or a captured picture you actually opened.

Paths:
- `REPO` = `C:\Users\Tonyt\Documents\GitHub\Bevy game`
- `W` = `C:\Users\Tonyt\AppData\Local\Temp\claude\1cad488f05bb5787\26f6b272-cea4-426a-9ef4-67bac46d0baf\scratchpad\visor_mask`
  (put DESIGN.md, LOG.md, analysis/, captures/ here)
- `F` = `C:\Users\Tonyt\AppData\Local\Temp\claude\1cad488f05bb5787\26f6b272-cea4-426a-9ef4-67bac46d0baf\scratchpad\frontend_handoff`
  (the previous agent's DESIGN.md, LOG.md, `capture_fast.ps1`, `sheets.sh`)

## 1. The problem (read the code to confirm every point)

The front-end cinematic (`d4f5eae`) has a "visor power-up": when boot loading reaches 100 % the
Sentinel's visor lights up and stays lit in the lobby. Implementation today
(`src/scene/characters/sentinel/frontend.rs`, `clone_visor_materials` / `visor_emissive`):
the materials of every mesh under the part `Body_Head` are cloned, and the clone gets
`emissive_texture = base_color_texture` and `emissive = visor_color * visor_peak_nits * power`
(`assets/config/frontend.ron`: `visor_part: "Body_Head"`, `visor_color: (1.0, 0.1, 0.06)`,
`visor_peak_nits: 400.0`). Because the base colour texture is used as the emissive texture, EVERY
non-black pixel of the head glows: the whole face plate becomes one bright red-white blob (see
`REPO\Pictures\frontend_handoff_sheet.png` frames 70–80 and `REPO\Pictures\frontend_lobby.png`).

The user wants: **a proper glow mask for the head that keeps only the red eye-slit and red stripe
pixels of its texture, so only those glow; the rest of the face stays normal (unlit armour).**

## 2. Mandatory reading (one line per item in LOG.md)

1. `REPO\CLAUDE.md`, `REPO\README.md` (layers, rules: no unwrap/expect/panic in systems, no hard-coded
   tuning in systems, third-party crates only in `sdk`, assets conventions).
2. The project Bevy skills in `REPO\.claude\skills\`: `bevy` (router), `bevy-pbr-materials`
   (emissive, `emissive_texture`, `emissive_exposure_weight`, custom materials / `ExtendedMaterial`,
   WESL), `bevy-assets` + `bevy-custom-assets` (loading an extra texture, `ImageLoaderSettings`,
   sRGB vs linear, `RenderAssetUsages`), `bevy-rendering` (bloom/HDR), `bevy-testing`,
   `bevy-migration-0-19-to-0-20`.
3. Bevy 0.20.1 crate sources in `~/.cargo/registry/src/*/`: `bevy_pbr` (how `emissive` and
   `emissive_texture` combine in the shader: is the texture multiplied by `emissive`? which colour
   space?), `bevy_image` (`Image`, `ImageLoaderSettings`, `is_srgb`, `RenderAssetUsages`), `bevy_gltf`
   (which usages glTF images get: can CPU code read the head's base colour pixels at runtime?).
4. All front-end code that touches the visor: `src/scene/characters/sentinel/frontend.rs`,
   `src/sdk/assets/frontend/*` (tuning schema + validation), `assets/config/frontend.ron`,
   `src/scene/ui/frontend/*` (who drives `VisorGlow`), `src/sdk/assets/handles/*`
   (asset collections, how extra assets are loaded and tracked by the loading plan),
   `assets/config/loading_plan.ron`, `F\DESIGN.md`.
5. The head asset: `REPO\assets\Body\Head\Body_Head.gltf` (+ `.bin`) and its textures
   `REPO\assets\Body\textures\Body_Armour_Head_basecolor.jpg`, `..._normal.png`,
   `..._metallicRoughness.png`. Find out exactly which images/materials/UV sets the head meshes use.

## 3. Analyse the texture BEFORE choosing a method (Python with numpy + Pillow is available: `python`)

- Load the head base colour texture; report size, mode, colour space.
- Build an HSV / chroma analysis: histogram of hue/saturation/value; find the cluster of the bright red
  eye-slit and stripe pixels vs dark red grime, skin-coloured/grey metal and highlights. Produce:
  - `analysis/redness_map.png` (a false-colour map of your redness score),
  - `analysis/candidate_mask_<params>.png` for 3–5 threshold sets, and
  - `analysis/overlay_<params>.png` (mask in bright green over the texture, at full size and with
    4–6 heavy zoomed crops on the eye slits and stripes).
  OPEN every picture and log what you see.
- Map the mask into 3D to be sure the selected pixels ARE the eye slits/stripes on the model: use the
  head's UVs (from the glTF buffers, read with Python) to report which triangles/regions the mask
  covers (e.g. their positions on the head: front face plate, eye height), and/or render a check in the
  game (section 6). Do NOT use Blender (another agent is using it right now).
- Choose the score + thresholds with soft edges (smoothstep between a low and a high threshold, so the
  glow has no jagged border), and decide whether a 1–2 px dilation/blur helps. Measure the mask's
  coverage (% of texels, % of the head's UV area) and keep the numbers in LOG.md.

## 4. Choose the method (research, then decide; write the comparison in DESIGN.md)

Evaluate at least these three, with pros/cons (correctness, colour space, cost at runtime, how easy to
retune, how it fits the repo layers, what happens if the texture changes):
- **A. Baked mask texture file**: a reproducible generator (script committed under `REPO\tools\`, e.g.
  `tools/visor_mask/` — Python or a small Rust bin; document how to run it) writes a NEW file, e.g.
  `assets/Body/textures/Body_Armour_Head_emissive_mask.png` (or an emissive colour texture); the
  front-end loads it through an asset collection tracked by the loading plan and sets it as the
  clone's `emissive_texture`.
- **B. Runtime mask from the loaded base colour image**: CPU pass when the head's image is available
  (only if its pixels are in the main world), producing a new `Image` asset; thresholds in
  `frontend.ron`.
- **C. Shader**: an `ExtendedMaterial<StandardMaterial, ...>` with a small WESL fragment that computes
  emissive from the base colour's redness; thresholds as uniforms from `frontend.ron`.
Pick the one that is correct, simplest and cleanest for this repo; justify it with what you found in
the sources. Whatever you pick: original asset files stay byte-identical (check md5 before/after), the
in-game character never glows (only the front-end clone), and the glow still ramps with `VisorGlow`
power 0..1 (0 = no glow at all during loading).

## 5. Implementation rules (strict)

- Layers: `utils <- sdk <- events <- logic <- scene`; asset types/collections in `sdk/assets`, tuning
  schema in `sdk/assets/frontend`, presentation in `scene`. No third-party crate outside `sdk`.
- No `.unwrap()` / `.expect()` / panics in systems (tests may use `expect`); `let ... else`.
- Tuning (thresholds if runtime/shader, peak nits, colour) lives in `frontend.ron` and is validated
  (finite, ranges, low < high) with a new error case + test, like the existing fields.
- Missing/failed mask asset: no panic; fall back to NO visor glow (not the old whole-face glow), log a
  warning once. If the mask is a new loading-plan asset, decide which stage loads it and whether it is
  skippable; the boot screen must not slow down noticeably (measure boot time before/after from the
  runner's log line "loading screen Boot finished in X s").
- Colour space: a mask/emissive texture must be loaded with the right `is_srgb` setting; explain the
  choice in DESIGN.md with the shader code line you checked.
- Retune `visor_peak_nits` (and colour if needed) so the eye slits read as glowing red with bloom but
  are not blown out to white; justify with captured crops.
- Keep the code small and clean: remove the old base-colour-as-emissive line; doc comment at the top of
  each changed/new file explains the mask. Do not touch unrelated code.
- Do NOT commit, push or run git write commands. Do NOT use or touch Blender or `assets/Rig/**`
  (another agent works there). Never modify `Mesh_0` or the existing glTF/texture files.

## 6. Tests and visual proof

- Unit tests: mask/score function (if code) on synthetic pixels (bright red -> 1, dark red grime -> 0,
  grey/white highlight -> 0, soft edge in between); tuning validation for the new fields; if a
  generator script exists, a check that its output matches the committed file (md5) or a test that
  regenerates and compares.
- `cargo clippy --all-targets` and `cargo clippy --all-targets --features dev`: 0 warnings.
  `cargo build` OK, `cargo test` all green (64 existing + yours). Use `rtk proxy cargo ...` to see raw
  output.
- Visual: run the game with the dev auto-continue (see `F\DESIGN.md` / `F\LOG.md` for the env var name)
  and capture with `F\capture_fast.ps1` (start the capture in the background FIRST, then
  `cargo run --features dev` in the background; close with `taskkill //IM bevy_game.exe //F`).
  Capture the title moment, the push-in on the visor and the lobby. Make heavy zoomed crops of the head
  (before = the old captures in `REPO\Pictures\` and `F\captures\`, after = yours) and side-by-side
  pairs. OPEN every picture. Measure the glowing area: count pixels above a brightness/red threshold
  inside the head crop before vs after (report both numbers).
- Success = only the eye slits / red stripes glow (no glowing face plate, hood or grey metal), the glow
  ramps in at 100 % and holds in the lobby, nothing glows during loading, the in-game character does
  not glow, no panic when the mask is missing (test or forced run).
- Save the final pictures to `REPO\Pictures\` (git-ignored): `visor_mask_before_after.png`,
  `visor_mask_pushin.png`, `visor_mask_lobby.png`.

## 7. Docs

Short updates in `REPO\README.md` / `REPO\CLAUDE.md` only if behaviour or assets changed in a way a
reader needs (e.g. the new mask file and how to regenerate it). Document the generator in its folder
(`README.md` there) if you add one.

## 8. Final report (last message, to the parent agent; short and plain)

Method chosen and why (2–4 lines), files changed/added per layer, mask stats (coverage, thresholds),
peak nits before/after, glowing-pixel counts before/after, boot time before/after, test + clippy
summary lines, the Pictures paths, anything you could not do exactly and why.
