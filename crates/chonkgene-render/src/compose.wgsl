// Shading once a pixel (mesh_gpu.rs `Draw::once`), the last pass: the pet
// shaded at each pixel's centre (`shaded`, alpha 1 where its centre is on
// the pet) put together with how much of each pixel the pet covers and
// what colour its samples are, lit plainly (`cover`, four samples a pixel
// resolved: premultiplied, alpha the share covered), and the plain colour
// at the centre (`plain`). Where the samples are all one surface the
// shaded colour shows; where they are not (the pet's outline, a tail over
// its back), the plain colours' blend of the two sides, raised by how
// much the shading differs from plain at the centre. A pixel the pet
// covers but not at its centre borrows that difference from the
// neighbours whose centres it covers. Drawn over the shadow.

@group(0) @binding(0) var cover: texture_2d<f32>;
@group(0) @binding(1) var shaded: texture_2d<f32>;
@group(0) @binding(2) var plain: texture_2d<f32>;

@vertex
fn vs_full(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    // One triangle over the whole canvas.
    let x = f32(k & 1u) * 4.0 - 1.0;
    let y = f32(k >> 1u) * 4.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_compose(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    let c = textureLoad(cover, p, 0);
    if c.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    var lift = vec3<f32>(0.0);
    let s = textureLoad(shaded, p, 0);
    if s.a > 0.5 {
        lift = s.rgb - textureLoad(plain, p, 0).rgb;
    } else {
        let last = vec2<i32>(textureDimensions(shaded)) - vec2<i32>(1);
        var n = 0.0;
        for (var k = 0; k < 9; k++) {
            let q = clamp(p + vec2<i32>(k % 3 - 1, k / 3 - 1), vec2<i32>(0), last);
            let t = textureLoad(shaded, q, 0);
            if t.a > 0.5 {
                lift += t.rgb - textureLoad(plain, q, 0).rgb;
                n += 1.0;
            }
        }
        lift /= max(n, 1.0);
    }
    let rgb = clamp(c.rgb + lift * c.a, vec3<f32>(0.0), vec3<f32>(c.a));
    return vec4<f32>(rgb, c.a);
}
