// Draws a baked, skinned pet mesh (mesh.rs): every vertex moves with up to
// four bones, then the same plush shading as pet.wgsl lights it, with the
// occlusion baked at rest and the face painted per pixel (paint.wgsl).
// A soft shadow on the floor is drawn first, under the pet.

struct Uniforms {
    // As pet.wgsl, so paint.wgsl reads the face the same way.
    cam: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    // w: the fox's spell glowing on its face, 0 … 1 (paint.wgsl).
    fwd: vec4<f32>,
    anchor: vec4<f32>,
    bound: vec4<f32>,
    face: vec4<f32>,
    eye: vec4<f32>,
    iris: vec4<f32>,
    brows: vec4<f32>,
    spots: vec4<f32>,
    blush: vec4<f32>,
    frame: vec4<f32>,
    // x: big chibi eyes (1.0); y: how far a dizzy face's spirals have
    // turned, radians (paint.wgsl `dizzy_eye`); z: cheeks rosy; w: the
    // coat's magic colour, packed (paint.wgsl `magic`).
    style: vec4<f32>,
    // x: the 眼神 (paint.wgsl `INNOCENT` …).
    gaze: vec4<f32>,
    palette: array<vec4<f32>, 16>,
    // Radii of the parts the eyes and mouth are painted on; eye_r.w: the
    // pet's turn about the vertical, radians; mouth_r.w: the clock, seconds
    // (the flames' flicker).
    eye_r: vec4<f32>,
    mouth_r: vec4<f32>,
    // The shadow: centre x and z on the floor, radii across and along the pet.
    shadow: vec4<f32>,
    // Up to two things pressing in (a finger; your two hands in a hug), two
    // rows each: xyz where (posed, world), w how deep (negative springing
    // back out); xyz which way it pushes (unit), w the dent's radius
    // (negative: struck from the side, it runs through the body, see
    // `Press::through`).
    press: array<vec4<f32>, 4>,
    // The fox's light round her while casting, 護體魔力 (packed as
    // u.style.w): x the light, y its second colour. z: its fur on end,
    // 0 … 1 (`tuft_at`); w: how spiky it stands (1 fur in tufts, less a
    // bird's feathers, puffed round).
    aura: vec4<f32>,
    // Three rows of [m | t] per bone.
    bones: array<vec4<f32>, 192>,
}

@group(0) @binding(0) var<uniform> u: Uniforms;

const FLOOR: f32 = -1.1;

// The fur's grain (value noise bending the normal and the albedo); off
// only in `--gpu-check`'s breakdown, to time what it costs (mesh_gpu.rs
// `Draw`). Read from a tiling texture (mesh_gpu.rs `fur_grain`): red,
// green and blue three noises on a lattice `FUR_TILE` across, alpha one
// 1.7 times finer.
override FUR_NOISE: bool = true;
override FUR_TILE: f32 = 16.0;
@group(0) @binding(1) var fur_tex: texture_3d<f32>;
@group(0) @binding(2) var fur_sampler: sampler;

fn clamp01(x: f32) -> f32 {
    return clamp(x, 0.0, 1.0);
}

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp01((x - e0) / (e1 - e0));
    return t * t * (3.0 - 2.0 * t);
}

// World point → clip space: the camera looks along `fwd`, pixels are
// `ppu` world units apart, and the floor under the pet sits `cam.w` pixels
// above the bottom.
fn project(p: vec3<f32>) -> vec4<f32> {
    let rel = p - u.anchor.xyz;
    let x = dot(rel, u.right.xyz) * u.cam.z + u.cam.x / 2.0;
    let y = u.cam.y - u.cam.w - dot(rel, u.up.xyz) * u.cam.z;
    let depth = 0.5 + 0.08 * dot(rel, u.fwd.xyz);
    return vec4<f32>(x / u.cam.x * 2.0 - 1.0, 1.0 - y / u.cam.y * 2.0, depth, 1.0);
}

struct In {
    @location(0) pos: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) color: vec4<f32>,
    @location(3) eye: vec4<f32>,
    @location(4) mouth: vec4<f32>,
    @location(5) bones: vec4<u32>,
    @location(6) weights: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    // Rest position, for fur noise that sticks to the pet.
    @location(1) rest: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) eye: vec4<f32>,
    @location(4) mouth: vec4<f32>,
    // x: occlusion, y: gloss.
    @location(5) shade: vec2<f32>,
    // How far up a tuft of fur on end this is, 0 … 1 (`tuft_at`).
    @location(6) tuft: f32,
    // Its colour lit plainly, worked out a vertex at a time (`plain_lit`):
    // what the four-sample pass smooths the edges with (`vs_cover`).
    @location(7) plain: vec3<f32>,
}

fn bone_point(b: u32, p: vec3<f32>) -> vec3<f32> {
    let r0 = u.bones[b * 3u];
    let r1 = u.bones[b * 3u + 1u];
    let r2 = u.bones[b * 3u + 2u];
    return vec3<f32>(dot(r0.xyz, p) + r0.w, dot(r1.xyz, p) + r1.w, dot(r2.xyz, p) + r2.w);
}

fn bone_dir(b: u32, d: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(u.bones[b * 3u].xyz, d), dot(u.bones[b * 3u + 1u].xyz, d), dot(u.bones[b * 3u + 2u].xyz, d));
}

// Fur on end (Roger's twenty-eighth pass, item 4: after 天雷): how far
// out the coat puffs (world units), a bird's feathers further, and how
// tall its tufts stand.
const FUR_PUFF: f32 = 0.04;
const BIRD_PUFF: f32 = 0.05;
const TUFT_HEIGHT: f32 = 0.15;
// Tufts across a world unit, and how wide each is at its foot (of the
// space between them).
const TUFTS: f32 = 10.0;
const TUFT_FOOT: f32 = 0.55;

// A tuft of fur on end at rest point `p`: x how far up it, 0 … 1, a cone
// round the nearest of points scattered one to a cell, so the coat
// stands up in pointed spikes; yzw its slope (per world unit).
fn tuft_at(p: vec3<f32>) -> vec4<f32> {
    let q = p * TUFTS;
    let cell = floor(q);
    var best = 9.0;
    var away = vec3<f32>(0.0);
    for (var i = 0; i < 27; i++) {
        let c = cell + vec3<f32>(f32(i % 3 - 1), f32((i / 3) % 3 - 1), f32(i / 9 - 1));
        let f = c + vec3<f32>(hash3(c), hash3(c + vec3<f32>(17.1, 3.3, 9.7)), hash3(c + vec3<f32>(41.7, 23.9, 5.1)));
        let d = length(q - f);
        if d < best {
            best = d;
            away = q - f;
        }
    }
    let h = clamp01(1.0 - best / TUFT_FOOT);
    if h <= 0.0 {
        return vec4<f32>(0.0);
    }
    let slope = -away / (max(best, 1e-4) * TUFT_FOOT) * TUFTS;
    return vec4<f32>(h, slope);
}

// How much of the fur on end shows here: the face itself (its eyes and
// mouth painted on the front) stays smooth, so it can still be read.
fn frazzle_shows(eye: vec4<f32>, mouth: vec4<f32>) -> f32 {
    var k = 1.0;
    if eye.w > 0.5 {
        k = min(k, 1.0 - 0.85 * ss(0.1, 0.5, normalize(eye.xyz / u.eye_r.xyz).z));
    }
    if mouth.w > 0.5 {
        k = min(k, 1.0 - 0.9 * ss(0.0, 0.4, normalize(mouth.xyz / u.mouth_r.xyz).z));
    }
    return k;
}

// The light the pet is lit by (`shade`), and its colour lit by it
// plainly: the albedo in the light's two tones and the occlusion, without
// the grain, the paint, the rim or the gloss. Shading once a pixel
// (mesh_gpu.rs `Draw::once`), the four-sample pass draws this alone, so
// edges inside the pet (a tail over its back) are smoothed by what its
// two sides are, as `fs_compose` (compose.wgsl) works out.
fn light() -> vec3<f32> {
    return normalize(vec3<f32>(-0.55, 0.85, 0.65));
}

fn light_tone(n: vec3<f32>) -> vec3<f32> {
    let wrap = clamp01((dot(n, light()) + 0.35) / 1.35);
    let band = ss(0.28, 0.66, wrap);
    // A model's own shadow (model.rs `Model::shadow`), or the usual rose.
    let dark = unpack_rgb(u.gaze.w, vec3<f32>(0.76, 0.64, 0.66));
    return mix(dark, vec3<f32>(1.04, 1.0, 0.97), band);
}

fn plain_lit(albedo: vec3<f32>, n: vec3<f32>, ao: f32) -> vec3<f32> {
    return clamp(albedo * light_tone(n) * (0.70 + 0.30 * ao), vec3<f32>(0.0), vec3<f32>(1.0));
}

@vertex
fn vs_pet(v: In) -> Out {
    return posed(v);
}

// Only where it lands and its plain colour: the four samples a pixel of
// shading once a pixel (mesh_gpu.rs `Draw::once`).
struct CoverOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) plain: vec3<f32>,
}

@vertex
fn vs_cover(v: In) -> CoverOut {
    let o = posed(v);
    var c: CoverOut;
    c.clip = o.clip;
    c.plain = o.plain;
    return c;
}

@fragment
fn fs_cover(i: CoverOut) -> @location(0) vec4<f32> {
    return vec4<f32>(i.plain, 1.0);
}

// A vertex skinned, pressed in and its fur put on end: where it lands and
// what its fragments are shaded with.
fn posed(v: In) -> Out {
    // Fur on end: the tufts' slope at rest, to tilt the normal as it is
    // skinned (so a tuft shades as one); none, no work.
    let fz = u.aura.z * v.color.w;
    var h0 = 0.0;
    var grest = vec3<f32>(0.0);
    if fz > 0.0 {
        let t = tuft_at(v.pos.xyz);
        h0 = t.x;
        grest = t.yzw;
    }
    var p = vec3<f32>(0.0);
    var n = vec3<f32>(0.0);
    var g = vec3<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let w = v.weights[k];
        if w > 0.0 {
            p += bone_point(v.bones[k], v.pos.xyz) * w;
            n += bone_dir(v.bones[k], v.normal.xyz) * w;
            g += bone_dir(v.bones[k], grest) * w;
        }
    }
    // The skin under a finger (or a hand) sinks the way it pushes, most in
    // the middle; the dent's walls tilt their normals in so it shades as a
    // dent.
    let size = length(n);
    for (var k = 0; k < 2; k++) {
        let at = u.press[2 * k];
        let dir = u.press[2 * k + 1];
        let depth = at.w;
        if depth != 0.0 {
            let r = abs(dir.w);
            var rel = p - at.xyz;
            if dir.w < 0.0 {
                let sight = normalize(u.fwd.xyz);
                rel -= sight * dot(rel, sight);
            }
            let q = dot(rel, rel) / (r * r);
            if q < 1.0 {
                let f = (1.0 - q) * (1.0 - q);
                p += dir.xyz * depth * f;
                let across = rel - dir.xyz * dot(rel, dir.xyz);
                n += across * (-4.0 * depth * (1.0 - q) / (r * r)) * size;
            }
        }
    }
    // Fur on end: puffed out along the normal, standing up in tufts.
    var tuft = 0.0;
    if fz > 0.0 {
        let shows = fz * frazzle_shows(v.eye, v.mouth);
        let un = normalize(n);
        let spike = u.aura.w * TUFT_HEIGHT;
        let puff = FUR_PUFF + (1.0 - u.aura.w) * BIRD_PUFF;
        p += un * ((puff + spike * h0) * shows);
        // Its sides tilted a little, so a spike shades as one (more
        // would read as lumps of clay).
        let across = g - un * dot(g, un);
        n = normalize(un - across * (0.35 * spike * shows)) * length(n);
        tuft = h0 * shows;
    }
    var o: Out;
    o.clip = project(p);
    o.normal = n;
    o.rest = v.pos.xyz;
    o.color = v.color;
    o.eye = v.eye;
    o.mouth = v.mouth;
    o.shade = vec2<f32>(v.pos.w, v.normal.w);
    o.tuft = tuft;
    o.plain = plain_lit(v.color.rgb, normalize(n), v.pos.w);
    return o;
}

@fragment
fn fs_pet(i: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(shade(i), 1.0);
}

// Shading once a pixel (mesh_gpu.rs `Draw::once`): the pet's colour, and
// its plain colour here for `fs_compose` (compose.wgsl).
struct Once {
    @location(0) color: vec4<f32>,
    @location(1) plain: vec4<f32>,
}

@fragment
fn fs_once(i: Out) -> Once {
    var o: Once;
    o.color = vec4<f32>(shade(i), 1.0);
    o.plain = vec4<f32>(i.plain, 1.0);
    return o;
}

// The pet's colour at a fragment: its coat with the face painted on, the
// grain, lit (the light's two tones, occlusion, the rim, the gloss), and
// what glows on it.
fn shade(i: Out) -> vec3<f32> {
    let ppu = u.cam.z;
    let px = 1.0 / ppu;
    var color = i.color.rgb;
    let fuzz = i.color.w;
    // Singed: the soot under its face's paint (paint.wgsl `sooty`).
    if u.right.w > 0.0 {
        var face = 0.0;
        if i.eye.w > 0.5 {
            face = clamp01(normalize(i.eye.xyz / u.eye_r.xyz).z);
        }
        if i.mouth.w > 0.5 {
            face = max(face, clamp01(normalize(i.mouth.xyz / u.mouth_r.xyz).z));
        }
        color = sooty(color, i.rest, dot(normalize(i.normal), -u.fwd.xyz), face);
    }
    if i.eye.w > 0.5 {
        color = paint_eyes(i.eye.xyz, u.eye_r.xyz, color, px);
    }
    if i.mouth.w > 0.5 {
        color = paint_mouth(i.mouth.xyz, u.mouth_r.xyz, color, px);
    }
    if i.eye.w < -0.5 {
        color = woven(i.eye.xy, i.eye.z, color, i.mouth.xyz, px);
    }
    let pp = i.rest;
    var n = normalize(i.normal);
    // Without the grain, the albedo it averages to.
    var alb = color * (0.97 + 0.03 * fuzz);
    // Fur on end, the grain rougher.
    let rough = 0.14 + 0.22 * u.aura.z;
    if FUR_NOISE {
        let f = ppu * 0.3;
        let g = textureSampleLevel(fur_tex, fur_sampler, pp * (f / FUR_TILE), 0.0);
        n = normalize(n + (g.xyz - vec3<f32>(0.5)) * (rough * fuzz));
        alb = color * (0.97 + 0.06 * fuzz * g.w);
    }
    // A tuft's tip catches the light a little.
    alb *= 1.0 + 0.08 * i.tuft;
    let l = light();
    let v = -u.fwd.xyz;
    let ao = i.shade.x;
    var col = alb * light_tone(n) * (0.70 + 0.30 * ao);
    // Light thrown back up from the floor, warm but for a cool pet's.
    let up = select(vec3<f32>(1.0, 0.85, 0.75), vec3<f32>(0.85, 0.92, 1.0), u.gaze.w > 0.0);
    col += alb * up * (0.10 * clamp01(-n.y));
    // (Seen at all with its normal well away from you, it is skin in a fold,
    // an armpit with the arm brought forward: no edge, no light on it.)
    let fold = ss(0.0, 0.3, -dot(n, v));
    let fres = pow(clamp(1.0 - max(dot(n, v), 0.0), 0.0, 1.0), 2.5) * (1.0 - fold);
    col += mix(vec3<f32>(1.0, 0.96, 0.92), alb, 0.3) * (fres * 0.28 * (0.5 + 0.5 * ao));
    let hv = normalize(l + v);
    col += vec3<f32>(i.shade.y * 0.55 * pow(max(dot(n, hv), 0.0), 40.0));
    col = clamp(col, vec3<f32>(0.0), vec3<f32>(1.0));
    if i.eye.w > 0.5 {
        col = spell_glow(i.eye.xyz, u.eye_r.xyz, col, px, magic_light(aura_light()));
    }
    col = aura_lit(col, n, fres, pp.y);
    col = flame_tails(i.mouth.w, pp, ao, col);
    return col;
}

// A woven border on a figure made in Blender (mesh.rs `import`, its `w`
// lines): a gold cord along each edge with a fine line inside it, and down
// the middle a running scroll (卷草紋), a vine waving along the band with a
// curl hanging in each bend and a bead in each curl, in the pattern's
// colour `gold` on the band's own. `b`: along the band and across it, in
// half-widths (`half` wide each side); `px`: a pixel, in model units.
fn woven(b: vec2<f32>, half: f32, base: vec3<f32>, gold: vec3<f32>, px: f32) -> vec3<f32> {
    let x = b.x;
    let y = b.y;
    let ay = abs(y);
    var d = 0.8 - ay;
    d = min(d, abs(ay - 0.67) - 0.025);
    let period = 2.6;
    let amp = 0.3;
    let k = 6.2831853 / period;
    let y0 = amp * sin(k * x);
    let slope = amp * k * cos(k * x);
    d = min(d, abs(y - y0) / sqrt(1.0 + slope * slope) - 0.05);
    let n = floor(x / (0.5 * period));
    let side = select(1.0, -1.0, fract(n * 0.5) > 0.25);
    let bend = (n + 0.5) * 0.5 * period;
    let q = vec2<f32>(x, y) - vec2<f32>(bend + 0.28, side * (amp - 0.24));
    d = min(d, abs(length(q) - 0.18) - 0.042);
    d = min(d, length(q) - 0.06);
    // A small leaf off the vine before each bend, on its outer side.
    let lq = vec2<f32>(x, y) - vec2<f32>(bend - 0.42, side * 0.44);
    d = min(d, length(lq * vec2<f32>(0.75, 1.6)) - 0.07);
    let aa = 1.2 * px / max(half, 1e-4);
    return mix(base, gold, 1.0 - ss(-aa, aa, d));
}

// Her light round her while casting, 護體魔力 (u.aura.x), and its second
// colour (u.aura.y); none: the magic and white.
fn aura_light() -> vec3<f32> {
    return unpack_rgb(u.aura.x, magic());
}

fn aura_second() -> vec3<f32> {
    return unpack_rgb(u.aura.y, vec3<f32>(1.0));
}

// The fox casting (fwd.w, as her face's glow), lit by her own light round
// her as a pet in the sunbeam is by the sun (Roger's thirtieth pass, item
// 5): a wash of the light from the ring at her feet, strongest low down and
// on what faces down, and a rim of its second colour along her outline
// (`fres`, how much the surface turns away from you). A dark light (夜色's
// purple) washes her as a shadow would; its second colour (red) is the rim
// that glows. `y`: the point's height (rest pose, world). Only a pet with
// a seal casts (as `spell_glow`): on any other the glow changes nothing.
fn aura_lit(lit: vec3<f32>, n: vec3<f32>, fres: f32, y: f32) -> vec3<f32> {
    let g = u.fwd.w;
    if g <= 0.0 || u.spots.w < 0.0 {
        return lit;
    }
    let a = aura_light();
    let low = 1.0 - 0.6 * ss(0.0, 2.6, y - FLOOR);
    let below = 0.35 + 0.65 * clamp01(0.5 - 0.5 * n.y);
    let w = g * low * below;
    var tinted: vec3<f32>;
    if dot(a, vec3<f32>(0.3, 0.59, 0.11)) < 0.4 {
        tinted = lit * mix(vec3<f32>(1.0), min(a * 1.4, vec3<f32>(1.0)), 0.7);
    } else {
        tinted = lit * mix(vec3<f32>(1.0), a, 0.6) + a * 0.25;
    }
    // Stronger than the sunbeam's, and pulsing (Roger, 2026-11-30: more
    // 中二, more to see).
    let pulse = 0.9 + 0.1 * sin(6.2831853 * 1.5 * u.mouth_r.w);
    var c = mix(lit, clamp(tinted, vec3<f32>(0.0), vec3<f32>(1.0)), 0.85 * w * pulse);
    let rim = magic_light(aura_second());
    c = mix(c, rim, clamp01(g * pulse * (0.7 + 0.3 * low) * ss(0.1, 0.6, fres)));
    return c;
}

// The fox casting (fwd.w, as her face's glow): her tails burn from white at
// the root through her coat's magic colour to a deeper one at the tips
// (Roger's picture 施法狀態; his twenty-eighth pass, item 3: one colour per
// coat), a warm one (white's red, gold's gold) going through gold on the
// way, as a flame does; the colours licking up and down them as a flame
// flickers, and glowing a little of their own. `m` is the vertex's
// mouth.w: minus how much it is a tail's, and past -1 how far along it
// (mesh.rs).
fn flame_tails(m: f32, pp: vec3<f32>, ao: f32, lit: vec3<f32>) -> vec3<f32> {
    let g = u.fwd.w;
    let tail = clamp01(-m);
    if g <= 0.0 || tail <= 0.0 {
        return lit;
    }
    let s = max(-m - 1.0, 0.0);
    let t = u.mouth_r.w;
    let flick = vnoise(pp * 2.6 + vec3<f32>(0.0, -2.4 * t, 0.9 * t));
    let h = clamp01(s + 0.28 * (flick - 0.5));
    let mc = magic();
    let glow = magic_light(mc);
    let warm = clamp01((mc.r - mc.b) * 2.0);
    let light = mix(mix(glow, vec3<f32>(1.0), 0.45), vec3<f32>(1.0, 0.84, 0.36), 0.8 * warm);
    var fc = mix(vec3<f32>(1.0, 0.99, 0.95), light, ss(0.3, 0.55, h));
    fc = mix(fc, mc, ss(0.55, 0.78, h));
    fc = mix(fc, mc * 0.8, ss(0.8, 0.97, h));
    // The fur's own light and shade kept under the colour, a glow on top
    // (half of it: on a dark coat, night's, all of it greyed the flames).
    let shade = 0.5 + 0.5 * dot(lit, vec3<f32>(0.3, 0.55, 0.15));
    let burn = fc * (0.5 + 0.55 * shade) + 0.09 * glow * flick;
    return mix(lit, clamp(burn, vec3<f32>(0.0), vec3<f32>(1.0)), g * tail * ss(0.0, 0.25, s + 0.15));
}

struct ShadowOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
}

// A quad on the floor under the pet, turned with it.
@vertex
fn vs_shadow(@builtin(vertex_index) k: u32) -> ShadowOut {
    let c = vec2<f32>(select(-1.0, 1.0, (k & 1u) == 1u), select(-1.0, 1.0, k >= 2u));
    let r = c * u.shadow.zw * 1.6;
    let yaw = u.eye_r.w;
    let s = sin(yaw);
    let co = cos(yaw);
    let world = vec3<f32>(u.shadow.x + co * r.x + s * r.y, FLOOR, u.shadow.y - s * r.x + co * r.y);
    var o: ShadowOut;
    o.clip = project(world);
    o.clip.z = 0.999;
    o.at = c * 1.6;
    return o;
}

@fragment
fn fs_shadow(i: ShadowOut) -> @location(0) vec4<f32> {
    let a = 0.20 * (1.0 - ss(0.45, 1.25, length(i.at)));
    return vec4<f32>(vec3<f32>(0.25, 0.18, 0.22) * a, a);
}

// The pet in one flat colour: only `--gpu-check`'s breakdown, to time
// covering four samples a pixel without shading them (mesh_gpu.rs `Draw`).
@fragment
fn fs_flat() -> @location(0) vec4<f32> {
    return vec4<f32>(1.0, 0.8, 0.6, 1.0);
}
