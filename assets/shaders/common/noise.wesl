// Cheap deterministic 2D noise for materials (no textures).
// Import from a sibling folder: `import super::super::common::noise::{value_noise, fbm2};`

// Hash of a 2D lattice point to 0..1 (Dave Hoskins' hash without sine).
fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// Smooth value noise in 0..1.
fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash12(i);
    let b = hash12(i + vec2<f32>(1.0, 0.0));
    let c = hash12(i + vec2<f32>(0.0, 1.0));
    let d = hash12(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Fractal value noise in about 0..1: `octaves` layers, lacunarity 2, gain 0.5, rotated
// between octaves to hide the lattice.
fn fbm2(p: vec2<f32>, octaves: i32) -> f32 {
    var sum = 0.0;
    var amplitude = 0.5;
    var norm = 0.0;
    var q = p;
    let rotation = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    for (var octave = 0; octave < octaves; octave = octave + 1) {
        sum = sum + amplitude * value_noise(q);
        norm = norm + amplitude;
        q = rotation * q * 2.0 + vec2<f32>(17.0, 31.0);
        amplitude = amplitude * 0.5;
    }
    return sum / max(norm, 1e-4);
}
