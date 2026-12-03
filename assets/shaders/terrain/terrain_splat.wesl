// Terrain splat material (fragment), extension of StandardMaterial. Rust side and the layout
// of `TerrainSplat`: src/sdk/terrain/material.rs (`TerrainSplatUniform`, `TerrainSplatExt`).
//
// Weights: splat maps (2 x RGBA = 8 layers) or, without them, procedural height/slope bands.
// Colour: albedo texture array (alpha = height) or per-layer colours, height-blended, with
// top-down projection blending to triplanar on steep slopes. Optional normal and ORM arrays.
// Texture samples inside per-layer branches use textureSampleGrad with derivatives taken in
// uniform control flow (WGSL forbids implicit-derivative sampling in non-uniform branches).

import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT;
import bevy_pbr::decal::clustered::apply_decals;
@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;
import super::super::common::noise::{value_noise, fbm2};
import super::super::common::triplanar::{triplanar_weights, unpack_normal_rg, triplanar_normal};

struct TerrainSplat {
    layer_color: array<vec4<f32>, 8>,
    layer_height: array<vec4<f32>, 8>,
    layer_slope: array<vec4<f32>, 8>,
    terrain: vec4<f32>,
    blend: vec4<f32>,
    noise: vec4<f32>,
    flags: u32,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> terrain: TerrainSplat;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var splat_0: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var splat_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var splat_1: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var albedo_array: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var array_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var normal_array: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var orm_array: texture_2d_array<f32>;

const FLAG_SPLAT: u32 = 1u;
const FLAG_ALBEDO: u32 = 2u;
const FLAG_NORMAL: u32 = 4u;
const FLAG_ORM: u32 = 8u;
const MAX_LAYERS: u32 = 8u;
const WEIGHT_EPSILON: f32 = 0.002;
const TRIPLANAR_EPSILON: f32 = 0.001;

// 1 inside [low, high], fading over `soft` on both sides.
fn band(value: f32, low: f32, high: f32, soft: f32) -> f32 {
    return smoothstep(low - soft, low + soft, value) * (1.0 - smoothstep(high - soft, high + soft, value));
}

// Projected sample of one array layer: top-down (XZ), blended to triplanar by `tri_mix`.
fn sample_layer(
    tex: texture_2d_array<f32>,
    layer: u32,
    p: vec3<f32>,
    dx: vec3<f32>,
    dy: vec3<f32>,
    w: vec3<f32>,
    tri_mix: f32,
) -> vec4<f32> {
    let top = textureSampleGrad(tex, array_sampler, p.xz, layer, dx.xz, dy.xz);
    if (tri_mix <= TRIPLANAR_EPSILON) {
        return top;
    }
    let side_x = textureSampleGrad(tex, array_sampler, p.zy, layer, dx.zy, dy.zy);
    let side_z = textureSampleGrad(tex, array_sampler, p.xy, layer, dx.xy, dy.xy);
    return mix(top, side_x * w.x + top * w.y + side_z * w.z, tri_mix);
}

@fragment
fn fragment(vertex_output: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = vertex_output;

@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);

    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let world = in.world_position.xyz;
    let geometric_n = normalize(in.world_normal);
    let slope_deg = degrees(acos(clamp(geometric_n.y, -1.0, 1.0)));
    let local_height = world.y - terrain.terrain.y;
    let layer_count = min(u32(terrain.noise.z), MAX_LAYERS);

    // Everything with implicit derivatives happens here, in uniform control flow.
    let dx_world = dpdx(world);
    let dy_world = dpdy(world);
    var splat_uv = (world.xz - terrain.terrain.xz) / terrain.terrain.w + 0.5;
@if(VERTEX_UVS_A) {
    splat_uv = in.uv;
}
    let s0 = textureSample(splat_0, splat_sampler, splat_uv);
    let s1 = textureSample(splat_1, splat_sampler, splat_uv);

    let has_albedo = (terrain.flags & FLAG_ALBEDO) != 0u;
    let has_normal = (terrain.flags & FLAG_NORMAL) != 0u;
    let has_orm = (terrain.flags & FLAG_ORM) != 0u;
    let tri_mix = smoothstep(terrain.blend.x, terrain.blend.y, slope_deg);
    let tri_w = triplanar_weights(geometric_n, 4.0);
    let projection_w = mix(vec3<f32>(0.0, 1.0, 0.0), tri_w, tri_mix);

    // 1. Raw weights: splat maps or procedural height/slope bands with noisy borders.
    var weights = array<f32, 8>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    if ((terrain.flags & FLAG_SPLAT) != 0u) {
        weights = array<f32, 8>(s0.r, s0.g, s0.b, s0.a, s1.r, s1.g, s1.b, s1.a);
    } else {
        // Border noise in -1..1, scaled per layer by its own fade width, so wide fades
        // wander far and tight ones (river gravel, sand) stay close to their band.
        let height_jitter = (value_noise(world.xz * terrain.noise.x * 2.0) - 0.5) * 2.0;
        let slope_jitter = (fbm2(world.xz * terrain.noise.y * 0.3, 3) - 0.5) * 2.0;
        for (var i = 0u; i < layer_count; i++) {
            let hb = terrain.layer_height[i];
            let sb = terrain.layer_slope[i];
            weights[i] = band(local_height + height_jitter * hb.z, hb.x, hb.y, hb.z)
                * band(slope_deg + slope_jitter * sb.z, sb.x, sb.y, sb.z);
        }
    }

    // 2. Albedo + height per layer.
    var albedo = array<vec4<f32>, 8>();
    for (var i = 0u; i < layer_count; i++) {
        if (weights[i] <= WEIGHT_EPSILON) {
            continue;
        }
        let scale = terrain.layer_height[i].w;
        if (has_albedo) {
            albedo[i] = sample_layer(albedo_array, i, world * scale, dx_world * scale, dy_world * scale, tri_w, tri_mix);
        } else {
            let offset = vec2<f32>(f32(i) * 37.1, f32(i) * 11.7);
            let h = value_noise(world.xz * scale * 0.5 + offset) * 0.7 + value_noise(world.xz * scale * 2.0 + offset) * 0.3;
            albedo[i] = vec4<f32>(terrain.layer_color[i].rgb, h);
        }
    }

    // 3. Height blend (depth > 0) among the present layers, then normalise.
    let depth = terrain.blend.z;
    if (depth > 0.0) {
        var top_level = 0.0;
        for (var i = 0u; i < layer_count; i++) {
            if (weights[i] > WEIGHT_EPSILON) {
                top_level = max(top_level, weights[i] + albedo[i].a);
            }
        }
        let cut = top_level - depth;
        for (var i = 0u; i < layer_count; i++) {
            if (weights[i] > WEIGHT_EPSILON) {
                weights[i] = max(weights[i] + albedo[i].a - cut, 0.0);
            }
        }
    }
    var total = 0.0;
    for (var i = 0u; i < layer_count; i++) {
        total = total + weights[i];
    }
    if (total <= WEIGHT_EPSILON) {
        weights[0] = 1.0;
        total = 1.0;
        if (!has_albedo) {
            albedo[0] = vec4<f32>(terrain.layer_color[0].rgb, 0.5);
        }
    }

    // 4. Combine colour, roughness, metallic, occlusion and (optionally) normals.
    var color = vec3<f32>(0.0);
    var roughness = 0.0;
    var metallic = 0.0;
    var occlusion = 0.0;
    var tn_x = vec3<f32>(0.0);
    var tn_y = vec3<f32>(0.0);
    var tn_z = vec3<f32>(0.0);
    for (var i = 0u; i < layer_count; i++) {
        let w = weights[i] / total;
        if (w <= WEIGHT_EPSILON) {
            continue;
        }
        let scale = terrain.layer_height[i].w;
        let p = world * scale;
        let dx = dx_world * scale;
        let dy = dy_world * scale;
        color = color + albedo[i].rgb * w;
        if (has_orm) {
            let orm = sample_layer(orm_array, i, p, dx, dy, tri_w, tri_mix);
            occlusion = occlusion + orm.r * w;
            roughness = roughness + orm.g * w;
            metallic = metallic + orm.b * w;
        } else {
            occlusion = occlusion + w;
            roughness = roughness + terrain.layer_color[i].a * w;
        }
        if (has_normal) {
            tn_y = tn_y + unpack_normal_rg(textureSampleGrad(normal_array, array_sampler, p.xz, i, dx.xz, dy.xz).rg) * w;
            if (tri_mix > TRIPLANAR_EPSILON) {
                tn_x = tn_x + unpack_normal_rg(textureSampleGrad(normal_array, array_sampler, p.zy, i, dx.zy, dy.zy).rg) * w;
                tn_z = tn_z + unpack_normal_rg(textureSampleGrad(normal_array, array_sampler, p.xy, i, dx.xy, dy.xy).rg) * w;
            }
        }
    }

    // 5. Large- and small-scale brightness variation (breaks tiling and flat areas).
    let macro_noise = fbm2(world.xz * terrain.noise.x, 4);
    let micro_noise = value_noise(world.xz * terrain.noise.y);
    let variation = 1.0 + terrain.blend.w * ((macro_noise - 0.5) * 1.6 + (micro_noise - 0.5) * 0.6);
    color = color * max(variation, 0.0);

    pbr_input.material.base_color = vec4<f32>(color, 1.0);
    pbr_input.material.perceptual_roughness = clamp(roughness, 0.04, 1.0);
    pbr_input.material.metallic = clamp(metallic, 0.0, 1.0);
    pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * clamp(occlusion, 0.0, 1.0);
    if (has_normal) {
        if (tri_mix <= TRIPLANAR_EPSILON) {
            tn_x = vec3<f32>(0.0, 0.0, 1.0);
            tn_z = vec3<f32>(0.0, 0.0, 1.0);
        }
        pbr_input.N = triplanar_normal(tn_x, tn_y, tn_z, pbr_input.world_normal, projection_w);
    }

    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    apply_decals(&pbr_input);

    var out: FragmentOutput;
    if ((pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u) {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
