// Prepass (depth / normal / motion vector) half of the dithered fade (see dither_fade.wesl): the same
// screen-door test, so the depth prepass has the same holes as the colour pass. The base material is
// `AlphaMode::Mask`, which makes Bevy run this fragment shader in the prepass (MAY_DISCARD).

import bevy_pbr::prepass::io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_prepass_functions;
@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

struct DitherFade {
    params: vec4<f32>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> fade: DitherFade;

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

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    dither_discard(in.position.xy);
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);

    var out: FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
@if(NORMAL_PREPASS)
    out.normal = vec4(normalize(in.world_normal) * 0.5 + vec3(0.5), 1.0);
@if(MOTION_VECTOR_PREPASS)
    out.motion_vector = pbr_prepass_functions::calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}
@else
@fragment
fn fragment(in: VertexOutput) {
    dither_discard(in.position.xy);
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
}
