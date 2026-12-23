// Shared by pet.wgsl (ray-marched) and mesh.wgsl (skinned mesh): the face
// painted in a part's own frame, as face.rs on the CPU, and the fur noise.
// Each shader's own `u` carries the face uniforms these read, under the same
// names.

fn ink(d: f32, aa: f32) -> f32 {
    return 1.0 - ss(-aa, aa, d);
}

fn ell(uv: vec2<f32>, c: vec2<f32>, r: vec2<f32>) -> f32 {
    return length((uv - c) / r) - 1.0;
}

fn arc(uv: vec2<f32>, c: vec2<f32>, r: f32, w: f32) -> f32 {
    return abs(length(uv - c) - r) - w;
}

fn segment(uv: vec2<f32>, a: vec2<f32>, b: vec2<f32>, w: f32) -> f32 {
    let pa = uv - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - w;
}

fn tapered(uv: vec2<f32>, a: vec2<f32>, b: vec2<f32>, r1: f32, r2: f32) -> f32 {
    let pa = uv - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - (r1 + (r2 - r1) * h);
}

// A petal from `a` to `b`: pointed at both ends, `w` wide (half), widest
// later along the bigger `skew` is over 1, its middle bowed out by `bend`
// to the left of the way it goes, as face.rs `petal`.
fn petal(uv: vec2<f32>, a: vec2<f32>, b: vec2<f32>, w: f32, bend: f32, skew: f32) -> f32 {
    let pa = uv - a;
    let ba = b - a;
    let l = max(length(ba), 1e-4);
    let h = clamp(dot(pa, ba) / (l * l), 0.0, 1.0);
    let bow = bend * sin(3.14159265 * h);
    // (Past its ends sin(π h) comes out a hair under 0, and pow of that is
    // NaN: on some GPUs the whole half plane past a tip took its colour.)
    let r = w * pow(max(sin(3.14159265 * pow(h, skew)), 0.0), 0.8) + 0.002;
    return length(pa - ba * h - vec2<f32>(-ba.y, ba.x) / l * bow) - r;
}

// The fox's seal (咒印), as face.rs `seal_marks` at rest (after Roger's
// 平常 picture, placed from her eyes, `eye`: their middle x, y and radii):
// three leaves on her forehead, strokes on her cheeks broad at their outer
// end, two on her beast form (`beast`), three fanned on her human one.
// Casting (`g`, 0 … 1), it grows from that into the lotus of his 拆解圖2:
// the leaves taller, the middle one with a hollow in it, a petal opening
// out and up under them either side; the strokes longer and bolder; on her
// human face a flick of eyeliner at each eye's outer corner (no rings
// round the eyes: 「這樣很像被揍過」; her eyes glow instead, `spell_glow`).
// `grow`: all of it that much wider. x: coverage; y: a soft halo round it;
// z: its lighter inside, the rest of x its rim.
fn seal_marks(uv: vec2<f32>, aa: f32, eye: vec4<f32>, beast: bool, g: f32, grow: f32) -> vec3<f32> {
    let ex = eye.x;
    let ey = eye.y;
    let rx = eye.z;
    let ry = eye.w;
    let rise = ss(0.0, 0.6, g);
    let wing = ss(0.25, 0.8, g);
    let mid = select(CREST_HUMAN_MID, CREST_BEAST_MID, beast);
    let leafy = select(CREST_HUMAN_SIDE, CREST_BEAST_SIDE, beast);
    let base = vec2<f32>(0.0, ey);
    let foot = leafy.y;
    // Casting, the crest grows up from its foot.
    let tall = 1.0 + 0.3 * rise;
    let m0 = base + vec2<f32>(0.0, foot + (mid.x - foot) * tall) * ex;
    let m1 = base + vec2<f32>(0.0, foot + (mid.y - foot) * tall) * ex;
    let wide = 1.0 + 0.45 * rise;
    var d = petal(uv, m0, m1, mid.z * wide * ex, 0.0, 1.0);
    let hollow = length((uv - mix(m0, m1, 0.45)) / vec2<f32>(1.0, 2.0)) - 0.05 * ex * ss(0.3, 0.7, g);
    if g > 0.3 {
        d = max(d, -hollow);
    }
    for (var k = 0; k < 2; k++) {
        let side = select(-1.0, 1.0, k == 1);
        let out = vec2<f32>(side, 1.0);
        let a = base + leafy.xy * out * ex;
        let tip = vec2<f32>(leafy.z * wide, foot + (leafy.w - foot) * tall);
        let b = base + tip * out * ex;
        let lw = select(0.075, 0.085, beast) * (1.0 + 0.2 * rise) * ex;
        d = min(d, petal(uv, a, b, lw, -(0.04 + 0.05 * rise) * side * ex, 1.0));
        if wing > 0.0 {
            let w0 = base + vec2<f32>(leafy.x + 0.08, foot - 0.06) * out * ex;
            let w1 = base + vec2<f32>(leafy.z * 1.9, foot + 0.62 * (leafy.w - foot)) * out * ex;
            d = min(d, petal(uv, w0, mix(w0, w1, wing), 0.07 * wing * ex, -0.12 * wing * side * ex, 1.3));
        }
        for (var i = 0; i < select(3, 2, beast); i++) {
            let s = stroke(i, beast);
            let bow = stroke_bow(i, beast);
            let from_eye = vec2<f32>(0.0, ey - ry);
            let q0 = from_eye + s.xy * vec2<f32>(side, -1.0) * ex;
            var q1 = from_eye + s.zw * vec2<f32>(side, -1.0) * ex;
            q1 = q0 + (q1 - q0) * (1.0 + 0.22 * g);
            d = min(d, petal(uv, q0, q1, bow.x * (1.0 + 0.35 * g) * ex, -bow.y * side * ex, 1.6));
        }
        if g > 0.0 && !beast {
            let f0 = vec2<f32>((ex + 0.9 * rx) * side, ey + 0.35 * ry);
            let f1 = vec2<f32>((ex + (0.9 + 0.5 * ss(0.3, 1.0, g)) * rx) * side, ey + 0.75 * ry);
            d = min(d, tapered(uv, f0, f1, 0.016 * ss(0.2, 0.5, g), 0.002));
        }
    }
    return vec3<f32>(ink(d - grow, aa), ink(d - 0.04, aa * 6.0), ink(d + SEAL_RIM, aa));
}

// The seal's figures, as face.rs `SEAL_RIM`, `CREST_*` and `STROKES_*`: the
// middle leaf's foot, tip and half width; a side leaf's foot and tip.
const SEAL_RIM: f32 = 0.009;
const CREST_HUMAN_MID: vec3<f32> = vec3<f32>(0.88, 1.45, 0.085);
const CREST_HUMAN_SIDE: vec4<f32> = vec4<f32>(0.055, 0.72, 0.3, 1.13);
const CREST_BEAST_MID: vec3<f32> = vec3<f32>(0.62, 1.46, 0.1);
const CREST_BEAST_SIDE: vec4<f32> = vec4<f32>(0.08, 0.58, 0.4, 1.2);

// Cheek stroke `i` (0 the top): its inner end in xy, its outer one in zw.
fn stroke(i: i32, beast: bool) -> vec4<f32> {
    if beast {
        return select(vec4<f32>(1.31, 0.51, 1.96, 0.32), vec4<f32>(1.3, 0.2, 1.93, -0.18), i == 0);
    }
    if i == 0 {
        return vec4<f32>(1.03, 0.09, 1.58, -0.04);
    }
    return select(vec4<f32>(1.14, 0.36, 1.55, 0.44), vec4<f32>(1.07, 0.24, 1.6, 0.2), i == 1);
}

// Its half width and how far it bows downward.
fn stroke_bow(i: i32, beast: bool) -> vec2<f32> {
    if beast {
        return select(vec2<f32>(0.07, 0.09), vec2<f32>(0.06, 0.08), i == 0);
    }
    if i == 0 {
        return vec2<f32>(0.05, 0.05);
    }
    return select(vec2<f32>(0.04, 0.03), vec2<f32>(0.045, 0.045), i == 1);
}

// Her seal on this face (`seal_marks`), her beast form's or her human's.
fn seal_at(uv: vec2<f32>, aa: f32, g: f32, grow: f32) -> vec3<f32> {
    return seal_marks(uv, aa, u.eye, u.gaze.y > 0.5, g, grow);
}

// A big chibi eye, as face.rs `chibi_eye`.
fn chibi_eye(c0: vec3<f32>, uv: vec2<f32>, ec: vec2<f32>, r: vec2<f32>, side: f32, iris: vec3<f32>, ink_c: vec3<f32>, aa: f32) -> vec3<f32> {
    let rx = r.x;
    let ry = r.y;
    let white = vec3<f32>(1.0);
    let open = ell(uv, ec, r);
    var c = mix(c0, vec3<f32>(0.98, 0.97, 0.99), ink(open, aa));
    // White either side of the iris, the iris lighter in its middle
    // (Roger's reference, the thirty-fourth pass).
    let ic = vec2<f32>(ec.x, ec.y - 0.06 * ry);
    // Her one-to-one human form's: the iris fuller, the lash thinner.
    let full = u.gaze.z > 0.5;
    let ir = select(vec2<f32>(0.64, 0.86), vec2<f32>(0.74, 0.96), full) * r;
    let di = max(ell(uv, ic, ir), open);
    let t = ss(-ir.y, ir.y, uv.y - ic.y);
    let glow = 1.0 - ss(0.0, 0.8, length((uv - ic) / ir));
    let shade = mix(mix(mix(iris, white, 0.4), iris * 0.45, t), mix(iris, white, 0.55), 0.45 * glow);
    c = mix(c, shade, ink(di, aa));
    let rim = max(abs(ell(uv, ic, ir)) * ir.x - 0.012, open);
    c = mix(c, iris * 0.35, ink(rim, aa));
    c = mix(c, mix(iris * 0.18, ink_c, 0.5), ink(max(ell(uv, ic, vec2<f32>(0.36 * rx, 0.46 * ry)), open), aa));
    let top = ss(ec.y - 0.35 * ry, ec.y + 0.7 * ry, uv.y);
    let lash = max(abs(open) * rx - (0.004 + select(0.03, 0.022, full) * top), ec.y - 0.2 * ry - uv.y);
    let flick = tapered(
        uv,
        vec2<f32>(ec.x + 0.8 * rx * side, ec.y + 0.45 * ry),
        vec2<f32>(ec.x + (rx + 0.1) * side, ec.y + 0.75 * ry),
        0.03,
        0.004,
    );
    c = mix(c, ink_c, ink(min(lash, flick), aa));
    let hl = vec2<f32>(ec.x + 0.3 * rx, ec.y + 0.32 * ry);
    c = mix(c, white, ink(length(uv - hl) - 0.24 * rx, aa));
    let hl2 = vec2<f32>(ec.x - 0.28 * rx, ec.y - 0.38 * ry);
    return mix(c, white, 0.85 * ink(length(uv - hl2) - 0.11 * rx, aa));
}

// Looks, as numbered in `look_index`.
const OPEN: i32 = 0;
const HALF: i32 = 1;
const SHUT: i32 = 2;
const HAPPY: i32 = 3;
const LAUGH: i32 = 4;
const FED_UP: i32 = 5;
const POUT: i32 = 6;
const ASLEEP: i32 = 7;
const YAWN: i32 = 8;
const BLEP: i32 = 9;
const PANT: i32 = 10;
const DIZZY: i32 = 11;
const SQUASHED: i32 = 12;

// 眼神, as numbered in `Gaze::index`; PLAIN for her human form's eye,
// which keeps its own whatever the gaze.
const PLAIN: i32 = -1;
const INNOCENT: i32 = 0;
const JADED: i32 = 1;
const SLY: i32 = 2;
const SLEEPY: i32 = 3;
const DOPEY: i32 = 4;

// A lid across an eye, as face.rs `Lid`: in eye radii, its height at the
// eye's middle, how far it rises toward the outer corner, how far its
// middle arches up past that.
const NO_TOP: vec3<f32> = vec3<f32>(2.0, 0.0, 0.0);
const NO_LOW: vec3<f32> = vec3<f32>(-2.0, 0.0, 0.0);
const HALF_LID: vec3<f32> = vec3<f32>(0.05, 0.0, 0.0);
const BLINK_DROP: f32 = 0.45;

// How a gaze draws an open eye, as face.rs `Cut`.
struct Cut {
    scale: f32,
    top: vec3<f32>,
    low: vec3<f32>,
    pupil: f32,
    glance: f32,
    shine: i32,
    gloss: bool,
}

// The gaze the eyes are drawn with.
fn gaze() -> i32 {
    if u.style.x > 0.5 {
        return PLAIN;
    }
    return i32(u.gaze.x);
}

// As face.rs `cut`.
fn gaze_cut(g: i32) -> Cut {
    var k = Cut(1.0, NO_TOP, NO_LOW, 1.0, 0.0, 2, false);
    if g == INNOCENT {
        k.gloss = true;
    } else if g == JADED {
        k.top = HALF_LID;
        k.pupil = 0.6;
        k.shine = 0;
    } else if g == SLY {
        k.top = vec3<f32>(0.05, 0.3, 0.0);
        k.pupil = 0.9;
        k.glance = 0.25;
        k.shine = 1;
    } else if g == SLEEPY {
        k.top = vec3<f32>(-0.32, -0.18, 0.1);
        k.shine = 1;
    } else if g == DOPEY {
        k.scale = 0.8;
    }
    return k;
}

// 厭世 and 睏睏 keep their lid in every mood (face.rs `Gaze::lidded`).
fn lidded(g: i32) -> bool {
    return g == JADED || g == SLEEPY;
}

// As face.rs `GLARE`: a lidded gaze cross, its own lid slanted further
// down to the inner corner (x) and lowered as much (y).
const GLARE: vec2<f32> = vec2<f32>(0.3, 0.3);

// A lidded gaze's happy eye, a flat ^ along its own lid: as face.rs
// `lidded_happy`.
fn lidded_happy(uv: vec2<f32>, ec: vec2<f32>, r: vec2<f32>, side: f32, lid: vec3<f32>, w: f32) -> f32 {
    let t = clamp((uv.x - ec.x) / r.x * side, -1.0, 1.0);
    let p = vec2<f32>(uv.x, uv.y - r.y * lid.y * t);
    let top = ec.y + (lid.x + lid.z) * r.y;
    let rr = 1.6 * r.x;
    return max(max(arc(p, vec2<f32>(ec.x, top - rr), rr, w), abs(uv.x - ec.x) - 0.85 * r.x), top - 0.5 * rr - p.y);
}

// Height of lid `l` over the eye at `ec` (radii `r`, on `side`) at uv's x,
// as face.rs `lid_y`.
fn lid_y(uv: vec2<f32>, ec: vec2<f32>, r: vec2<f32>, side: f32, l: vec3<f32>) -> f32 {
    let t = clamp((uv.x - ec.x) / r.x * side, -1.0, 1.0);
    return ec.y + r.y * (l.x + l.y * t + l.z * (1.0 - t * t));
}

// The open part of an eye cut by `k`'s lids: its signed distance.
fn eye_open(uv: vec2<f32>, ec: vec2<f32>, r: vec2<f32>, side: f32, k: Cut) -> f32 {
    return max(max(ell(uv, ec, r), uv.y - lid_y(uv, ec, r, side, k.top)), lid_y(uv, ec, r, side, k.low) - uv.y);
}

// An almond eye, as face.rs `almond_eye`: tipped up at its outer corner,
// the white showing either side of the iris, a heavy upper lid line
// flicking out.
fn almond_eye(c0: vec3<f32>, uv0: vec2<f32>, ec: vec2<f32>, r: vec2<f32>, side: f32, k: Cut, iris: vec3<f32>, ink_c: vec3<f32>, pupil: f32, aa: f32) -> vec3<f32> {
    let sn = sin(ALMOND_TIP * side);
    let cs = cos(ALMOND_TIP * side);
    let d = uv0 - ec;
    let q = vec2<f32>(d.x * cs + d.y * sn, d.y * cs - d.x * sn);
    let uv = ec + q;
    if !wide_open(k) {
        return open_eye(c0, uv, ec, r, side, k, iris, ink_c, pupil, aa);
    }
    let open = ell(uv, ec, r);
    var c = mix(c0, vec3<f32>(0.96, 0.96, 0.98), ink(open * r.y, aa));
    // (Cut off where the eye ends: the iris is taller than it.)
    let seen = open_eye(c, uv, ec, r * vec2<f32>(0.74, 1.04), side, k, iris, ink_c, pupil, aa);
    c = mix(c, seen, ink(open * r.y, aa));
    let out = q.x * side;
    let thick = 0.008 + 0.03 * ss(-r.x, r.x, out);
    let lid = max(abs(open) * r.y - thick, 0.12 * r.y - q.y);
    let flick = tapered(vec2<f32>(out, q.y), vec2<f32>(0.84 * r.x, 0.46 * r.y), vec2<f32>(r.x + 0.1, 0.86 * r.y), 0.03, 0.003);
    c = mix(c, ink_c, 0.6 * ink(abs(open) * r.y - 0.005, aa));
    return mix(c, ink_c, ink(min(lid, flick), aa));
}

// How far an almond eye is tipped, radians (as face.rs).
const ALMOND_TIP: f32 = 0.13;

// No lid of the gaze's over the eye, above or below.
fn wide_open(k: Cut) -> bool {
    return k.top.x >= 1.5 && k.low.x <= -1.5;
}

// An open eye cut by `k`'s lids, as face.rs `open_eye`.
fn open_eye(c0: vec3<f32>, uv: vec2<f32>, ec: vec2<f32>, r: vec2<f32>, side: f32, k: Cut, iris_c: vec3<f32>, ink_c: vec3<f32>, pupil: f32, aa: f32) -> vec3<f32> {
    let rx = r.x;
    let ry = r.y;
    let white = vec3<f32>(1.0);
    let d = eye_open(uv, ec, r, side, k);
    var iris = iris_c;
    if k.gloss {
        let lit = mix(iris_c, white, select(0.3, 0.45, pupil < 1.0));
        iris = mix(iris_c, lit, 1.0 - ss(ec.y - ry, ec.y + 0.2 * ry, uv.y));
        if pupil < 1.0 {
            // A soft dark rim round the top of a coloured iris.
            let rim = ss(-0.24, -0.06, ell(uv, ec, r)) * ss(ec.y - 0.3 * ry, ec.y + 0.5 * ry, uv.y);
            iris = mix(iris, iris_c * 0.45, 0.8 * rim);
        }
    }
    var c = mix(c0, iris, ink(d, aa));
    let p = pupil * k.pupil;
    if p < 1.0 {
        let pc = vec2<f32>(ec.x + k.glance * rx, ec.y);
        c = mix(c, ink_c, ink(max(ell(uv, pc, vec2<f32>(rx * p, ry * p)), d), aa));
    }
    if k.shine == 2 {
        let hl = vec2<f32>(ec.x - 0.30 * rx, ec.y + 0.36 * ry);
        c = mix(c, white, ink(max(length(uv - hl) - 0.38 * rx, d), aa));
        let hl2 = vec2<f32>(ec.x + 0.35 * rx, ec.y - 0.36 * ry);
        c = mix(c, white, ink(max(length(uv - hl2) - 0.17 * rx, d), aa));
    } else if k.shine == 1 {
        let hl = vec2<f32>(ec.x - 0.25 * rx, ec.y - 0.35 * ry);
        c = mix(c, white, ink(max(length(uv - hl) - 0.16 * rx, d), aa));
    }
    let across = abs(uv.x - ec.x) - 1.05 * rx;
    if k.top.x < 1.5 {
        let l = max(abs(uv.y - lid_y(uv, ec, r, side, k.top)) - 0.13 * ry, across);
        c = mix(c, ink_c, ink(l, aa));
    }
    if k.low.x > -1.5 {
        let l = max(abs(uv.y - lid_y(uv, ec, r, side, k.low)) - 0.07 * ry, across);
        c = mix(c, ink_c, ink(l, aa));
    }
    return c;
}

// A tear on the lower lid by the outer corner, as face.rs `tear`.
fn tear(c0: vec3<f32>, uv: vec2<f32>, ec: vec2<f32>, r: vec2<f32>, side: f32, aa: f32) -> vec3<f32> {
    let rx = r.x;
    let at = vec2<f32>(ec.x + 0.5 * rx * side, ec.y - 0.95 * r.y);
    let d = tapered(uv, at, vec2<f32>(at.x, at.y + 0.6 * rx), 0.3 * rx, 0.04 * rx);
    let c = mix(c0, vec3<f32>(0.62, 0.84, 1.0), 0.9 * ink(d, aa));
    let glint = length(uv - vec2<f32>(at.x - 0.1 * rx, at.y + 0.06 * rx)) - 0.09 * rx;
    return mix(c, vec3<f32>(1.0), ink(glint, aa));
}

// As face.rs `DIZZY_TURNS`, `DIZZY_SIZE`.
const DIZZY_TURNS: f32 = 1.75;
const DIZZY_SIZE: f32 = 1.3;

// A dizzy eye (@), as face.rs `dizzy_eye`: a pale disc, a spiral of ink
// winding in from its rim, turned `spin` radians (u.style.y; the two eyes
// mirror each other).
fn dizzy_eye(c0: vec3<f32>, uv: vec2<f32>, ec: vec2<f32>, r0: vec2<f32>, side: f32, ink_c: vec3<f32>, spin: f32, aa: f32) -> vec3<f32> {
    let r = r0 * DIZZY_SIZE;
    let p = vec2<f32>((uv.x - ec.x) / r.x * side, (uv.y - ec.y) / r.y);
    let rho = length(p);
    let mean = 0.5 * (r.x + r.y);
    let disc = ell(uv, ec, r);
    var c = mix(c0, vec3<f32>(1.0), 0.9 * ink(disc, aa));
    let theta = atan2(p.y, p.x) + spin;
    let t = rho * DIZZY_TURNS - theta / 6.2831853;
    let line = abs(fract(t + 0.5) - 0.5) / DIZZY_TURNS * mean - 0.07 * mean;
    let spiral = max(max(line, rho - 1.0), 0.06 - rho);
    c = mix(c, ink_c, ink(spiral, aa));
    return mix(c, ink_c, ink(abs(disc) * mean - 0.035 * mean, aa));
}

// An eye squeezed shut under a weight (重力), as face.rs `squashed_eye`:
// a > < pressed flat and drawn out sideways, two wrinkles of strain past
// its outer corner. Its signed distance.
fn squashed_eye(uv: vec2<f32>, ec: vec2<f32>, r: vec2<f32>, side: f32, w: f32) -> f32 {
    let tip = vec2<f32>(ec.x - 0.55 * r.x * side, ec.y);
    let a = vec2<f32>(ec.x + 0.7 * r.x * side, ec.y + 0.3 * r.y);
    let b = vec2<f32>(ec.x + 0.7 * r.x * side, ec.y - 0.3 * r.y);
    var d = min(segment(uv, a, tip, w), segment(uv, b, tip, w));
    d = min(d, segment(uv, vec2<f32>(ec.x + 1.05 * r.x * side, ec.y + 0.35 * r.y), vec2<f32>(ec.x + 1.45 * r.x * side, ec.y + 0.6 * r.y), 0.55 * w));
    d = min(d, segment(uv, vec2<f32>(ec.x + 1.05 * r.x * side, ec.y - 0.3 * r.y), vec2<f32>(ec.x + 1.45 * r.x * side, ec.y - 0.5 * r.y), 0.55 * w));
    return d;
}

fn paint_eyes(q: vec3<f32>, r: vec3<f32>, base: vec3<f32>, px: f32) -> vec3<f32> {
    let n = normalize(q / r);
    if n.z < 0.15 {
        return base;
    }
    let uv = n.xy;
    let ry_part = r.y;
    let aa = px / ry_part;
    // Sooty (`sooty`), its strokes white on the soot, its eyes white
    // ovals; the spirals keep their ink in their white discs.
    let soot = u.right.w;
    let sooted = soot > SOOT_EYES;
    let face_ink = u.palette[u32(u.face.w)].rgb;
    let ink_c = select(face_ink, SOOT_INK, sooted);
    let white = vec3<f32>(1.0);
    let look = i32(u.face.z);
    let g = gaze();
    let k = gaze_cut(g);
    var c = base;
    for (var e = 0; e < 2; e++) {
        let side = select(-1.0, 1.0, e == 1);
        let ec = vec2<f32>(u.eye.x * side, u.eye.y);
        let rx = u.eye.z;
        let ry = u.eye.w;
        if u.spots.x >= 0.0 {
            let d = ell(uv, vec2<f32>(u.brows.x * side, u.brows.y), u.brows.zw);
            c = mix(c, u.palette[u32(u.spots.x)].rgb, ink(d, aa));
        }
        // Pressed flat, the cheeks sag: the blush lower and wider (face.rs
        // `sagging`).
        var blush = u.blush;
        if look == SQUASHED {
            blush = vec4<f32>(u.blush.x * 1.05, u.blush.y - 0.08, u.blush.z * 1.3, u.blush.w * 0.85);
        }
        let db = ell(uv, vec2<f32>(blush.x * side, blush.y), blush.zw);
        c = mix(c, u.palette[u32(u.spots.y)].rgb, 0.55 * (1.0 - soot) * ink(db, aa * 8.0));
        // Rosy from a squeeze of its cheeks (u.style.z, mesh.wgsl only):
        // the blush deeper and wider, pink (never a sore red).
        let rosy = u.style.z;
        if rosy > 0.0 {
            let dr = ell(uv, vec2<f32>(blush.x * side, blush.y), blush.zw * (1.0 + 0.45 * rosy));
            c = mix(c, vec3<f32>(1.0, 0.55, 0.62), 0.65 * rosy * ink(dr, aa * 10.0));
        }
        if u.iris.z > 0.5 {
            for (var i = 0; i < 3; i++) {
                let y = -0.31 + 0.06 * f32(i);
                let a = vec2<f32>(0.40 * side, y);
                let b = vec2<f32>(0.66 * side, y + 0.05 * (f32(i) - 1.0));
                c = mix(c, ink_c, 0.45 * ink(segment(uv, a, b, 0.007), aa));
            }
        }
        if u.spots.z >= 0.0 && u.gaze.z < 0.5 {
            // Eyeliner: a flick out of the outer corner, under the eye
            // (face.rs `liner`); an almond eye draws its own.
            let la = vec2<f32>(ec.x + 0.85 * rx * side, ec.y + 0.1 * ry);
            let lb = vec2<f32>(ec.x + (rx + 0.13) * side, ec.y + 0.55 * ry + 0.05);
            c = mix(c, u.palette[u32(u.spots.z)].rgb, ink(segment(uv, la, lb, 0.018), aa));
        }
        // Strokes keep the model eye's weight whatever size a gaze draws
        // it (face.rs shadows the part's ry).
        let w = 0.17 * ry;
        let r = vec2<f32>(rx, ry) * k.scale;
        var iris_c = ink_c;
        var pupil = 1.0;
        if u.iris.x >= 0.0 {
            iris_c = u.palette[u32(u.iris.x)].rgb;
            pupil = u.iris.y;
        }
        let happy = look == HAPPY || look == LAUGH || look == PANT;
        if sooted && (look == OPEN || look == BLEP || look == HALF || look == FED_UP) {
            c = soot_eye(c, uv, ec, r, look == HALF || look == FED_UP, aa);
        } else if (look == OPEN || look == BLEP) && u.style.x > 0.5 {
            c = chibi_eye(c, uv, ec, r, side, iris_c, ink_c, aa);
        } else if (look == OPEN || look == BLEP) && u.gaze.z > 0.5 {
            c = almond_eye(c, uv, ec, r, side, k, iris_c, ink_c, pupil, aa);
        } else if look == OPEN || look == BLEP {
            c = open_eye(c, uv, ec, r, side, k, iris_c, ink_c, pupil, aa);
        } else if look == HALF || look == FED_UP {
            // The lid comes down: to the middle of the eye for a wide open
            // one, further for a gaze's own (fed up, it stays).
            var half = k;
            if k.top.x >= 1.5 {
                half.top = HALF_LID;
            } else if look == HALF {
                half.top = k.top - vec3<f32>(BLINK_DROP, 0.0, 0.0);
            }
            half.shine = min(k.shine, 1);
            c = open_eye(c, uv, ec, r, side, half, iris_c, ink_c, pupil, aa);
        } else if look == SHUT || look == ASLEEP || (look == YAWN && lidded(g)) {
            // ‿ ; a lidded gaze yawns with its eyes shut so, not squeezed.
            let d = max(arc(uv, vec2<f32>(ec.x, ec.y + 0.5 * r.y), 0.75 * r.x, w), uv.y - (ec.y + 0.2 * r.y));
            c = mix(c, ink_c, ink(d, aa));
        } else if happy && lidded(g) {
            // A flat ^ along its own lid.
            c = mix(c, ink_c, ink(lidded_happy(uv, ec, r, side, k.top, w), aa));
        } else if happy && g == SLY {
            // A smug squint: a crescent of eye, the cheek pushed up under it.
            var squint = k;
            squint.top = vec3<f32>(0.25, 0.15, 0.0);
            squint.low = vec3<f32>(-0.5, 0.15, 0.45);
            squint.shine = 0;
            c = open_eye(c, uv, ec, r, side, squint, iris_c, ink_c, pupil, aa);
        } else if happy {
            let d = max(arc(uv, vec2<f32>(ec.x, ec.y - 0.4 * r.y), 0.75 * r.x, w), -(uv.y - (ec.y - 0.25 * r.y)));
            c = mix(c, ink_c, ink(d, aa));
        } else if look == DIZZY {
            c = dizzy_eye(c, uv, ec, r, side, face_ink, u.style.y, aa);
        } else if look == SQUASHED {
            c = mix(c, ink_c, ink(squashed_eye(uv, ec, r, side, w), aa));
        } else if look == POUT && lidded(g) {
            // Cross, a lidded gaze glares under its lid lowered further.
            var glare = k;
            glare.top = vec3<f32>(k.top.x - GLARE.y, k.top.y + GLARE.x, k.top.z);
            glare.shine = 0;
            c = open_eye(c, uv, ec, r, side, glare, iris_c, ink_c, pupil, aa);
        } else {
            // Pout and yawn: > < squeezed shut.
            let tip = vec2<f32>(ec.x - 0.45 * r.x * side, ec.y);
            let a = vec2<f32>(ec.x + 0.55 * r.x * side, ec.y + 0.5 * r.y);
            let b = vec2<f32>(ec.x + 0.55 * r.x * side, ec.y - 0.5 * r.y);
            let d = min(segment(uv, a, tip, w), segment(uv, b, tip, w));
            c = mix(c, ink_c, ink(d, aa));
            if g == INNOCENT && look == POUT {
                c = tear(c, uv, ec, r, side, aa);
            }
        }
    }
    if u.spots.w >= 0.0 {
        let mark = u.palette[u32(u.spots.w)].rgb;
        let g = u.fwd.w;
        // A seal too like the fur or skin under it (the gold one on her
        // gold fur) gets a thin edge round it, dark or light, so it shows
        // (Roger's twenty-eighth pass, item 3).
        let edge = seal_edge(mark, c);
        // Her seal, in either form, grows from its rest into the lotus.
        if edge.a > 0.0 {
            c = mix(c, edge.rgb, edge.a * seal_at(uv, aa, g, SEAL_EDGE).x);
        }
        // A deeper rim round a lighter inside (face.rs `seal_tones`), all
        // of it the mark's own deep colour once she casts.
        let m = seal_at(uv, aa, g, 0.0);
        c = mix(c, mark * 0.78, m.x);
        c = mix(c, mix(mix(mark, vec3<f32>(1.0), 0.28), mark * 0.9, g), m.z);
    }
    return c;
}

// How far out the edge round a seal reaches past it, face units.
const SEAL_EDGE: f32 = 0.014;
// How strongly the light of her eyes lies just round them as she casts.
const EYE_GLOW: f32 = 0.5;

// The edge a seal of colour `mark` needs over `under` (see the marks
// above): rgb its colour (the mark darkened, or lightened if it is dark),
// a how much (none once the two differ enough to tell apart).
fn seal_edge(mark: vec3<f32>, under: vec3<f32>) -> vec4<f32> {
    let need = 1.0 - ss(0.22, 0.4, length(mark - under));
    let lum = dot(mark, vec3<f32>(0.3, 0.59, 0.11));
    let rgb = select(mix(mark, vec3<f32>(1.0), 0.65), mark * 0.45, lum > 0.45);
    return vec4<f32>(rgb, need);
}

// A colour packed by mesh_gpu.rs `pack_rgb` (its 24 bits plus one), or
// `none` for 0.
fn unpack_rgb(packed: f32, none: vec3<f32>) -> vec3<f32> {
    let p = u32(packed + 0.5);
    if p == 0u {
        return none;
    }
    let v = p - 1u;
    return vec3<f32>(f32((v >> 16u) & 255u), f32((v >> 8u) & 255u), f32(v & 255u)) / 255.0;
}

// The coat's magic colour, 法術 (mesh.wgsl's u.style.w): the fox's burning
// tails. None (pet.wgsl): the red the glow always was.
fn magic() -> vec3<f32> {
    return unpack_rgb(u.style.w, vec3<f32>(1.0, 0.42, 0.36));
}

// What of magic colour `m` glows: itself, or a dark one lightened toward
// white (a dark colour cannot glow; it would read as a shadow): night's
// dark purple glows lilac.
fn magic_light(m: vec3<f32>) -> vec3<f32> {
    let lum = dot(m, vec3<f32>(0.3, 0.59, 0.11));
    return mix(m, vec3<f32>(1.0), clamp((0.5 - lum) * 1.6, 0.0, 0.6));
}

// Light the casting fox gives off, over the lit colour `lit`: the crest
// blazing with a halo, her eyes glowing (the irises lit up round dark
// pupils, a soft light round them), the seal lines shining; `hot`, the colour it glows (her light round her, 護體魔力:
// Roger's thirtieth pass, item 5).
fn spell_glow(q: vec3<f32>, r: vec3<f32>, lit: vec3<f32>, px: f32, hot: vec3<f32>) -> vec3<f32> {
    let g = u.fwd.w;
    let n = normalize(q / r);
    if g <= 0.0 || n.z < 0.15 || u.spots.w < 0.0 {
        return lit;
    }
    let uv = n.xy;
    let aa = px / r.y;
    let white = vec3<f32>(1.0);
    var c = lit;
    var iris_c = mix(hot, white, 0.35);
    var pupil = 0.55;
    if u.iris.x >= 0.0 {
        iris_c = u.palette[u32(u.iris.x)].rgb;
        pupil = u.iris.y;
    }
    // Her eyes glow, in either form (Roger's fortieth pass: 「改為眼睛發
    // 光」, in place of the rings round them): the iris lit up round its
    // dark pupil, and a thin near-white light just round the opening, no
    // wider (a ring or a disc of colour round the eyes looked bruised).
    let eye_c = mix(iris_c, white, 0.5);
    let glow_c = mix(iris_c, white, 0.8);
    // The eye as its gaze cuts it: a lid stays fur, unlit.
    let cut = gaze_cut(gaze());
    for (var k = 0; k < 2; k++) {
        let side = select(-1.0, 1.0, k == 1);
        let ec = vec2<f32>(u.eye.x * side, u.eye.y);
        let er = vec2<f32>(u.eye.z, u.eye.w) * cut.scale;
        let pc = vec2<f32>(ec.x + cut.glance * er.x, ec.y);
        let open = eye_open(uv, ec, er, side, cut);
        let ring = ink(open, aa) * (1.0 - ink(ell(uv, pc, er * pupil * cut.pupil), aa));
        let bloom = ink(open - 0.15 * er.x, aa * 6.0) * (1.0 - ink(open, aa));
        c = mix(c, glow_c, g * EYE_GLOW * bloom);
        c = mix(c, eye_c, g * 0.8 * ring);
    }
    let m = seal_at(uv, aa, g, 0.0);
    // Its crest on her forehead.
    let crest = vec2<f32>(0.0, u.eye.y + 1.1 * u.eye.x);
    let crest_r = vec2<f32>(0.55, 0.65) * u.eye.x;
    // A soft glow round the seal, not over it: the seal itself stays the
    // mark's deep colour (Roger's picture).
    c = mix(c, mix(hot, white, 0.4), g * 0.22 * m.y * (1.0 - m.x));
    // The crest blazing, a halo round it.
    let halo = ink(ell(uv, crest, crest_r), aa * 12.0);
    c = mix(c, mix(hot, white, 0.5), g * 0.2 * halo);
    return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}

// 奸詐's smirk, as face.rs `smirk`: flat on one side, curling up at the
// other corner. Its signed distance.
fn smirk(uv: vec2<f32>) -> f32 {
    let flat = segment(uv, vec2<f32>(-0.14, -0.19), vec2<f32>(0.0, -0.2), 0.022);
    let curl = max(max(arc(uv, vec2<f32>(0.0, -0.04), 0.16, 0.022), -uv.x), uv.y + 0.07);
    return min(flat, curl);
}

// A tongue from `a` down to `b`, `r` wide, as face.rs `tongue`.
fn tongue(c0: vec3<f32>, uv: vec2<f32>, a: vec2<f32>, b: vec2<f32>, r: f32, aa: f32) -> vec3<f32> {
    let t = segment(uv, a, b, r);
    let c = mix(c0, vec3<f32>(1.0, 0.52, 0.56), ink(t, aa));
    let groove = max(segment(uv, vec2<f32>(a.x, a.y - 0.02), vec2<f32>(b.x, b.y + 0.6 * r), 0.012), t);
    return mix(c, vec3<f32>(0.86, 0.36, 0.42), ink(groove, aa));
}

// A dazed mouth, as face.rs `wobble`: a short wavy line, its waves
// running along it with `spin`. Its signed distance.
fn wobble(uv: vec2<f32>, spin: f32) -> f32 {
    let k = 28.0;
    let amp = 0.03;
    let y = -0.22 + amp * sin(k * uv.x + spin);
    let slope = amp * k * cos(k * uv.x + spin);
    return max(abs(uv.y - y) / sqrt(1.0 + slope * slope) - 0.022, abs(uv.x) - 0.17);
}

// Pressed flat, as face.rs `grimace`: the mouth open wide and low, its
// corners pulled down, the tip of the tongue in it.
fn grimace(c0: vec3<f32>, uv: vec2<f32>, aa: f32) -> vec3<f32> {
    let x = uv.x / 0.21;
    let q = vec2<f32>(uv.x, uv.y + 0.25 + 0.05 * x * x);
    let m = ell(q, vec2<f32>(0.0), vec2<f32>(0.21, 0.075));
    let c = mix(c0, vec3<f32>(0.55, 0.18, 0.22), ink(m, aa));
    let t = max(ell(q, vec2<f32>(0.0, -0.075), vec2<f32>(0.09, 0.05)), m);
    return mix(c, vec3<f32>(1.0, 0.52, 0.56), ink(t, aa));
}

// Her human form's mouth at rest, as face.rs `chibi_smile`: a wide, shallow closed
// smile, a blush of pink lip under it, no line up to the nose.
fn chibi_smile(c0: vec3<f32>, uv: vec2<f32>, ink_c: vec3<f32>, aa: f32) -> vec3<f32> {
    if u.gaze.z > 0.5 {
        // Her one-to-one human form's: the ends turned up.
        let lip = ell(uv, vec2<f32>(0.0, -0.3), vec2<f32>(0.2, 0.07));
        let c = mix(c0, vec3<f32>(0.94, 0.5, 0.52), 0.4 * ink(lip, aa * 4.0));
        let line = max(max(arc(uv, vec2<f32>(0.0, 0.12), 0.38, 0.022), abs(uv.x) - 0.25), uv.y);
        return mix(c, mix(ink_c, vec3<f32>(0.75, 0.35, 0.35), 0.45), ink(line, aa));
    }
    // A short small line (Roger's reference, the thirty-fourth pass).
    let lip = ell(uv, vec2<f32>(0.0, -0.3), vec2<f32>(0.2, 0.12));
    let c = mix(c0, vec3<f32>(0.96, 0.62, 0.62), 0.25 * ink(lip, aa * 6.0));
    let line = max(max(arc(uv, vec2<f32>(0.0, 1.0), 1.14, 0.045), uv.y - 0.1), abs(uv.x) - 0.22);
    return mix(c, mix(ink_c, vec3<f32>(0.75, 0.35, 0.35), 0.4), ink(line, aa));
}

fn paint_mouth(q: vec3<f32>, r: vec3<f32>, base: vec3<f32>, px: f32) -> vec3<f32> {
    let n = normalize(q / r);
    if n.z < 0.3 {
        return base;
    }
    let uv = n.xy;
    let ink_c = select(u.palette[u32(u.face.w)].rgb, SOOT_INK, u.right.w > SOOT_EYES);
    let aa = px / r.y;
    let look = i32(u.face.z);
    var c = base;
    if look == LAUGH {
        let m = max(length(vec2<f32>(uv.x, (uv.y + 0.18) / 0.85)) - 0.30, uv.y + 0.18);
        c = mix(c, vec3<f32>(0.55, 0.18, 0.22), ink(m, aa));
        let t = max(length(uv - vec2<f32>(0.0, -0.48)) - 0.16, m);
        c = mix(c, vec3<f32>(1.0, 0.52, 0.56), ink(t, aa));
    } else if look == YAWN {
        let m = length(vec2<f32>(uv.x / 0.7, uv.y + 0.3)) - 0.3;
        c = mix(c, vec3<f32>(0.50, 0.16, 0.20), ink(m, aa));
        let t = max(length(uv - vec2<f32>(0.0, -0.58)) - 0.15, m);
        c = mix(c, vec3<f32>(1.0, 0.52, 0.56), ink(t, aa));
    } else if look == FED_UP {
        let d = max(abs(uv.y + 0.22) - 0.022, abs(uv.x) - 0.13);
        c = mix(c, ink_c, ink(d, aa));
    } else if look == POUT {
        let d = max(arc(uv, vec2<f32>(0.0, -0.32), 0.10, 0.022), -(uv.y + 0.30));
        c = mix(c, ink_c, ink(d, aa));
    } else if look == PANT {
        let m = max(length(vec2<f32>(uv.x / 1.1, (uv.y + 0.22) / 0.8)) - 0.26, uv.y + 0.12);
        c = mix(c, vec3<f32>(0.55, 0.18, 0.22), ink(m, aa));
        c = tongue(c, uv, vec2<f32>(0.0, -0.28), vec2<f32>(0.0, -0.64), 0.17, aa);
    } else if look == DIZZY {
        c = mix(c, ink_c, ink(wobble(uv, u.style.y), aa));
    } else if look == SQUASHED {
        c = grimace(c, uv, aa);
    } else if u.style.x > 0.5 && look != BLEP {
        return chibi_smile(c, uv, ink_c, aa);
    } else if u.gaze.x == f32(JADED) && (look == OPEN || look == HALF || look == SHUT) {
        // 厭世 at rest: a flat line (as fed up).
        let d = max(abs(uv.y + 0.22) - 0.022, abs(uv.x) - 0.13);
        c = mix(c, ink_c, ink(d, aa));
    } else if u.gaze.x == f32(SLY) && (look == OPEN || look == HALF || look == SHUT || look == HAPPY) {
        c = mix(c, ink_c, ink(smirk(uv), aa));
    } else if u.gaze.z > 0.5 && look != BLEP && look != ASLEEP {
        // Wide, its corners curling up (face.rs `wide_omega`).
        for (var k = 0; k < 2; k++) {
            let s = select(-1.0, 1.0, k == 1);
            let q = (uv - vec2<f32>(0.33 * s, -0.12)) / vec2<f32>(0.33, 0.24);
            let d = max(abs(length(q) - 1.0) * 0.27 - 0.032, uv.y + 0.12);
            c = mix(c, ink_c, ink(d, aa));
        }
    } else {
        for (var k = 0; k < 2; k++) {
            let s = select(-1.0, 1.0, k == 1);
            let d = max(arc(uv, vec2<f32>(0.15 * s, -0.10), 0.15, 0.022), uv.y + 0.10);
            c = mix(c, ink_c, ink(d, aa));
        }
        if look == BLEP {
            c = tongue(c, uv, vec2<f32>(0.0, -0.2), vec2<f32>(0.0, -0.44), 0.13, aa);
        }
    }
    let ridge = max(abs(uv.x) - 0.022, max(uv.y + 0.10, -uv.y - 0.02));
    return mix(c, ink_c, ink(ridge, aa));
}

// ---- soot ----------------------------------------------------------------------------

// Singed (u.right.w, 0 … 1, `PoseParams::soot`; Roger's forty-second pass,
// item 3): soot over its colours where it faces you, in blotches that stay
// put on its fur (`at`: where on the pet, at rest or in its own space),
// over the whole front of its face (`face`, 0 … 1); `facing` how far the
// surface turns to you (−1 … 1). Shaking it off, the thinnest goes first
// and the face last. Its eyes and strokes are drawn white on it
// (`paint_eyes`, `paint_mouth`) while it is thicker than SOOT_EYES.
const SOOT: vec3<f32> = vec3<f32>(0.2, 0.185, 0.19);
const SOOT_INK: vec3<f32> = vec3<f32>(0.96, 0.95, 0.93);
const SOOT_EYES: f32 = 0.3;

fn sooty(c: vec3<f32>, at: vec3<f32>, facing: f32, face: f32) -> vec3<f32> {
    let s = u.right.w;
    if s <= 0.0 {
        return c;
    }
    let blot = 0.65 * vnoise(at * 7.0) + 0.35 * vnoise(at * 19.0 + vec3<f32>(3.1));
    // The front of its face, ragged at the edge; smudges on the fur
    // facing you, more the more it faces you.
    let on_face = ss(0.38, 0.62, face + 0.3 * (blot - 0.5));
    let on_fur = ss(0.5, 0.68, 0.55 * facing + 0.6 * blot);
    // Going as it shakes: thinning, the faintest smudges first.
    let left = clamp01(1.6 * s - 0.6 * (1.0 - blot));
    let k = max(0.97 * on_face, 0.8 * on_fur) * left;
    let grime = SOOT * (0.8 + 0.45 * blot);
    return mix(c, grime, k);
}

// An eye in the soot: a white oval with a dot of a pupil, as a singed
// cartoon's; half shut (`half`), the lid across its top.
fn soot_eye(c0: vec3<f32>, uv: vec2<f32>, ec: vec2<f32>, r: vec2<f32>, half: bool, aa: f32) -> vec3<f32> {
    let rr = vec2<f32>(0.95 * r.x, 1.05 * r.y);
    let mean = 0.5 * (rr.x + rr.y);
    var d = ell(uv, ec, rr) * mean;
    if half {
        d = max(d, uv.y - (ec.y + 0.1 * rr.y));
    }
    var c = mix(c0, SOOT_INK, ink(d, aa));
    let pc = vec2<f32>(ec.x, ec.y - 0.12 * rr.y);
    let dp = max(length(uv - pc) - 0.3 * mean, d);
    return mix(c, SOOT, ink(dp, aa));
}

// ---- fur noise -----------------------------------------------------------------------

fn hash3(p: vec3<f32>) -> f32 {
    let q = fract(p * 0.31830988618 + vec3<f32>(0.1, 0.2, 0.3)) * 17.0;
    return fract(q.x * q.y * q.z * (q.x + q.y + q.z));
}

fn vnoise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let w = f * f * (vec3<f32>(3.0) - f * 2.0);
    let a = mix(hash3(i), hash3(i + vec3<f32>(1.0, 0.0, 0.0)), w.x);
    let b = mix(hash3(i + vec3<f32>(0.0, 1.0, 0.0)), hash3(i + vec3<f32>(1.0, 1.0, 0.0)), w.x);
    let c = mix(hash3(i + vec3<f32>(0.0, 0.0, 1.0)), hash3(i + vec3<f32>(1.0, 0.0, 1.0)), w.x);
    let e = mix(hash3(i + vec3<f32>(0.0, 1.0, 1.0)), hash3(i + vec3<f32>(1.0, 1.0, 1.0)), w.x);
    return mix(mix(a, b, w.y), mix(c, e, w.y), w.z);
}
