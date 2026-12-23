// Ray-marches a posed pet on the GPU: the same field, paint, face and plush
// shading as raymarch.rs, scene.rs and face.rs on the CPU, so the two agree
// to within rounding. Keep them in step.
//
// On top of the pose, a frame squashes, leans and lifts the whole pet in 3D
// about the point under it; the floor and its contact shadow stay put, so a
// hop leaves the shadow behind on the floor, smaller and fainter.

struct Part {
    // Rows of the world → part matrix; w: distance factor, blend, radius.
    a0: vec4<f32>,
    a1: vec4<f32>,
    a2: vec4<f32>,
    // Offset of the matrix; w: shape kind (0 ellipsoid, 1 capsule, 2 torus, 3 cone).
    b: vec4<f32>,
    // Bounding sphere centre; w: gloss.
    center: vec4<f32>,
    // Shape parameters (see `shape_distance`).
    shape: vec4<f32>,
    // x: fuzz, y: colour slot, z: first mark, w: mark count.
    paint: vec4<f32>,
}

struct Mark {
    // xyz: centre, w: softness.
    at: vec4<f32>,
    // xyz: radii, w: colour slot.
    radii: vec4<f32>,
    // x: also mirrored across x = 0 (1.0).
    flags: vec4<f32>,
}

struct Uniforms {
    // Canvas width and height in pixels, pixels per world unit, pixels below the floor.
    cam: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    fwd: vec4<f32>,
    // xyz: the floor point under the pet; w: number of parts.
    anchor: vec4<f32>,
    // Sphere around the pet once the frame has moved it: centre, radius.
    bound: vec4<f32>,
    // Eye part, mouth part (−1 for none), look, ink slot.
    face: vec4<f32>,
    // Eye centre (x, y) and radii in face space.
    eye: vec4<f32>,
    // Iris slot (−1 for none), pupil share, whiskers (1.0), shadow (1.0).
    iris: vec4<f32>,
    brows: vec4<f32>,
    // Brow slot (−1 for none), blush slot, eyeliner slot (−1 for none).
    spots: vec4<f32>,
    blush: vec4<f32>,
    // How much wider and taller (the squash and breath, gpu.rs
    // `Frame::scales`), lean (radians), lift (world units).
    frame: vec4<f32>,
    // x: big chibi eyes (1.0); y: how far a dizzy face's spirals have
    // turned, radians (paint.wgsl `dizzy_eye`); z: cheeks rosy (mesh.wgsl);
    // w: the magic colour, packed (paint.wgsl `magic`; mesh.wgsl only).
    style: vec4<f32>,
    // x: the 眼神 (paint.wgsl `INNOCENT` …).
    gaze: vec4<f32>,
    palette: array<vec4<f32>, 16>,
}

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var<storage, read> parts: array<Part>;
@group(0) @binding(2) var<storage, read> marks: array<Mark>;

const FLOOR: f32 = -1.1;
const BIG: f32 = 3.0e38;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

// ---- small maths --------------------------------------------------------------

fn clamp01(x: f32) -> f32 {
    return clamp(x, 0.0, 1.0);
}

// Hermite step that also works with the edges reversed (as math.rs's does).
fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp01((x - e0) / (e1 - e0));
    return t * t * (3.0 - 2.0 * t);
}

fn blend_weight(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return select(0.0, 1.0, a <= b);
    }
    return clamp01(0.5 + 0.5 * (b - a) / k);
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = blend_weight(a, b, k);
    return b + (a - b) * h - k * h * (1.0 - h);
}

// ---- shapes ---------------------------------------------------------------------

fn ellipsoid(p: vec3<f32>, r: vec3<f32>) -> f32 {
    let k0 = length(p / r);
    let k1 = length(p / (r * r));
    if k1 == 0.0 {
        return -min(r.x, min(r.y, r.z));
    }
    return k0 * (k0 - 1.0) / k1;
}

fn round_cone(p: vec3<f32>, r1: f32, r2: f32, h: f32) -> f32 {
    let qx = length(p.xz);
    let qy = p.y;
    let b = (r1 - r2) / h;
    let a = sqrt(max(1.0 - b * b, 0.0));
    let k = -b * qx + a * qy;
    if k < 0.0 {
        return length(vec2<f32>(qx, qy)) - r1;
    }
    if k > a * h {
        return length(vec2<f32>(qx, qy - h)) - r2;
    }
    return a * qx + b * qy - r1;
}

// As sdf.rs `frustum`: a capped cone, r1 at y = 0, r2 at y = h, rims
// rounded by `round`.
fn frustum(p: vec3<f32>, r1o: f32, r2o: f32, h: f32, round: f32) -> f32 {
    let rd = min(min(round, 0.5 * h), min(r1o, r2o));
    let r1 = r1o - rd;
    let r2 = r2o - rd;
    let hh = 0.5 * h - rd;
    let qx = length(p.xz);
    let qy = p.y - 0.5 * h;
    let ca = vec2<f32>(qx - min(qx, select(r2, r1, qy < 0.0)), abs(qy) - hh);
    let k1 = vec2<f32>(r2, hh);
    let k2 = vec2<f32>(r2 - r1, 2.0 * hh);
    let q = vec2<f32>(qx, qy);
    let t = clamp(dot(k1 - q, k2) / dot(k2, k2), 0.0, 1.0);
    let cb = q - k1 + k2 * t;
    let s = select(1.0, -1.0, cb.x < 0.0 && ca.y < 0.0);
    return s * sqrt(min(dot(ca, ca), dot(cb, cb))) - rd;
}

// As sdf.rs `rounded_box`: `half` its size each way, rounded by `round`.
fn rounded_box(p: vec3<f32>, half: vec3<f32>, round: f32) -> f32 {
    let rd = min(round, min(half.x, min(half.y, half.z)));
    let q = abs(p) - (half - vec3<f32>(rd));
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0) - rd;
}

fn shape_distance(kind: f32, s: vec4<f32>, p: vec3<f32>) -> f32 {
    if kind < 0.5 {
        return ellipsoid(p, s.xyz);
    }
    if kind < 1.5 {
        let h = clamp(dot(p, s.xyz) / dot(s.xyz, s.xyz), 0.0, 1.0);
        return length(p - s.xyz * h) - s.w;
    }
    if kind < 2.5 {
        let qx = length(p.xz) - s.x;
        return length(vec2<f32>(qx, p.y)) - s.y;
    }
    if kind > 4.5 {
        return rounded_box(p, s.xyz, s.w);
    }
    if kind > 3.5 {
        return frustum(p, s.x, s.y, s.z, s.w);
    }
    return round_cone(vec3<f32>(p.x, p.y, p.z * s.w), s.x, s.y, s.z) / s.w;
}

fn local(i: u32, p: vec3<f32>) -> vec3<f32> {
    let pt = parts[i];
    return vec3<f32>(dot(pt.a0.xyz, p), dot(pt.a1.xyz, p), dot(pt.a2.xyz, p)) + pt.b.xyz;
}

// ---- the frame: squash, lean and lift about the point under the pet --------------

// World → posed-pet space, and how much it stretches distances.
fn to_pet(p: vec3<f32>) -> vec3<f32> {
    let lean = u.frame.z;
    // Undo the lift, then the lean about the camera's line of sight through
    // the floor point, then the squash about the floor point.
    var q = p - u.anchor.xyz - vec3<f32>(0.0, u.frame.w, 0.0);
    let axis = u.fwd.xyz;
    let c = cos(-lean);
    let s = sin(-lean);
    q = q * c + cross(axis, q) * s + axis * dot(axis, q) * (1.0 - c);
    let sx = u.frame.x;
    let sy = u.frame.y;
    q = vec3<f32>(q.x / sx, q.y / sy, q.z / sx);
    return q + u.anchor.xyz;
}

fn stretch() -> f32 {
    return min(u.frame.x, u.frame.y);
}

// ---- the field ----------------------------------------------------------------------

fn field(p: vec3<f32>) -> f32 {
    var d = BIG;
    let n = u32(u.anchor.w);
    for (var i = 0u; i < n; i++) {
        let pt = parts[i];
        let blend = pt.a1.w;
        if length(p - pt.center.xyz) - pt.a2.w >= d + blend {
            continue;
        }
        let dp = shape_distance(pt.b.w, pt.shape, local(i, p)) * pt.a0.w;
        if d == BIG {
            d = dp;
        } else {
            d = smin(d, dp, blend);
        }
    }
    return d;
}

fn distance_at(p: vec3<f32>) -> f32 {
    return field(to_pet(p)) * stretch();
}

fn normal_at(p: vec3<f32>) -> vec3<f32> {
    let e = 0.0015;
    let k0 = vec3<f32>(1.0, -1.0, -1.0);
    let k1 = vec3<f32>(-1.0, -1.0, 1.0);
    let k2 = vec3<f32>(-1.0, 1.0, -1.0);
    let k3 = vec3<f32>(1.0, 1.0, 1.0);
    return normalize(
        k0 * distance_at(p + k0 * e) + k1 * distance_at(p + k1 * e) + k2 * distance_at(p + k2 * e)
            + k3 * distance_at(p + k3 * e),
    );
}

// ---- paint and the face ---------------------------------------------------------------

fn mark_cover(q: vec3<f32>, at: vec3<f32>, radii: vec3<f32>, soft: f32) -> f32 {
    return 1.0 - ss(1.0 - soft, 1.0, length((q - at) / radii));
}

fn part_color(i: u32, q: vec3<f32>) -> vec3<f32> {
    let pt = parts[i];
    var c = u.palette[u32(pt.paint.y)].rgb;
    let first = u32(pt.paint.z);
    let count = u32(pt.paint.w);
    for (var m = first; m < first + count; m++) {
        let mk = marks[m];
        var cover = mark_cover(q, mk.at.xyz, mk.radii.xyz, mk.at.w);
        if mk.flags.x > 0.5 {
            cover = max(cover, mark_cover(q, mk.at.xyz * vec3<f32>(-1.0, 1.0, 1.0), mk.radii.xyz, mk.at.w));
        }
        if cover > 0.0 {
            // A colour its coat leaves clear (alpha 0) is not drawn.
            let pc = u.palette[u32(mk.radii.w)];
            c = mix(c, pc.rgb, cover * pc.a);
        }
    }
    return c;
}

struct Surf {
    color: vec3<f32>,
    gloss: f32,
    fuzz: f32,
}

// `facing`: how far the surface turns toward you (−1 … 1), for the soot.
fn surface(p: vec3<f32>, px: f32, facing: f32) -> Surf {
    var d = BIG;
    var color = vec3<f32>(0.0);
    var gloss = 0.0;
    var fuzz = 0.0;
    let n = u32(u.anchor.w);
    for (var i = 0u; i < n; i++) {
        let pt = parts[i];
        let blend = pt.a1.w;
        if length(p - pt.center.xyz) - pt.a2.w >= d + blend {
            continue;
        }
        let q = local(i, p);
        let dp = shape_distance(pt.b.w, pt.shape, q) * pt.a0.w;
        let c = part_color(i, q);
        if d == BIG {
            d = dp;
            color = c;
            gloss = pt.center.w;
            fuzz = pt.paint.x;
        } else {
            let h = blend_weight(d, dp, blend);
            color = mix(c, color, h);
            gloss = mix(pt.center.w, gloss, h);
            fuzz = mix(pt.paint.x, fuzz, h);
            d = smin(d, dp, blend);
        }
    }
    // Singed: the soot first, under its face's paint (paint.wgsl
    // `sooty`), all over the front of its face and muzzle.
    var eyes = false;
    var fi = 0u;
    var fq = vec3<f32>(0.0);
    var face = 0.0;
    if u.face.x >= 0.0 {
        fi = u32(u.face.x);
        fq = local(fi, p);
        eyes = abs(shape_distance(parts[fi].b.w, parts[fi].shape, fq)) < 0.05;
        if eyes {
            face = clamp01(normalize(fq / parts[fi].shape.xyz).z);
        }
    }
    var mouth = false;
    var mi = 0u;
    var mq = vec3<f32>(0.0);
    if u.face.y >= 0.0 {
        mi = u32(u.face.y);
        mq = local(mi, p);
        mouth = abs(shape_distance(parts[mi].b.w, parts[mi].shape, mq)) < 0.04;
        if mouth {
            face = max(face, clamp01(normalize(mq / parts[mi].shape.xyz).z));
        }
    }
    color = sooty(color, p, facing, face);
    if eyes {
        color = paint_eyes(fq, parts[fi].shape.xyz, color, px);
    }
    if mouth {
        color = paint_mouth(mq, parts[mi].shape.xyz, color, px);
    }
    return Surf(color, gloss, fuzz);
}

// ---- shading ------------------------------------------------------------------------

fn occlusion(p: vec3<f32>, n: vec3<f32>) -> f32 {
    var occ = 0.0;
    var sca = 1.0;
    for (var i = 0; i < 5; i++) {
        let h = 0.02 + 0.14 * f32(i) / 4.0;
        occ += (h - distance_at(p + n * h)) * sca;
        sca *= 0.85;
    }
    return clamp01(1.0 - 2.2 * occ);
}

// Where a ray first meets the pet, or −1.
fn trace(o: vec3<f32>, d: vec3<f32>) -> f32 {
    // The bounding sphere, already moved by the frame.
    let center = u.bound.xyz;
    let radius = u.bound.w;
    let oc = o - center;
    let b = dot(oc, d);
    let disc = b * b - (dot(oc, oc) - radius * radius);
    if disc <= 0.0 {
        return -1.0;
    }
    let sq = sqrt(disc);
    var t = max(-b - sq, 0.0);
    let end = -b + sq;
    for (var i = 0; i < 160; i++) {
        let dist = distance_at(o + d * t);
        if dist < 4.0e-4 {
            return t;
        }
        t += dist * 0.9;
        if t > end {
            return -1.0;
        }
    }
    return -1.0;
}

// One premultiplied sample, and where the ray hit (−1 for a miss).
struct Sample {
    rgba: vec4<f32>,
    t: f32,
}

// One sample through canvas point (x, y).
fn shade(x: f32, y: f32) -> Sample {
    let w = u.cam.x;
    let h = u.cam.y;
    let ppu = u.cam.z;
    let uu = (x - w / 2.0) / ppu;
    let vv = (h - u.cam.w - y) / ppu;
    let d = u.fwd.xyz;
    let o = u.anchor.xyz + u.right.xyz * uu + u.up.xyz * vv - d * 20.0;
    let t = trace(o, d);
    if t < 0.0 {
        if u.iris.w < 0.5 {
            return Sample(vec4<f32>(0.0), -1.0);
        }
        // A soft contact shadow where the ray meets the floor.
        let tf = (FLOOR - o.y) / d.y;
        let g = o + d * tf;
        if length(g - u.bound.xyz) - u.bound.w > 0.6 + u.frame.w {
            return Sample(vec4<f32>(0.0), -1.0);
        }
        let a = 0.20 * (1.0 - ss(0.0, 0.55, distance_at(g)));
        return Sample(vec4<f32>(vec3<f32>(0.25, 0.18, 0.22) * a, a), -1.0);
    }
    let p = o + d * t;
    let pp = to_pet(p);
    let n0 = normal_at(p);
    let surf = surface(pp, 1.0 / ppu, dot(normalize(n0), -d));
    let f = ppu * 0.3;
    let fz = vec3<f32>(vnoise(pp * f), vnoise(pp * f + vec3<f32>(7.1)), vnoise(pp * f + vec3<f32>(13.7)))
        - vec3<f32>(0.5);
    let n = normalize(n0 + fz * (0.14 * surf.fuzz));
    let alb = surf.color * (0.97 + 0.06 * surf.fuzz * vnoise(pp * (f * 1.7)));
    let l = normalize(vec3<f32>(-0.55, 0.85, 0.65));
    let v = -d;
    let wrap = clamp01((dot(n, l) + 0.35) / 1.35);
    let band = ss(0.28, 0.66, wrap);
    let ao = occlusion(p, n);
    // (A model's own shadow: as mesh.wgsl `light_tone`.)
    let dark = unpack_rgb(u.gaze.w, vec3<f32>(0.76, 0.64, 0.66));
    let tone = mix(dark, vec3<f32>(1.04, 1.0, 0.97), band);
    var col = alb * tone * (0.70 + 0.30 * ao);
    let up = select(vec3<f32>(1.0, 0.85, 0.75), vec3<f32>(0.85, 0.92, 1.0), u.gaze.w > 0.0);
    col += alb * up * (0.10 * clamp01(-n.y));
    let fres = pow(clamp(1.0 - max(dot(n, v), 0.0), 0.0, 1.0), 2.5);
    col += mix(vec3<f32>(1.0, 0.96, 0.92), alb, 0.3) * (fres * 0.28 * (0.5 + 0.5 * ao));
    let hv = normalize(l + v);
    col += vec3<f32>(surf.gloss * 0.55 * pow(max(dot(n, hv), 0.0), 40.0));
    return Sample(vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0), t);
}

// ---- two passes, as on the CPU ---------------------------------------------------------
//
// Pass 1 traces one ray through every pixel centre and keeps where it hit.
// Pass 2 adds four more rays only where the silhouette or the depth jumps
// between neighbours: a few percent of the pixels.

@group(0) @binding(3) var centre_color: texture_2d<f32>;
@group(0) @binding(4) var centre_depth: texture_2d<f32>;

struct Centre {
    @location(0) color: vec4<f32>,
    @location(1) depth: f32,
}

@fragment
fn fs_centre(@builtin(position) pos: vec4<f32>) -> Centre {
    let s = shade(pos.x, pos.y);
    return Centre(s.rgba, s.t);
}

// Sub-pixel offsets for edge pixels: a rotated grid around the centre.
const SUBS = array<vec2<f32>, 4>(
    vec2<f32>(-0.125, -0.375),
    vec2<f32>(0.375, -0.125),
    vec2<f32>(0.125, 0.375),
    vec2<f32>(-0.375, 0.125),
);

const NEIGHBOURS = array<vec2<i32>, 4>(
    vec2<i32>(-1, 0),
    vec2<i32>(1, 0),
    vec2<i32>(0, -1),
    vec2<i32>(0, 1),
);

@fragment
fn fs_edges(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(pos.xy);
    let size = vec2<i32>(textureDimensions(centre_depth));
    let c = textureLoad(centre_color, at, 0);
    let t = textureLoad(centre_depth, at, 0).r;
    let hit = t >= 0.0;
    var edge = false;
    for (var i = 0; i < 4; i++) {
        let n = at + NEIGHBOURS[i];
        if any(n < vec2<i32>(0)) || any(n >= size) {
            continue;
        }
        let nt = textureLoad(centre_depth, n, 0).r;
        if (nt >= 0.0) != hit || (hit && abs(nt - t) > 0.15) {
            edge = true;
        }
    }
    if !edge {
        return c;
    }
    var acc = c;
    for (var i = 0; i < 4; i++) {
        acc += shade(pos.x + SUBS[i].x, pos.y + SUBS[i].y).rgba;
    }
    acc /= 5.0;
    return vec4<f32>(min(acc.rgb, vec3<f32>(acc.a)), acc.a);
}
