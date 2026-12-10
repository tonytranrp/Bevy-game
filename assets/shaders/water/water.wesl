// Lake / river water surface (fragment), extension of a blended StandardMaterial. Rust side:
// src/sdk/water/material.rs (`WaterExt`, binding 100).
//
// - Thickness: how much water lies between the surface and the ground behind it, from the depth prepass
//   (the game camera has one): view-space depth of the scene minus the surface's own view depth.
// - Colour: Beer-Lambert style mix from the shallow to the deep colour over `absorption_m`; alpha rises with
//   thickness (clear at the shore, opaque in deep water).
// - Foam: a band where the water is thinner than `foam_m` (shores, the river banks), broken up by noise.
// - Ripples: two scrolling noise gradients perturb the normal; rivers scroll along the flow (mesh UV v).
// - Fresnel and reflections come from the PBR lighting (low roughness, atmosphere environment light).

import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::mesh_view_bindings::globals;
import bevy_pbr::render::view_transformations::{depth_ndc_to_view_z, position_world_to_view};
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;
import super::super::common::noise::value_noise;

struct Water {
    shallow: vec4<f32>,
    deep: vec4<f32>,
    foam: vec4<f32>,
    // x = absorption depth (m), y = foam band (m), z = ripple scale (1/m), w = ripple strength.
    params: vec4<f32>,
    // y = flow (m/s downstream along UV v for rivers, 0 for lakes), z = ripple speed, w = min alpha.
    flow: vec4<f32>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> water: Water;

fn noise_gradient(p: vec2<f32>) -> vec2<f32> {
    let e = 0.15;
    let c = value_noise(p);
    return vec2<f32>(value_noise(p + vec2<f32>(e, 0.0)) - c, value_noise(p + vec2<f32>(0.0, e)) - c) / e;
}

@fragment
fn fragment(vertex_output: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = vertex_output;
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let world = in.world_position.xyz;
    let surface_view_z = position_world_to_view(world).z;
    var thickness = 1000.0;
@if(DEPTH_PREPASS) {
    let scene_view_z = depth_ndc_to_view_z(prepass_depth(in.position, 0u));
    thickness = max(surface_view_z - scene_view_z, 0.0);
}

    let t = globals.time * water.flow.z;
    let scale = water.params.z;
    // Lakes: ripples in world x-z. Rivers: in the ribbon's own metres (u across, v downstream along the
    // centreline), the pattern travelling downstream (+v) at the flow speed, whatever way the river turns.
    var base = world.xz;
    var flow_offset = vec2<f32>(0.0, 0.0);
@if(VERTEX_UVS_A) {
    if (water.flow.y != 0.0) {
        base = in.uv;
        flow_offset = vec2<f32>(0.0, globals.time * water.flow.y);
    }
}
    let p1 = (base - flow_offset) * scale + vec2<f32>(t, t * 0.7);
    let p2 = (base - flow_offset * 1.3) * scale * 2.3 - vec2<f32>(t * 0.6, -t * 0.9);
    let g = noise_gradient(p1) + 0.5 * noise_gradient(p2);
    let n = normalize(vec3<f32>(-g.x * water.params.w, 1.0, -g.y * water.params.w));
    pbr_input.N = n;

    let absorbed = 1.0 - exp(-thickness / max(water.params.x, 0.01));
    var color = mix(water.shallow.rgb, water.deep.rgb, absorbed);
    var alpha = mix(water.flow.w, water.deep.a, absorbed);

    let foam_noise = value_noise(world.xz * 0.9 + vec2<f32>(t * 0.4, 0.0));
    let foam = (1.0 - smoothstep(0.0, max(water.params.y, 0.001), thickness)) * smoothstep(0.25, 0.75, foam_noise + 0.3);
    color = mix(color, water.foam.rgb, foam * water.foam.a);
    alpha = max(alpha, foam * water.foam.a);

    pbr_input.material.base_color = vec4<f32>(color, alpha);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
