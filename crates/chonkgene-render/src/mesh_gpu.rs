//! Draws a baked mesh (mesh.rs) posed by a skeleton (skin.rs) in one raster
//! pass with 4× multisampling, its shadow first, and reads the picture back
//! into a pixmap as gpu.rs does.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use chonkgene_rig::Scene;
use chonkgene_rig::math::V3;
use tiny_skia::Pixmap;

use crate::gpu::{Ask, Frame, Gpu, MAP_FAILED, MAPPED, MAPPING, Vec4, Wait, uniforms, v4};
use crate::mesh::{Mesh, Vertex};
use crate::raymarch::Camera;
use crate::skin::{Affine, ROOT_PIVOT};

const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
/// Bones the shader holds (mesh.wgsl).
pub const MAX_BONES: usize = 64;
/// A frame's GPU time before it has been measured, at the canvas size of
/// a pet at 100% (Roger's UHD 770 took 0.9 ms for the Shiba and 2.8 ms for
/// the fox; err high), scaled by area.
const GUESS: f32 = 0.004;
const GUESS_PIXELS: f32 = 261.0 * 192.0;

/// The fur's grain (mesh.wgsl `fs_pet`), read from a texture rather than
/// worked out a fragment at a time. Roger's fortieth pass, item 1: its
/// four value noises (32 hashes a fragment) were a third of a frame on
/// his UHD 770. Red, green and blue are three value noises on a lattice
/// `FUR_TILE` across, which bend the normal; alpha one on a lattice
/// `FUR_TILE_FINE` across, 1.7 times finer, which shades the albedo. Each
/// tiles, so the texture repeats over the pet; `FUR_TEXELS` texels each
/// way (4 a lattice cell), filtered between them.
const FUR_TILE: u32 = 16;
const FUR_TILE_FINE: u32 = 27;
const FUR_TEXELS: u32 = 64;

/// The grain texture's texels, RGBA8 (see [`FUR_TILE`]).
fn fur_texels() -> Vec<u8> {
    // A lattice point's value, 0 … 1, by an integer hash.
    fn hash(p: [u32; 3], seed: u32) -> f32 {
        let mut h = p[0].wrapping_mul(0x8DA6_B343)
            ^ p[1].wrapping_mul(0xD816_3841)
            ^ p[2].wrapping_mul(0xCB1A_B31F)
            ^ seed.wrapping_mul(0x1656_67B1);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
        h = h.wrapping_mul(0x297A_2D39);
        h ^= h >> 15;
        (h >> 8) as f32 / (1u32 << 24) as f32
    }
    // Value noise at `q` (lattice units) repeating every `period`: the
    // eight corners round it eased between (as paint.wgsl `vnoise`).
    fn noise(q: [f32; 3], period: u32, seed: u32) -> f32 {
        let i = q.map(f32::floor);
        let w = [0, 1, 2].map(|a| {
            let t = q[a] - i[a];
            t * t * (3.0 - 2.0 * t)
        });
        let corner = |d: [u32; 3]| {
            let p = [0, 1, 2]
                .map(|a| (i[a] as i64 + i64::from(d[a])).rem_euclid(i64::from(period)) as u32);
            hash(p, seed)
        };
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let edge = |y, z| lerp(corner([0, y, z]), corner([1, y, z]), w[0]);
        let face = |z| lerp(edge(0, z), edge(1, z), w[1]);
        lerp(face(0), face(1), w[2])
    }
    let n = FUR_TEXELS as usize;
    let mut out = Vec::with_capacity(n * n * n * 4);
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                // The texel's centre, as a share of the tile.
                let at = [x, y, z].map(|c| (c as f32 + 0.5) / n as f32);
                let q = at.map(|c| c * FUR_TILE as f32);
                let fine = at.map(|c| c * FUR_TILE_FINE as f32);
                let v = [
                    noise(q, FUR_TILE, 1),
                    noise(q, FUR_TILE, 2),
                    noise(q, FUR_TILE, 3),
                    noise(fine, FUR_TILE_FINE, 4),
                ];
                out.extend(v.map(|c| (c * 255.0).round() as u8));
            }
        }
    }
    out
}

/// The grain texture on `device`, and a sampler that repeats it and
/// filters between its texels (made once a GPU: [`Gpu::fur_grain`]).
pub(crate) fn fur_grain(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> (wgpu::TextureView, wgpu::Sampler) {
    let size = wgpu::Extent3d {
        width: FUR_TEXELS,
        height: FUR_TEXELS,
        depth_or_array_layers: FUR_TEXELS,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("fur grain"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &fur_texels(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * FUR_TEXELS),
            rows_per_image: Some(FUR_TEXELS),
        },
        size,
    );
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("fur grain"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    (texture.create_view(&Default::default()), sampler)
}

/// What a canvas's pipelines depend on (see [`Draw`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PipeKey {
    samples: u32,
    fur_noise: bool,
    shade: bool,
    once: bool,
}

impl PipeKey {
    pub(crate) fn of(how: Draw) -> Self {
        let samples = how.samples.max(1);
        Self {
            samples,
            fur_noise: how.fur_noise,
            shade: how.shade,
            // The flat colour is timed the GPU's own way (what covering
            // the samples costs).
            once: how.once && samples > 1 && how.shade,
        }
    }
}

/// The pipelines a mesh canvas draws with, made once a GPU for each
/// [`PipeKey`] and shared by every pet drawn so ([`Gpu::mesh_pipes`]).
/// Roger's forty-third pass: each pet compiled the same shaders again,
/// 15–35 MB of memory a pet here (742 MB with 18 on his Windows) and the
/// main loop held up while it did.
pub(crate) struct Pipes {
    layout: wgpu::BindGroupLayout,
    /// The pet shaded: at every sample, or (shading once a pixel) at one,
    /// into the colour and the plain colour.
    pet: wgpu::RenderPipeline,
    /// The same, its back faces culled: for the closed part of the mesh.
    pet_culled: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    /// Shading once a pixel ([`Draw::once`]): its other two passes.
    once: Option<OncePipes>,
}

/// Shading once a pixel: the four-sample pass (where the pet lands, its
/// plain colour) and the pass putting it together (compose.wgsl).
struct OncePipes {
    cover: wgpu::RenderPipeline,
    cover_culled: wgpu::RenderPipeline,
    compose: wgpu::RenderPipeline,
    compose_layout: wgpu::BindGroupLayout,
}

/// Compile the [`Pipes`] for `key` on `device`.
pub(crate) fn pipes(device: &wgpu::Device, key: PipeKey) -> Pipes {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("mesh"),
        source: wgpu::ShaderSource::Wgsl(
            concat!(include_str!("mesh.wgsl"), include_str!("paint.wgsl")).into(),
        ),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
        4 => Float32x4, 5 => Uint32x4, 6 => Float32x4,
    ];
    let buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &attributes,
    })];
    let fur = [
        ("FUR_NOISE", if key.fur_noise { 1.0 } else { 0.0 }),
        ("FUR_TILE", f64::from(FUR_TILE)),
    ];
    let target = |blend| {
        Some(wgpu::ColorTargetState {
            format: COLOR,
            blend,
            write_mask: wgpu::ColorWrites::ALL,
        })
    };
    let blended = target(Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING));
    let pipeline = |p: Pipe| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(p.fs),
            layout: Some(p.layout),
            vertex: wgpu::VertexState {
                module: p.module,
                entry_point: Some(p.vs),
                compilation_options: Default::default(),
                buffers: p.buffers,
            },
            fragment: Some(wgpu::FragmentState {
                module: p.module,
                entry_point: Some(p.fs),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: if std::ptr::eq(p.module, &shader) {
                        &fur
                    } else {
                        &[]
                    },
                    ..Default::default()
                },
                targets: p.targets,
            }),
            primitive: wgpu::PrimitiveState {
                topology: if p.strip {
                    wgpu::PrimitiveTopology::TriangleStrip
                } else {
                    wgpu::PrimitiveTopology::TriangleList
                },
                cull_mode: p.cull,
                ..Default::default()
            },
            depth_stencil: p.depth.map(|write| wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(write),
                depth_compare: Some(if write {
                    wgpu::CompareFunction::Less
                } else {
                    wgpu::CompareFunction::Always
                }),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: p.samples,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        })
    };
    let mesh = |vs, fs, targets, samples, cull| {
        pipeline(Pipe {
            module: &shader,
            layout: &pipeline_layout,
            vs,
            fs,
            buffers: &buffers,
            strip: false,
            targets,
            depth: Some(true),
            cull,
            samples,
        })
    };
    let back = Some(wgpu::Face::Back);
    if !key.once {
        let fs = if key.shade { "fs_pet" } else { "fs_flat" };
        let one = [target(None)];
        return Pipes {
            pet: mesh("vs_pet", fs, &one, key.samples, None),
            pet_culled: mesh("vs_pet", fs, &one, key.samples, back),
            shadow: pipeline(Pipe {
                module: &shader,
                layout: &pipeline_layout,
                vs: "vs_shadow",
                fs: "fs_shadow",
                buffers: &[],
                strip: true,
                targets: &[blended],
                depth: Some(false),
                cull: None,
                samples: key.samples,
            }),
            layout,
            once: None,
        };
    }
    // Shading once a pixel: the four samples find where the pet is (its
    // plain colour); the pet is shaded at one, into its colour and its
    // plain colour; the shadow and the pet put together over it, at one.
    let two = [target(None), target(None)];
    let plain = [target(None)];
    let compose_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("compose"),
        source: wgpu::ShaderSource::Wgsl(include_str!("compose.wgsl").into()),
    });
    let texture = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let compose_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("compose"),
        entries: &[texture(0), texture(1), texture(2)],
    });
    let compose_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("compose"),
        bind_group_layouts: &[Some(&compose_layout)],
        immediate_size: 0,
    });
    Pipes {
        pet: mesh("vs_pet", "fs_once", &two, 1, None),
        pet_culled: mesh("vs_pet", "fs_once", &two, 1, back),
        shadow: pipeline(Pipe {
            module: &shader,
            layout: &pipeline_layout,
            vs: "vs_shadow",
            fs: "fs_shadow",
            buffers: &[],
            strip: true,
            targets: std::slice::from_ref(&blended),
            depth: None,
            cull: None,
            samples: 1,
        }),
        once: Some(OncePipes {
            cover: mesh("vs_cover", "fs_cover", &plain, key.samples, None),
            cover_culled: mesh("vs_cover", "fs_cover", &plain, key.samples, back),
            compose: pipeline(Pipe {
                module: &compose_shader,
                layout: &compose_pipeline_layout,
                vs: "vs_full",
                fs: "fs_compose",
                buffers: &[],
                strip: false,
                targets: &[blended],
                depth: None,
                cull: None,
                samples: 1,
            }),
            compose_layout,
        }),
        layout,
    }
}

/// One pipeline to make (see [`pipes`]).
struct Pipe<'a> {
    module: &'a wgpu::ShaderModule,
    layout: &'a wgpu::PipelineLayout,
    vs: &'a str,
    fs: &'a str,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    strip: bool,
    targets: &'a [Option<wgpu::ColorTargetState>],
    /// Depth tested, written or not; none, no depth.
    depth: Option<bool>,
    cull: Option<wgpu::Face>,
    samples: u32,
}

/// Frames drawn each way by [`time_both`], every other: the first few not
/// timed (the GPU clocking up), then the median of the rest.
const UNTIMED: usize = 2;
const TIMED: usize = 9;

/// Seconds a frame of `mesh` (posed by `bones`, its face from `scene`) on
/// a `w` × `h` canvas at `scale`, shading once a pixel and every sample:
/// GPU time where the GPU can time its passes, else the wall's. None if a
/// frame failed.
pub(crate) fn time_both(
    gpu: &Gpu,
    mesh: &Mesh,
    scene: &Scene,
    bones: &[Affine],
    (w, h, scale): (u32, u32, f32),
) -> Option<(f32, f32)> {
    let mut canvases = [true, false].map(|once| {
        let how = Draw {
            once,
            ..Draw::default()
        };
        MeshCanvas::with(gpu, mesh, w, h, scale, how)
    });
    let mut out = Pixmap::new(w, h)?;
    let mut times = [Vec::new(), Vec::new()];
    for i in 0..UNTIMED + TIMED {
        for (canvas, times) in canvases.iter_mut().zip(&mut times) {
            let started = Instant::now();
            let secs = canvas.draw(gpu, scene, bones, 0.0, &mut out).ok()?;
            if i >= UNTIMED {
                times.push(secs.unwrap_or_else(|| started.elapsed().as_secs_f32()));
            }
        }
    }
    let [once, every] = times.map(|mut t| {
        t.sort_by(f32::total_cmp);
        t[t.len() / 2]
    });
    Some((once, every))
}

/// How a canvas draws a frame. The default is what pets use; the rest is
/// for `--gpu-check`'s breakdown, which times a frame with one part taken
/// out at a time (PLAN, Roger's thirty-third pass, item 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draw {
    /// Samples a pixel: 4 (smooth edges) or 1.
    pub samples: u32,
    /// The fur's grain (mesh.wgsl `FUR_NOISE`).
    pub fur_noise: bool,
    /// Draw the pet; without it, the pass is the shadow alone.
    pub pet: bool,
    /// Leave out the back faces of the closed part of the mesh
    /// ([`Mesh::closed`]): hidden anyway, but drawn first they were shaded
    /// and then covered.
    pub cull: bool,
    /// Shade the pet; without it, one flat colour (mesh.wgsl `fs_flat`):
    /// what covering the samples costs by itself.
    pub shade: bool,
    /// Shade each pixel once, the samples only finding the edges (Roger's
    /// forty-third pass; compose.wgsl); without it, as the GPU does on its
    /// own, every triangle touching a pixel shaded (several a pixel on a
    /// mesh this fine).
    pub once: bool,
}

impl Default for Draw {
    fn default() -> Self {
        Self {
            samples: SAMPLES,
            fur_noise: true,
            pet: true,
            cull: true,
            shade: true,
            once: true,
        }
    }
}

/// One pet's mesh on the GPU, and where it draws.
pub struct MeshCanvas {
    cam: Camera,
    /// The camera's floor line over the bottom edge with nothing lifted
    /// (see [`MeshCanvas::lift`]), pixels.
    floor_px: f32,
    pipes: Arc<Pipes>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    /// Indices of the closed part, culled ([`Mesh::closed`]; all of them
    /// unless [`Draw::cull`] is off).
    closed: u32,
    uniforms: wgpu::Buffer,
    bind: wgpu::BindGroup,
    /// Where the samples go before they are resolved into `output` (or,
    /// shading once a pixel, into its `cover`); none at one sample a pixel
    /// (drawn straight into `output`).
    msaa: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    /// Shading once a pixel ([`Draw::once`]): its targets.
    once: Option<Once>,
    draw_pet: bool,
    output: wgpu::Texture,
    output_view: wgpu::TextureView,
    readback: wgpu::Buffer,
    row: u32,
    timer: Option<(wgpu::QuerySet, wgpu::Buffer)>,
    eye_r: V3,
    mouth_r: V3,
    /// The shadow's radii (see [`Mesh::shadow`]).
    shadow_r: (f32, f32),
    /// A frame on its way: set once its picture can be read; and the
    /// submission it went in, so a wait is for it alone (not for every
    /// other pet's frame queued after it).
    pending: Option<Arc<AtomicU8>>,
    submitted: Option<wgpu::SubmissionIndex>,
    /// Expected GPU seconds a frame, what the frame on its way was charged
    /// to the budget, and what the last measured frame took.
    cost: f32,
    charged: f32,
    last_secs: Option<f32>,
    /// Who it is to the budget, for its fair share.
    user: u32,
    /// GPU seconds measured so far, and frames drawn.
    pub measured: f64,
    pub frames: u32,
    /// Up to two things pressing in: a finger, or your two hands in a hug
    /// (see mesh.wgsl).
    pub press: [Option<Press>; 2],
    /// The soft shadow on the floor under the pet; off in the water or in
    /// the air, where there is no floor under it.
    pub floor_shadow: bool,
    /// The fox's spell glowing on its face, 0 … 1 (paint.wgsl
    /// `spell_glow`).
    pub glow: f32,
    /// Its cheeks rosy from a squeeze, 0 … 1 (paint.wgsl, the blush).
    pub rosy: f32,
    /// Seconds, for what flickers (mesh.wgsl `flame_tails`).
    pub clock: f32,
    /// How far a dizzy face's spirals have turned, radians (paint.wgsl
    /// `dizzy_eye`).
    pub spin: f32,
    /// Its fur on end, 0 … 1 (mesh.wgsl `tuft_at`), and how spiky it
    /// stands (1 fur in tufts, less a bird's feathers puffed round).
    pub frazzle: f32,
    pub spiky: f32,
    /// Singed, 0 … 1 (paint.wgsl `sooty`, read from `u.right.w`).
    pub soot: f32,
    /// The coat's magic colour, 法術 (the fox's burning tails, paint.wgsl
    /// `magic`), RGB.
    pub magic: [u8; 3],
    /// Its light while casting, 護體魔力, and the light's second colour
    /// (her face's glow and the light on her, mesh.wgsl `aura_lit`), RGB.
    pub aura: [[u8; 3]; 2],
}

/// A canvas's targets shading once a pixel: the four samples resolved
/// (`cover`), the pet shaded at one (`shaded`, `plain`, `depth`), and what
/// puts them together reads them (`bind`).
struct Once {
    cover: wgpu::TextureView,
    shaded: wgpu::TextureView,
    plain: wgpu::TextureView,
    depth: wgpu::TextureView,
    bind: wgpu::BindGroup,
}

/// `rgb` as one float the shaders unpack (paint.wgsl `magic`): its 24 bits
/// plus one, exact in an f32's mantissa; 0 stands for none.
pub fn pack_rgb(rgb: [u8; 3]) -> f32 {
    let [r, g, b] = rgb.map(u32::from);
    (1 + ((r << 16) | (g << 8) | b)) as f32
}

impl MeshCanvas {
    /// A `w` × `h` canvas at `scale` (1.0 = 100%) for `mesh`.
    pub fn new(gpu: &Gpu, mesh: &Mesh, w: u32, h: u32, scale: f32) -> Self {
        let how = Draw {
            once: gpu.shade_once(),
            ..Draw::default()
        };
        Self::with(gpu, mesh, w, h, scale, how)
    }

    /// [`MeshCanvas::new`] drawing as `how` says.
    pub fn with(gpu: &Gpu, mesh: &Mesh, w: u32, h: u32, scale: f32, how: Draw) -> Self {
        let samples = how.samples.max(1);
        let device = gpu.device();
        let mut cam = Camera::new(scale);
        (cam.w, cam.h) = (w, h);
        let pipes = gpu.mesh_pipes(PipeKey::of(how));
        let buffer = |size: u64, usage: wgpu::BufferUsages| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let vertices = buffer(
            (mesh.vertices.len() * size_of::<Vertex>()) as u64,
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        );
        gpu.queue()
            .write_buffer(&vertices, 0, bytemuck::cast_slice(&mesh.vertices));
        let indices = buffer(
            (mesh.indices.len() * 4) as u64,
            wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        );
        gpu.queue()
            .write_buffer(&indices, 0, bytemuck::cast_slice(&mesh.indices));
        let uniforms = buffer(
            (UNIFORM_VECS * 16) as u64,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let (grain, grain_sampler) = gpu.fur_grain();
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipes.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(grain),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(grain_sampler),
                },
            ],
        });
        let texture = |format, samples, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let target = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let msaa =
            (samples > 1).then(|| texture(COLOR, samples, target).create_view(&Default::default()));
        let depth = texture(DEPTH, samples, target).create_view(&Default::default());
        let output = texture(COLOR, 1, target | wgpu::TextureUsages::COPY_SRC);
        let output_view = output.create_view(&Default::default());
        let once = pipes.once.as_ref().map(|o| {
            let read = |format| {
                texture(format, 1, target | wgpu::TextureUsages::TEXTURE_BINDING)
                    .create_view(&Default::default())
            };
            let (cover, shaded, plain) = (read(COLOR), read(COLOR), read(COLOR));
            let entry = |binding, view| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            };
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("compose"),
                layout: &o.compose_layout,
                entries: &[entry(0, &cover), entry(1, &shaded), entry(2, &plain)],
            });
            Once {
                depth: texture(DEPTH, 1, target).create_view(&Default::default()),
                cover,
                shaded,
                plain,
                bind,
            }
        });
        let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let timer = gpu.tick_ns().map(|_| {
            let set = device.create_query_set(&wgpu::QuerySetDescriptor {
                label: None,
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            });
            let resolve = buffer(
                16,
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            );
            (set, resolve)
        });
        let readback = buffer(
            u64::from(row * h) + if timer.is_some() { 16 } else { 0 },
            wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        );
        Self {
            floor_px: cam.floor_px,
            cam,
            pipes,
            vertices,
            indices,
            count: mesh.indices.len() as u32,
            closed: if how.cull { mesh.closed as u32 } else { 0 },
            uniforms,
            bind,
            msaa,
            depth,
            once,
            draw_pet: how.pet,
            output,
            output_view,
            readback,
            row,
            timer,
            eye_r: mesh.eye_r,
            mouth_r: mesh.mouth_r,
            shadow_r: mesh.shadow,
            pending: None,
            submitted: None,
            cost: GUESS * (w * h) as f32 / GUESS_PIXELS,
            charged: 0.0,
            user: gpu.new_user(),
            last_secs: None,
            measured: 0.0,
            frames: 0,
            press: [None; 2],
            floor_shadow: true,
            glow: 0.0,
            rosy: 0.0,
            spin: 0.0,
            frazzle: 0.0,
            soot: 0.0,
            spiky: 1.0,
            clock: 0.0,
            magic: [0xA8, 0xD4, 0xFF],
            aura: [[0xA8, 0xD4, 0xFF], [0xFF; 3]],
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.cam.w, self.cam.h)
    }

    /// Where world point `p` lands on the canvas, in pixels.
    pub fn project(&self, p: V3) -> (f32, f32) {
        self.cam.project(p)
    }

    /// Everything it draws (the pet and its shadow) `px` pixels higher on
    /// the canvas than at rest, from the next frame on.
    pub fn lift(&mut self, px: f32) {
        self.cam.floor_px = self.floor_px + px.max(0.0);
    }

    /// How far [`MeshCanvas::lift`] has it up, pixels.
    pub fn lifted(&self) -> f32 {
        self.cam.floor_px - self.floor_px
    }

    /// Into the screen, the way the camera looks (world).
    pub fn forward(&self) -> V3 {
        self.cam.fwd
    }

    /// Draw the mesh posed by `bones` (one per skeleton bone) into `out`
    /// and wait for it. `scene` gives the face (look, palette); `yaw`, in
    /// degrees, turns the shadow under the root's pivot. The GPU seconds it
    /// took, if measured.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        scene: &Scene,
        bones: &[Affine],
        yaw: f32,
        out: &mut Pixmap,
    ) -> Result<Option<f32>, String> {
        self.charged = 0.0;
        self.submit(gpu, scene, bones, yaw)?;
        self.collect(gpu, out, Wait::Done)?;
        Ok(self.last_secs)
    }

    /// Is a frame on its way?
    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }

    /// [`MeshCanvas::submit`] if the GPU budget lets the frame go now (see
    /// [`Ask`]); false (and nothing sent) if it has to wait.
    pub(crate) fn try_submit(
        &mut self,
        gpu: &Gpu,
        scene: &Scene,
        bones: &[Affine],
        yaw: f32,
        how: Ask,
    ) -> Result<bool, String> {
        if !gpu.ask(self.user, self.cost, how) {
            return Ok(false);
        }
        self.charged = self.cost;
        if let Err(e) = self.submit(gpu, scene, bones, yaw) {
            gpu.settle(self.user, self.charged, 0.0);
            self.charged = 0.0;
            return Err(e);
        }
        Ok(true)
    }

    /// Start drawing the mesh posed by `bones` without waiting;
    /// [`MeshCanvas::collect`] picks the picture up. One frame at a time.
    pub fn submit(
        &mut self,
        gpu: &Gpu,
        scene: &Scene,
        bones: &[Affine],
        yaw: f32,
    ) -> Result<(), String> {
        if self.pending.is_some() {
            return Err("a frame is already on its way".into());
        }
        if bones.len() > MAX_BONES {
            return Err(format!(
                "{} bones, the shader holds {MAX_BONES}",
                bones.len()
            ));
        }
        let mut u = uniforms(scene, &self.cam, &Frame::default(), true, 0);
        u[1][3] = self.soot;
        u[3][3] = self.glow;
        u[13][1] = self.spin;
        u[13][2] = self.rosy;
        u[13][3] = pack_rgb(self.magic);
        u.push(v4(self.eye_r, yaw.to_radians()));
        u.push(v4(self.mouth_r, self.clock));
        u.push([ROOT_PIVOT.x, ROOT_PIVOT.z, self.shadow_r.0, self.shadow_r.1]);
        for p in &self.press {
            let p = p.unwrap_or(Press {
                at: V3::ZERO,
                dir: V3::ZERO,
                depth: 0.0,
                radius: 1.0,
                through: false,
            });
            u.push(v4(p.at, p.depth));
            u.push(v4(p.dir, if p.through { -p.radius } else { p.radius }));
        }
        u.push([
            pack_rgb(self.aura[0]),
            pack_rgb(self.aura[1]),
            self.frazzle,
            self.spiky,
        ]);
        for i in 0..MAX_BONES {
            let rows = bones.get(i).unwrap_or(&Affine::IDENTITY).rows();
            u.extend(rows);
        }
        debug_assert_eq!(u.len(), UNIFORM_VECS);
        let queue = gpu.queue();
        queue.write_buffer(&self.uniforms, 0, bytemuck::cast_slice::<Vec4, u8>(&u));
        let mut enc = gpu.device().create_command_encoder(&Default::default());
        match (&self.once, &self.pipes.once, &self.msaa) {
            (Some(once), Some(pipes), Some(msaa)) => self.encode_once(&mut enc, once, pipes, msaa),
            _ => self.encode(&mut enc),
        }
        enc.copy_texture_to_buffer(
            self.output.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.row),
                    rows_per_image: None,
                },
            },
            self.output.size(),
        );
        if let Some((set, resolve)) = &self.timer {
            enc.resolve_query_set(set, 0..2, resolve, 0);
            enc.copy_buffer_to_buffer(
                resolve,
                0,
                &self.readback,
                u64::from(self.row * self.cam.h),
                16,
            );
        }
        self.submitted = Some(queue.submit([enc.finish()]));
        let arrived = Arc::new(AtomicU8::new(MAPPING));
        let flag = Arc::clone(&arrived);
        self.readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| {
                flag.store(
                    if r.is_ok() { MAPPED } else { MAP_FAILED },
                    Ordering::Release,
                );
            });
        self.pending = Some(arrived);
        Ok(())
    }

    /// The frame in one pass, every sample shaded (or at one sample).
    fn encode(&self, enc: &mut wgpu::CommandEncoder) {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(match &self.msaa {
                Some(msaa) => wgpu::RenderPassColorAttachment {
                    view: msaa,
                    depth_slice: None,
                    resolve_target: Some(&self.output_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Discard,
                    },
                },
                None => wgpu::RenderPassColorAttachment {
                    view: &self.output_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self
                .timer
                .as_ref()
                .map(|(set, _)| wgpu::RenderPassTimestampWrites {
                    query_set: set,
                    beginning_of_pass_write_index: Some(0),
                    end_of_pass_write_index: Some(1),
                }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.bind, &[]);
        if self.floor_shadow {
            pass.set_pipeline(&self.pipes.shadow);
            pass.draw(0..4, 0..1);
        }
        if self.draw_pet {
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            if self.closed > 0 {
                pass.set_pipeline(&self.pipes.pet_culled);
                pass.draw_indexed(0..self.closed, 0, 0..1);
            }
            if self.closed < self.count {
                pass.set_pipeline(&self.pipes.pet);
                pass.draw_indexed(self.closed..self.count, 0, 0..1);
            }
        }
    }

    /// The frame shading once a pixel ([`Draw::once`]), in three passes:
    /// the four samples (where the pet is, its plain colour), the pet
    /// shaded at one, then the shadow and the two put together.
    fn encode_once(
        &self,
        enc: &mut wgpu::CommandEncoder,
        once: &Once,
        pipes: &OncePipes,
        msaa: &wgpu::TextureView,
    ) {
        let clear = |view, resolve_target, store| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store,
                },
            })
        };
        let depth = |view| {
            Some(wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            })
        };
        let stamp = |begin, end| {
            self.timer
                .as_ref()
                .map(|(set, _)| wgpu::RenderPassTimestampWrites {
                    query_set: set,
                    beginning_of_pass_write_index: begin,
                    end_of_pass_write_index: end,
                })
        };
        let draw_pet = |pass: &mut wgpu::RenderPass, culled, open| {
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            if self.closed > 0 {
                pass.set_pipeline(culled);
                pass.draw_indexed(0..self.closed, 0, 0..1);
            }
            if self.closed < self.count {
                pass.set_pipeline(open);
                pass.draw_indexed(self.closed..self.count, 0, 0..1);
            }
        };
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("cover"),
                color_attachments: &[clear(msaa, Some(&once.cover), wgpu::StoreOp::Discard)],
                depth_stencil_attachment: depth(&self.depth),
                timestamp_writes: stamp(Some(0), None),
                ..Default::default()
            });
            if self.draw_pet {
                draw_pet(&mut pass, &pipes.cover_culled, &pipes.cover);
            }
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shade"),
                color_attachments: &[
                    clear(&once.shaded, None, wgpu::StoreOp::Store),
                    clear(&once.plain, None, wgpu::StoreOp::Store),
                ],
                depth_stencil_attachment: depth(&once.depth),
                ..Default::default()
            });
            if self.draw_pet {
                draw_pet(&mut pass, &self.pipes.pet_culled, &self.pipes.pet);
            }
        }
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("compose"),
            color_attachments: &[clear(&self.output_view, None, wgpu::StoreOp::Store)],
            timestamp_writes: stamp(None, Some(1)),
            ..Default::default()
        });
        if self.floor_shadow {
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_pipeline(&self.pipes.shadow);
            pass.draw(0..4, 0..1);
        }
        pass.set_bind_group(0, &once.bind, &[]);
        pass.set_pipeline(&pipes.compose);
        pass.draw(0..3, 0..1);
    }

    /// Copy the frame on its way into `out` if it has arrived, waiting for
    /// it as `wait` says. True if `out` now holds it; false if it is still
    /// on its way (it is kept for next time). Learns what frames cost and
    /// settles the budget when the GPU can time them.
    pub fn collect(&mut self, gpu: &Gpu, out: &mut Pixmap, wait: Wait) -> Result<bool, String> {
        let Some(arrived) = self.pending.clone() else {
            return Ok(false);
        };
        if out.width() != self.cam.w || out.height() != self.cam.h {
            return Err("canvas and pixmap sizes differ".into());
        }
        let started = Instant::now();
        let poll = match wait {
            Wait::No => wgpu::PollType::Poll,
            Wait::Upto(limit) => wgpu::PollType::Wait {
                submission_index: self.submitted.clone(),
                timeout: Some(limit),
            },
            Wait::Done => wgpu::PollType::Wait {
                submission_index: self.submitted.clone(),
                timeout: None,
            },
        };
        match gpu.device().poll(poll) {
            Ok(_) => {}
            // Not done in time: it stays on its way.
            Err(wgpu::PollError::Timeout) => return Ok(false),
            Err(e) => return Err(format!("GPU: {e}")),
        }
        let limit = match wait {
            Wait::No => Duration::ZERO,
            Wait::Upto(limit) => limit.saturating_sub(started.elapsed()),
            Wait::Done => crate::gpu::MAP_LANDS,
        };
        if wait != Wait::No {
            crate::gpu::settle_map(gpu.device(), &arrived, MAPPING, limit)?;
        }
        match arrived.load(Ordering::Acquire) {
            MAPPED => {}
            MAPPING if wait != Wait::Done => return Ok(false),
            _ => {
                // Failed to map (or never did): drop the frame.
                self.pending = None;
                return Err("GPU readback failed".into());
            }
        }
        self.pending = None;
        self.last_secs = None;
        {
            let data = self
                .readback
                .slice(..)
                .get_mapped_range()
                .map_err(|e| format!("GPU readback: {e}"))?;
            let (w, h, row) = (
                self.cam.w as usize * 4,
                self.cam.h as usize,
                self.row as usize,
            );
            for (y, dst) in out.data_mut().chunks_exact_mut(w).take(h).enumerate() {
                dst.copy_from_slice(&data[y * row..y * row + w]);
            }
            if let Some(ns) = gpu.tick_ns() {
                let at = row * h;
                let stamp = |i: usize| {
                    let b: [u8; 8] = data[at + i * 8..at + i * 8 + 8]
                        .try_into()
                        .unwrap_or([0; 8]);
                    u64::from_le_bytes(b)
                };
                let t = (stamp(1).saturating_sub(stamp(0)) as f64 * f64::from(ns) * 1e-9) as f32;
                if t > 0.0 && t < 1.0 {
                    self.measured += f64::from(t);
                    self.last_secs = Some(t);
                    self.cost = 0.8 * self.cost + 0.2 * t;
                    gpu.settle(self.user, self.charged, t);
                }
            }
        }
        self.readback.unmap();
        self.charged = 0.0;
        self.frames += 1;
        Ok(true)
    }
}

/// pet.wgsl's 13 + palette, then eye and mouth radii, the shadow, two
/// presses, the light round her and three rows a bone.
const UNIFORM_VECS: usize = 15 + 16 + 3 + 4 + 1 + 3 * MAX_BONES;

/// Something pressing the skin in: a finger, or one of your hands holding
/// it in a hug.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Press {
    /// Where (posed, world).
    pub at: V3,
    /// Which way it pushes (a unit vector): into the screen for a finger,
    /// in from the side for a hand.
    pub dir: V3,
    /// How deep, world units (negative springing back out).
    pub depth: f32,
    /// How wide the dent is, world units.
    pub radius: f32,
    /// Struck from the side: the dent runs through the body along the
    /// line of sight, so the whole side seen caves in, not a round spot
    /// the body in front or behind it hides.
    pub through: bool,
}
