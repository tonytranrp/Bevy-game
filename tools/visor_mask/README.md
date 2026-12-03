# visor_mask

Offline generator of the Sentinel's visor glow mask. Not linked into the game.

- In: `assets/Body/textures/Image_0.jpg` (the original atlas; base colour of the head's face material
  `Material.001`, primitive 0 of `Body/Head/Body_Head.gltf`).
- Out: `assets/Body/textures/Image_0_visor_mask.png`, 2048x2048 8-bit greyscale, same UV space as the input.
  Value = linear emissive weight (255 = full glow). The game loads it with `is_srgb = false`
  (`src/sdk/assets/handles/visor.rs`) and uses it as the emissive texture of the front-end head clone, so only
  the red eye slits and stripes glow (`src/scene/characters/sentinel/frontend.rs`; colour and peak in
  `assets/config/frontend.ron`).

## Run

```
cargo run -p visor_mask                    # regenerate the PNG (default thresholds)
cargo run -p visor_mask -- --check         # compare with the committed PNG, exit 1 if it differs
cargo test -p visor_mask                   # score maths, parameter checks, committed == regenerated
```

Rerun it whenever `Image_0.jpg` changes (the test `committed_mask_matches_regenerated` fails until you do).

## How the mask is made

Per texel, with the sRGB-encoded values 0..1 as stored in the JPEG:

```
score = smoothstep(red_lo, red_hi, R - max(G, B)) * smoothstep(bright_lo, bright_hi, R)
```

- the first factor keeps red hues only (grey metal and white highlights -> 0);
- the second drops dull red grime and rivet rings (R below `bright_lo`);
- the smoothsteps give a soft 2-3 texel edge that follows the painted falloff.

The painted glows have white-hot centres (R = G = B), which the score misses. Texels fully enclosed by
`score > 0.5` (4-connected, a hole of at most `max_hole_texels`) and the glow texels touching them are raised to
`smoothstep(bright_lo, bright_hi, max(R, G, B))`, so a slit glows through its centre while a large enclosed grey
area never does.

| Parameter | Default | Flag |
|---|---|---|
| `red_lo`, `red_hi` | 0.15, 0.30 | `--red LO HI` |
| `bright_lo`, `bright_hi` | 0.45, 0.70 | `--bright LO HI` |
| `max_hole_texels` | 256 | `--max-hole N` |

Thresholds must be finite, in 0..1, low < high (checked before anything is written).

Result (defaults): 2,335 texels > 0, 1,252 > 0.5 in the whole atlas; inside the head's UV islands 650 texels
> 0.5 = 1.8 % of the head's face texels: the two eye slits (with their white cores), two small temple glows and
an outer-eye streak. The helmet material (`Body_Armour_Head`, 512² texture with no red) gets no mask.
