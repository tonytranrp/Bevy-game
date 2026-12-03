// Triplanar projection helpers (world-space, Y up).
// Import from a sibling folder: `import super::super::common::triplanar::{...};`

// Blend weights of the X, Y and Z projections for a unit normal; `sharpness` > 1 narrows
// the transitions. The weights sum to 1.
fn triplanar_weights(normal: vec3<f32>, sharpness: f32) -> vec3<f32> {
    var w = pow(abs(normal), vec3<f32>(sharpness));
    w = max(w, vec3<f32>(1e-5));
    return w / (w.x + w.y + w.z);
}

// Unpacks a tangent-space normal stored in RG (0..1), rebuilding Z.
fn unpack_normal_rg(rg: vec2<f32>) -> vec3<f32> {
    let xy = rg * 2.0 - 1.0;
    let z = sqrt(max(1.0 - dot(xy, xy), 0.0));
    return vec3<f32>(xy, z);
}

// Whiteout-blended triplanar normal mapping (B. Golus, "Normal Mapping for a Triplanar
// Shader"). `tn_x`, `tn_y`, `tn_z` are the tangent-space normals sampled with the ZY, XZ and
// XY projections; `n` is the geometric world normal; `w` the projection weights.
fn triplanar_normal(tn_x: vec3<f32>, tn_y: vec3<f32>, tn_z: vec3<f32>, n: vec3<f32>, w: vec3<f32>) -> vec3<f32> {
    let x = vec3<f32>(tn_x.xy + n.zy, abs(tn_x.z) * n.x);
    let y = vec3<f32>(tn_y.xy + n.xz, abs(tn_y.z) * n.y);
    let z = vec3<f32>(tn_z.xy + n.xy, abs(tn_z.z) * n.z);
    return normalize(x.zyx * w.x + y.xzy * w.y + z.xyz * w.z);
}
