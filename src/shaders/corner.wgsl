// Cuts the round corners out of the window.
struct U { at: vec2f, size: vec2f, r: f32, scale: f32, kind: u32, pad: u32 }
@group(0) @binding(0) var<uniform> u: U;
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, 0.0, 1.0);
}
@fragment fn fs_corner(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let p = abs(pos.xy - u.size * 0.5) - u.size * 0.5 + u.r;
    let d = length(max(p, vec2f(0.0))) - u.r;
    return vec4f(clamp(0.5 - d, 0.0, 1.0));
}
