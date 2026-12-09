// Dithered (screen-door) fade of a StandardMaterial: an extension used only while a character fades out
// (camera too close). Rust side: src/sdk/render/materials/dither_fade.rs (`DitherFadeExt`, binding 100).
//
// A fragment survives when `alpha` is above its 4 x 4 Bayer threshold, so `alpha` = 1 draws everything and
// 0 nothing. The same test runs in the depth prepass (the game camera has one) so the depth buffer has the
// same holes as the colour, and the main pass's depth-equal test does not reject the visible fragments.
// Shadows are untouched: the character's shadow comes from its shadow proxy, which never uses this.

import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT;
@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

struct DitherFade {
    // x = alpha (1 = opaque), y = pattern offset (0..15, animates the pattern), zw unused.
    params: vec4<f32>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> fade: DitherFade;

// 4 x 4 Bayer matrix, thresholds (i + 0.5) / 16.
const BAYER: array<f32, 16> = array<f32, 16>(
    0.0, 8.0, 2.0, 10.0,
    12.0, 4.0, 14.0, 6.0,
    3.0, 11.0, 1.0, 9.0,
    15.0, 7.0, 13.0, 5.0,
);

fn dither_discard(frag_coord: vec2<f32>) {
    let cell = vec2<u32>(floor(frag_coord)) % 4u;
    let index = (cell.y * 4u + cell.x + u32(fade.params.y)) % 16u;
    let threshold = (BAYER[index] + 0.5) / 16.0;
    if (fade.params.x < threshold) {
        discard;
    }
}

@fragment
fn fragment(vertex_output: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = vertex_output;
    dither_discard(in.position.xy);

@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);

    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    var out: FragmentOutput;
    if ((pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u) {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
