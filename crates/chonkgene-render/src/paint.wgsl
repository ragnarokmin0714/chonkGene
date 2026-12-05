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

// Where the fox's forehead mark stands, and her crest when casting.
const CREST_AT: vec2<f32> = vec2<f32>(0.0, 0.45);

// A leaf from `a` to `b`, `w` wide at its middle, pointed at both ends, as
// face.rs `leaf`.
fn leaf(uv: vec2<f32>, a: vec2<f32>, b: vec2<f32>, w: f32) -> f32 {
    let pa = uv - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    // (Past its ends sin(π h) comes out a hair under 0, and pow of that is
    // NaN: on some GPUs the whole half plane past a leaf's tip took its
    // colour.)
    let r = w * pow(max(sin(3.14159265 * h), 0.0), 0.7) + 0.003;
    return length(pa - ba * h) - r;
}

// The fox's marks at rest, as face.rs `fox_marks`: three leaves fanned up
// on the forehead, two long strokes back along each cheek. x: coverage
// (of the marks grown by `grow`, for an edge round them; so the others);
// y: how far out toward the ears (the strokes pale toward their ends).
fn fox_marks(uv: vec2<f32>, aa: f32, grow: f32) -> vec2<f32> {
    var d = leaf(uv, vec2<f32>(0.0, 0.45), vec2<f32>(0.0, 0.71), 0.05);
    for (var k = 0; k < 2; k++) {
        let side = select(-1.0, 1.0, k == 1);
        d = min(d, leaf(uv, vec2<f32>(0.03 * side, 0.44), vec2<f32>(0.15 * side, 0.62), 0.038));
        d = min(d, tapered(uv, vec2<f32>(0.5 * side, -0.2), vec2<f32>(0.88 * side, -0.1), 0.04, 0.005));
        d = min(d, tapered(uv, vec2<f32>(0.52 * side, -0.31), vec2<f32>(0.86 * side, -0.25), 0.034, 0.005));
    }
    return vec2<f32>(ink(d - grow, aa), ss(0.55, 0.86, abs(uv.x)));
}

// The seal in the fox's human form, as face.rs `seal_marks` at rest,
// placed from the eyes (`eye`: their middle x, y and radii): three leaves
// between the upper halves of her eyes, three fine strokes fanned on each
// cheek. Casting (`g`, 0 … 1; Roger's 拆解圖2 faces), it grows from that
// into the lotus crest: the middle leaf a tall flame drop with a hollow in
// it, a wing curling up out of its foot either side; the cheek strokes
// longer and bolder; a flick of eyeliner at each eye's outer corner, all
// in the mark's colour (no rings round the eyes: the beast's seal has
// them, hers does not). x: coverage; y: a soft halo round them.
fn seal_marks(uv: vec2<f32>, aa: f32, eye: vec4<f32>, g: f32, grow: f32) -> vec2<f32> {
    let ex = eye.x;
    let ey = eye.y;
    let rx = eye.z;
    let ry = eye.w;
    // At rest, Roger's reference (2026-12-03, the thirty-fourth pass): a
    // thin outlined V between her brows, a pale leaf over the inner end of
    // each brow, a small pale crescent under each eye toward the cheek, as
    // face.rs `seal_marks`. Casting (`g`), the lotus grows out of the V,
    // its wings and the cheek strokes after it.
    let vt = vec2<f32>(0.0, ey + 0.8 * ry);
    let vfill = min(
        tapered(uv, vt, vec2<f32>(-0.095, ey + 1.42 * ry), 0.026, 0.012),
        tapered(uv, vt, vec2<f32>(0.095, ey + 1.42 * ry), 0.026, 0.012),
    );
    var d = abs(vfill + 0.005) - 0.0055;
    let rise = ss(0.0, 0.6, g);
    let foot = vt.y;
    let top = foot + (0.85 + 0.45 * rise) * ry;
    let lotus = leaf(uv, vec2<f32>(0.0, foot), vec2<f32>(0.0, mix(foot, top, rise)), (0.045 + 0.02 * rise) * rise + 0.0005);
    d = min(d, max(lotus, -(length(uv - vec2<f32>(0.0, foot + 0.6 * (top - foot))) - 0.02 * ss(0.3, 0.7, g))));
    var pale = 1e9;
    let wing = ss(0.25, 0.8, g);
    for (var k = 0; k < 2; k++) {
        let side = select(-1.0, 1.0, k == 1);
        pale = min(pale, leaf(
            uv,
            vec2<f32>((ex - 0.05 * rx) * side, ey + 1.1 * ry),
            vec2<f32>((ex - 1.0 * rx) * side, ey + 1.4 * ry),
            0.045,
        ));
        let cc = vec2<f32>((ex + 0.2 * rx) * side, ey - 1.3 * ry);
        pale = min(pale, max(length(uv - cc) - 0.075, -(length(uv - cc - vec2<f32>(0.0, 0.03)) - 0.072)));
        d = min(d, leaf(uv, vec2<f32>(0.02 * side, foot), mix(vec2<f32>(0.02 * side, foot), vec2<f32>(0.12 * side, foot + 0.5 * ry), rise), 0.032 * rise + 0.0005));
        let w0 = vec2<f32>(0.03 * side, foot + 0.03);
        let w1 = vec2<f32>(0.2 * side, foot + 0.45 * ry);
        let w2 = vec2<f32>(0.15 * side, foot + 0.85 * ry);
        d = min(d, leaf(uv, w0, mix(w0, w1, wing), 0.035 * wing + 0.001));
        d = min(d, tapered(uv, w1, mix(w1, w2, ss(0.5, 0.9, g)), 0.02 * wing, 0.003));
        let strokes = ss(0.15, 0.6, g);
        for (var i = 0; i < 3; i++) {
            let ab = whisker(ex, ey, rx, ry, f32(i), side);
            let a = ab.xy;
            let b = a + (ab.zw - a) * (1.0 + 0.35 * g) * strokes;
            d = min(d, tapered(uv, a, b, (0.02 + 0.012 * g) * strokes + 0.0005, 0.004 * strokes + 0.0003));
        }
        let f0 = vec2<f32>((ex + 0.9 * rx) * side, ey + 0.35 * ry);
        let f1 = vec2<f32>((ex + (0.9 + 0.5 * ss(0.3, 1.0, g)) * rx) * side, ey + 0.75 * ry);
        d = min(d, tapered(uv, f0, f1, 0.016 * ss(0.2, 0.5, g), 0.002));
    }
    let main = max(ink(d - grow, aa), 0.75 * ink(pale - grow, aa));
    return vec2<f32>(main, ink(min(d, pale) - 0.04, aa * 6.0));
}

// Her cheek stroke `i` (0 the top) on side `side`, cast (the CPU's face
// draws her at rest only): inner end in xy, outer end in zw.
fn whisker(ex: f32, ey: f32, rx: f32, ry: f32, i: f32, side: f32) -> vec4<f32> {
    let a = vec2<f32>(ex * side, ey - (1.2 + 0.3 * i) * ry);
    let b = vec2<f32>((ex + rx) * side, ey - (1.08 + 0.4 * i) * ry);
    return vec4<f32>(a, b);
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
    let ir = vec2<f32>(0.64 * rx, 0.86 * ry);
    let di = max(ell(uv, ic, ir), open);
    let t = ss(-ir.y, ir.y, uv.y - ic.y);
    let glow = 1.0 - ss(0.0, 0.8, length((uv - ic) / ir));
    let shade = mix(mix(mix(iris, white, 0.4), iris * 0.45, t), mix(iris, white, 0.55), 0.45 * glow);
    c = mix(c, shade, ink(di, aa));
    let rim = max(abs(ell(uv, ic, ir)) * ir.x - 0.012, open);
    c = mix(c, iris * 0.35, ink(rim, aa));
    c = mix(c, mix(iris * 0.18, ink_c, 0.5), ink(max(ell(uv, ic, vec2<f32>(0.36 * rx, 0.46 * ry)), open), aa));
    let top = ss(ec.y - 0.35 * ry, ec.y + 0.7 * ry, uv.y);
    let lash = max(abs(open) * rx - (0.004 + 0.03 * top), ec.y - 0.2 * ry - uv.y);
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

fn paint_eyes(q: vec3<f32>, r: vec3<f32>, base: vec3<f32>, px: f32) -> vec3<f32> {
    let n = normalize(q / r);
    if n.z < 0.15 {
        return base;
    }
    let uv = n.xy;
    let ry_part = r.y;
    let aa = px / ry_part;
    let ink_c = u.palette[u32(u.face.w)].rgb;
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
        let db = ell(uv, vec2<f32>(u.blush.x * side, u.blush.y), u.blush.zw);
        c = mix(c, u.palette[u32(u.spots.y)].rgb, 0.55 * ink(db, aa * 8.0));
        // Rosy from a squeeze of its cheeks (u.style.z, mesh.wgsl only):
        // the blush deeper and wider, pink (never a sore red).
        let rosy = u.style.z;
        if rosy > 0.0 {
            let dr = ell(uv, vec2<f32>(u.blush.x * side, u.blush.y), u.blush.zw * (1.0 + 0.45 * rosy));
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
        if u.spots.z >= 0.0 {
            // Eyeliner: a flick out of the outer corner, under the eye
            // (face.rs `liner`).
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
        if (look == OPEN || look == BLEP) && u.style.x > 0.5 {
            c = chibi_eye(c, uv, ec, r, side, iris_c, ink_c, aa);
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
        if u.style.y > 0.5 {
            // Her human form: her seal grows from its rest into the lotus.
            if edge.a > 0.0 {
                c = mix(c, edge.rgb, edge.a * seal_marks(uv, aa, u.eye, g, SEAL_EDGE).x);
            }
            c = mix(c, mix(mark, mark * 0.85, g), seal_marks(uv, aa, u.eye, g, 0.0).x);
        } else {
            // Casting, the rest marks give way to the seal (咒印) as it
            // grows.
            let rest = 1.0 - ss(0.2, 0.7, g);
            let spell = min(2.0 * g, 1.0);
            if edge.a > 0.0 {
                var e = fox_marks(uv, aa, SEAL_EDGE).x * rest;
                if g > 0.0 {
                    e = max(e, spell_marks(uv, aa, g, SEAL_EDGE).x * spell);
                }
                c = mix(c, edge.rgb, edge.a * e);
            }
            let m0 = fox_marks(uv, aa, 0.0);
            c = mix(c, mix(mark, white, 0.35 * m0.y), m0.x * rest);
            if g > 0.0 {
                let m = spell_marks(uv, aa, g, 0.0);
                c = mix(c, mark * 0.85, m.x * spell);
            }
        }
    }
    return c;
}

// How far out the edge round a seal reaches past it, face units.
const SEAL_EDGE: f32 = 0.014;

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

// The fox casting (u.fwd.w, 0 … 1; mesh.wgsl only): her seal (咒印, after
// Roger's 紅髮版配件 picture): on the forehead a crest drawing itself up from
// its foot, a tall flame drop with a round hollow in it and a curling flame
// wing either side (a trident, a lotus seen from the front); a leaf at each
// brow; three stacked stripes along each cheek, drawn out toward the ears;
// a ring round each eye.
// x: how much of `uv` they cover; y: a soft halo round them.
fn spell_marks(uv: vec2<f32>, aa: f32, g: f32, grow: f32) -> vec2<f32> {
    let rise = ss(0.0, 0.6, g);
    let top = CREST_AT + vec2<f32>(0.0, 0.36 * rise);
    var d = tapered(uv, CREST_AT, top, 0.065 * rise, 0.004);
    // The hollow in the drop, cut out once it has risen past it.
    d = max(d, -(length(uv - vec2<f32>(0.0, 0.53)) - 0.026 * ss(0.3, 0.7, g)));
    let wing = ss(0.25, 0.8, g);
    for (var k = 0; k < 2; k++) {
        let side = select(-1.0, 1.0, k == 1);
        // A wing: up and out from the crest's foot, curling back in at its
        // tip (two leaves meeting at an elbow).
        let w0 = vec2<f32>(0.035 * side, 0.43);
        let w1 = vec2<f32>(0.17 * side, 0.57);
        let w2 = vec2<f32>(0.12 * side, 0.72);
        d = min(d, leaf(uv, w0, mix(w0, w1, wing), 0.04 * wing + 0.001));
        d = min(d, tapered(uv, w1, mix(w1, w2, ss(0.5, 0.9, g)), 0.022 * wing, 0.003));
        // The brow leaves.
        let bl = ss(0.45, 1.0, g);
        let b0 = vec2<f32>(0.2 * side, 0.33);
        d = min(d, leaf(uv, b0, mix(b0, vec2<f32>(0.4 * side, 0.4), bl), 0.045 * bl + 0.001));
        for (var i = 0; i < 3; i++) {
            let fi = f32(i);
            let a = vec2<f32>((0.5 + 0.01 * fi) * side, -0.16 - 0.085 * fi);
            let b = vec2<f32>((0.93 - 0.05 * fi) * side, -0.04 - 0.07 * fi);
            d = min(d, tapered(uv, a, mix(a, b, g), 0.036, 0.006));
        }
        // A ring round the eye (the picture's full eyeliner).
        let ec = vec2<f32>(u.eye.x * side, u.eye.y);
        let ring = length((uv - ec) / vec2<f32>(u.eye.z * 1.22, u.eye.w * 1.18)) - 1.0;
        d = min(d, abs(ring) * u.eye.z - 0.01 * ss(0.5, 1.0, g));
    }
    return vec2<f32>(ink(d - grow, aa), ink(d - 0.04, aa * 6.0));
}

// Light the casting fox gives off, over the lit colour `lit`: the forehead
// flame blazing with a halo, the irises lit up round dark pupils, the seal
// lines shining; `hot`, the colour it glows (her light round her, 護體魔力:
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
    let mark = u.palette[u32(u.spots.w)].rgb;
    var c = lit;
    var eye_c = mix(hot, white, 0.35);
    var pupil = 0.55;
    // Her human form's eyes stay their own deep colour, only a little lit
    // (Roger's 施法狀態 pictures); the beast's light right up.
    let human = u.style.y > 0.5;
    if u.iris.x >= 0.0 {
        eye_c = mix(u.palette[u32(u.iris.x)].rgb, white, select(0.45, 0.12, human));
        pupil = u.iris.y;
    }
    let eye_w = select(0.75, 0.3, human);
    // The eye as its gaze cuts it: a lid stays fur, unlit.
    let cut = gaze_cut(gaze());
    for (var k = 0; k < 2; k++) {
        let side = select(-1.0, 1.0, k == 1);
        let ec = vec2<f32>(u.eye.x * side, u.eye.y);
        let er = vec2<f32>(u.eye.z, u.eye.w) * cut.scale;
        let pc = vec2<f32>(ec.x + cut.glance * er.x, ec.y);
        let ring = ink(eye_open(uv, ec, er, side, cut), aa) * (1.0 - ink(ell(uv, pc, er * pupil * cut.pupil), aa));
        let halo = ink(ell(uv, ec, er * vec2<f32>(1.6, 1.5)), aa * 10.0);
        c = mix(c, eye_c, g * (0.2 * halo + eye_w * ring));
    }
    var m = spell_marks(uv, aa, g, 0.0);
    var crest = CREST_AT + vec2<f32>(0.0, 0.16);
    var crest_r = vec2<f32>(0.24, 0.3);
    if u.style.y > 0.5 {
        // Her human form's seal, and its crest between her eyes.
        m = seal_marks(uv, aa, u.eye, g, 0.0);
        crest = vec2<f32>(0.0, u.eye.y + 1.0 * u.eye.w);
        crest_r = vec2<f32>(0.18, 0.22);
    }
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

// Her human form's mouth at rest, as face.rs `chibi_smile`: a wide, shallow closed
// smile, a blush of pink lip under it, no line up to the nose.
fn chibi_smile(c0: vec3<f32>, uv: vec2<f32>, ink_c: vec3<f32>, aa: f32) -> vec3<f32> {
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
    let ink_c = u.palette[u32(u.face.w)].rgb;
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
    } else if u.style.x > 0.5 && look != BLEP {
        return chibi_smile(c, uv, ink_c, aa);
    } else if u.gaze.x == f32(JADED) && (look == OPEN || look == HALF || look == SHUT) {
        // 厭世 at rest: a flat line (as fed up).
        let d = max(abs(uv.y + 0.22) - 0.022, abs(uv.x) - 0.13);
        c = mix(c, ink_c, ink(d, aa));
    } else if u.gaze.x == f32(SLY) && (look == OPEN || look == HALF || look == SHUT || look == HAPPY) {
        c = mix(c, ink_c, ink(smirk(uv), aa));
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
