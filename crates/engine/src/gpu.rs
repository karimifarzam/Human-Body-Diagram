//! Device, pipelines, textures and the passes of one frame.
use crate::noise;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec4};
use std::cell::{Cell, OnceCell};
use std::ops::Range;
use std::rc::Rc;
use wgpu::*;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Frame {
    pub vp: Mat4,
    pub view: Mat4,
    pub lvp: [Mat4; 4],
    pub ldir: [Vec4; 4],
    pub lrad: [Vec4; 4],
    pub sg: [Vec4; 12],
    pub eye: Vec4,
    pub proj: Vec4,
    pub size: Vec4,
    pub lo: Vec4,
    pub ext: Vec4,
    pub mode: Vec4,
    pub opt: Vec4,
    pub bg0: Vec4,
    pub bg1: Vec4,
    pub pulse: Vec4,
    pub beat: [Vec4; 2],
    pub shape: [Vec4; 6],
}

/// Texels in a row of the table of parts, and how many of its rows they may fill
const ROW: u32 = 1024;
const PART_ROWS: u32 = 32;

/// Bytes an entry takes in the streams of a system: position, skin, surface, shade, index
pub const STRIDE: [usize; 5] = [8, 8, 8, 4, 4];

pub struct SysBuffers {
    pub vtx: [Buffer; 4],
    pub idx: Buffer,
}

// A browser takes back what WebGPU made only once it tidies up its scripts, which know nothing of how much there
// is on the graphics chip. A phone stops the chip before that. So whatever is replaced is given back at once here;
// work that has been handed in still finishes with it.
impl Drop for SysBuffers {
    fn drop(&mut self) {
        self.vtx.iter().chain([&self.idx]).for_each(Buffer::destroy);
    }
}

/// As many places can be marked at a time
pub const MARKS: usize = 16;

/// One merged draw: system, index range
pub type Draw = (usize, Range<u32>);

#[derive(Default)]
pub struct Lists {
    /// [mirror][double-sided][fading]
    pub solid: [[[Vec<Draw>; 2]; 2]; 2],
    /// [light][mirror]
    pub shadow: [[Vec<Draw>; 2]; 4],
    pub ghost: [Vec<Draw>; 2],
    pub pulse: [Vec<Draw>; 2],
}

struct Targets {
    size: (u32, u32),
    gb: [TextureView; 4],
    depth: TextureView,
    ghost_depth: TextureView,
    /// moving image, current sample, two running means
    hdr: TextureView,
    now: TextureView,
    acc: [TextureView; 2],
    glow: Vec<(TextureView, (u32, u32))>,
    /// with and without the occlusion texture (it cannot be read while being written)
    light_bg: [BindGroup; 2],
    ao: TextureView,
    scene_bg: BindGroup,
    acc_bg: [BindGroup; 2],
    /// final image from running mean 0 or 1
    out_bg: [BindGroup; 2],
    down_bg: Vec<BindGroup>,
}

impl Drop for Targets {
    fn drop(&mut self) {
        let one = [&self.depth, &self.ghost_depth, &self.hdr, &self.now, &self.ao];
        for v in self.gb.iter().chain(&self.acc).chain(self.glow.iter().map(|g| &g.0)).chain(one) {
            v.texture().destroy();
        }
    }
}

pub struct Gpu {
    pub device: Device,
    pub queue: Queue,
    pub gl: bool,
    out_format: TextureFormat,
    frame: Buffer,
    joints: Buffer,
    marks: Buffer,
    parts: Texture,
    rep: Sampler,
    body_layout: BindGroupLayout,
    body_bg: BindGroup,
    /// fibres, clouds and cells, plain until `grain` has drawn them all
    grain: Vec<TextureView>,
    plain: [TextureView; 3],
    /// how far each place moves from one body to the other; nothing in it until that is wanted
    shape: TextureView,
    tile_bg: Vec<BindGroup>,
    shadow_size: u32,
    shadow_view: TextureView,
    lin: Sampler,
    cmp: Sampler,
    light_layout: BindGroupLayout,
    post_layout: BindGroupLayout,
    scene_layout: BindGroupLayout,
    pub pipes: Rc<Pipes>,
    pub sys: Vec<Option<SysBuffers>>,
    targets: Option<Targets>,
    flip: usize,
    pub part_data: Vec<[Vec4; 4]>,
}

/// How often `Gpu::new` calls `step`: for each pipeline, then with WebGL for each time it draws something
pub const STEPS: [u32; 2] = [FIRST.len() as u32, 4];

// The pipelines by number
const SOLID: usize = 0; // see `solid`
const SHADOW: usize = 6;
const GHOST_Z: usize = 7;
const GHOST: usize = 8;
const PULSE: usize = 9;
const OCCLUSION: usize = 10;
const MOVING: usize = 11;
const STILL: usize = 12;
const ACCUMULATE: usize = 13;
const DOWN: usize = 14;
const UP: usize = 15;
const FINAL: usize = 16;
const PIPES: usize = 17;
/// Only where the inside of a surface is left out does it matter which half of the body it is on
const fn solid(mirror: usize, two: usize, fade: usize) -> usize {
    SOLID + if two == 1 { 4 } else { mirror * 2 } + fade
}
/// What the first picture is drawn with, then the rest in the order in which it is likely to be wanted
const FIRST: [usize; 7] = [solid(0, 0, 0), solid(1, 0, 0), solid(0, 1, 0), SHADOW, OCCLUSION, MOVING, FINAL];
const LATER: [usize; 10] = [STILL, ACCUMULATE, solid(0, 0, 1), solid(1, 0, 1), solid(0, 1, 1), GHOST_Z, GHOST, PULSE, DOWN, UP];

const DEPTH: TextureFormat = TextureFormat::Depth32Float;
const HDR: TextureFormat = TextureFormat::Rgba16Float;
const GB: [TextureFormat; 4] = [TextureFormat::Rgba8Unorm, TextureFormat::Rgba16Float, TextureFormat::R32Float, TextureFormat::R32Uint];

fn source(gl: bool, body: &str) -> String {
    let all = format!("{}\n{}", include_str!("shaders/common.wgsl"), body);
    // Two-branch switch for the few things WebGL cannot do
    let mut out = String::with_capacity(all.len());
    let mut keep = true;
    for l in all.lines() {
        match l.trim() {
            "//#if GL" => keep = gl,
            "//#else" => keep = !keep,
            "//#endif" => keep = true,
            _ if keep => {
                out.push_str(l);
                out.push('\n');
            }
            _ => {}
        }
    }
    out
}

fn texture(device: &Device, queue: &Queue, t: noise::Tex) -> TextureView {
    let tex = device.create_texture(&TextureDescriptor {
        label: Some("grain"),
        size: Extent3d { width: t.size[0], height: t.size[1], depth_or_array_layers: t.size[2] },
        mip_level_count: t.mips.len() as u32,
        sample_count: 1,
        dimension: if t.size[2] > 1 { TextureDimension::D3 } else { TextureDimension::D2 },
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (l, m) in t.mips.iter().enumerate() {
        let s = t.size.map(|v| (v >> l).max(1));
        queue.write_texture(
            TexelCopyTextureInfo { texture: &tex, mip_level: l as u32, origin: Origin3d::ZERO, aspect: TextureAspect::All },
            m,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(s[0] * 4), rows_per_image: Some(s[1]) },
            Extent3d { width: s[0], height: s[1], depth_or_array_layers: s[2] },
        );
    }
    tex.create_view(&Default::default())
}

fn body_group(device: &Device, layout: &BindGroupLayout, [frame, joints, marks]: [&Buffer; 3], parts: &Texture, rep: &Sampler, grain: &[TextureView], shape: &TextureView) -> BindGroup {
    fn view(binding: u32, t: &TextureView) -> BindGroupEntry<'_> {
        BindGroupEntry { binding, resource: BindingResource::TextureView(t) }
    }
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("body"),
        layout,
        entries: &[
            BindGroupEntry { binding: 0, resource: frame.as_entire_binding() },
            BindGroupEntry { binding: 1, resource: joints.as_entire_binding() },
            view(2, &parts.create_view(&Default::default())),
            BindGroupEntry { binding: 3, resource: BindingResource::Sampler(rep) },
            view(4, &grain[0]),
            view(5, &grain[1]),
            view(6, &grain[2]),
            BindGroupEntry { binding: 7, resource: marks.as_entire_binding() },
            view(8, shape),
        ],
    })
}

/// What pipelines are made of
struct Kit {
    out: TextureFormat,
    solid: PipelineLayout,
    shadow: PipelineLayout,
    ghost: PipelineLayout,
    /// light, post
    screen: [PipelineLayout; 2],
    body: ShaderModule,
    light: ShaderModule,
    post: ShaderModule,
}

impl Kit {
    fn make(&self, device: &Device, i: usize) -> RenderPipeline {
        let one = BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
        let add = Some(BlendState { color: one, alpha: one });
        let ds = |write: bool, c: CompareFunction| DepthStencilState { format: DEPTH, depth_write_enabled: Some(write), depth_compare: Some(c), stencil: Default::default(), bias: Default::default() };
        let target = |format: TextureFormat, blend: Option<BlendState>, write_mask: ColorWrites| vec![Some(ColorTargetState { format, blend, write_mask })];
        let gbuffer = || GB.iter().flat_map(|f| target(*f, None, ColorWrites::ALL)).collect::<Vec<_>>();
        let culled = |i: usize| (i < 4).then_some(if i < 2 { Face::Back } else { Face::Front });
        use CompareFunction::*;
        match i {
            SOLID..SHADOW => self.surface(device, "solid", &self.solid, "vs", Some(("fs", gbuffer())), culled(i), i & 1, ds(true, GreaterEqual)),
            SHADOW => self.surface(device, "shadow", &self.shadow, "vs_shadow", None, None, 0, ds(true, Less)),
            GHOST_Z => self.surface(device, "ghost depth", &self.solid, "vs", None, None, 0, ds(true, Greater)),
            GHOST => self.surface(device, "ghost", &self.ghost, "vs", Some(("fs_ghost", target(HDR, Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), ColorWrites::COLOR))), None, 0, ds(false, Equal)),
            PULSE => self.surface(device, "pulse", &self.solid, "vs_pulse", Some(("fs_pulse", target(HDR, add, ColorWrites::ALL))), None, 0, ds(false, GreaterEqual)),
            OCCLUSION => self.screen(device, "occlusion", "fs_ao", TextureFormat::R8Unorm, None),
            MOVING => self.screen(device, "moving", "fs_moving", HDR, None),
            STILL => self.screen(device, "still", "fs_still", HDR, None),
            ACCUMULATE => self.screen(device, "accumulate", "fs_accumulate", HDR, None),
            DOWN => self.screen(device, "down", "fs_down", HDR, None),
            UP => self.screen(device, "up", "fs_down", HDR, add),
            _ => self.screen(device, "final", "fs_final", self.out, None),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn surface(&self, device: &Device, label: &str, layout: &PipelineLayout, vs: &str, fs: Option<(&str, Vec<Option<ColorTargetState>>)>, cull_mode: Option<Face>, fade: usize, ds: DepthStencilState) -> RenderPipeline {
        const A0: [VertexAttribute; 1] = vertex_attr_array![0 => Uint16x4];
        const A1: [VertexAttribute; 2] = vertex_attr_array![1 => Uint8x4, 2 => Unorm8x4];
        const A2: [VertexAttribute; 2] = vertex_attr_array![3 => Snorm16x2, 4 => Uint16x2];
        const A3: [VertexAttribute; 1] = vertex_attr_array![5 => Unorm8x4];
        let vb = |k: usize, attributes: &'static [VertexAttribute]| Some(VertexBufferLayout { array_stride: STRIDE[k] as u64, step_mode: VertexStepMode::Vertex, attributes });
        let fading = [("FADE", fade as f64)];
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(layout),
            vertex: VertexState { module: &self.body, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[vb(0, &A0), vb(1, &A1), vb(2, &A2), vb(3, &A3)] },
            primitive: PrimitiveState { cull_mode, ..Default::default() },
            depth_stencil: Some(ds),
            multisample: Default::default(),
            fragment: fs.as_ref().map(|(e, t)| FragmentState { module: &self.body, entry_point: Some(e), compilation_options: PipelineCompilationOptions { constants: if *e == "fs" { &fading } else { &[] }, ..Default::default() }, targets: t }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// A pass over the whole picture
    fn screen(&self, device: &Device, label: &str, e: &str, format: TextureFormat, blend: Option<BlendState>) -> RenderPipeline {
        let post = matches!(e, "fs_accumulate" | "fs_down" | "fs_final");
        let module = if post { &self.post } else { &self.light };
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&self.screen[post as usize]),
            vertex: VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState { module, entry_point: Some(e), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format, blend, write_mask: ColorWrites::ALL })] }),
            multiview_mask: None,
            cache: None,
        })
    }
}

/// Has the browser make a pipeline beside the page. It calls what it is given, once to hear what to make and once
/// more to hand it over, and answers with a promise. Nothing where that cannot be done, as with WebGL.
#[cfg(target_arch = "wasm32")]
pub type Aside = Option<js_sys::Function>;
#[cfg(not(target_arch = "wasm32"))]
pub type Aside = ();

/// The pipelines. A page never waits for one that is not there yet: it does without, and draws again once it is.
/// Making one takes long on a phone, and Safari shows no frame meanwhile, however it is asked.
pub struct Pipes {
    kit: Kit,
    device: Device,
    made: [OnceCell<RenderPipeline>; PIPES],
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    aside: Aside,
    /// what the last frame did without, a bit for each
    lacks: Cell<u32>,
    /// something it did without has arrived
    fresh: Cell<bool>,
}

impl Pipes {
    fn now(&self, i: usize) -> &RenderPipeline {
        self.made[i].get_or_init(|| self.kit.make(&self.device, i))
    }

    fn there(&self, i: usize) -> bool {
        cfg!(not(target_arch = "wasm32")) || self.made[i].get().is_some()
    }

    fn get(&self, i: usize) -> Option<&RenderPipeline> {
        if !self.there(i) {
            self.lacks.set(self.lacks.get() | 1 << i);
            return None;
        }
        Some(self.now(i))
    }

    /// What to make next: all that the last frame did without, or else one more, or nothing
    pub fn next(&self) -> Vec<usize> {
        let left: Vec<_> = LATER.into_iter().filter(|&i| self.made[i].get().is_none()).collect();
        let lacked: Vec<_> = left.iter().copied().filter(|&i| self.lacked(i)).collect();
        if lacked.is_empty() { left.into_iter().take(1).collect() } else { lacked }
    }

    fn lacked(&self, i: usize) -> bool {
        self.lacks.get() >> i & 1 == 1
    }

    /// Whether something is missing from the last frame that is not there yet. The finer light of a body at rest is
    /// not: it can wait until the page has a quiet moment.
    pub fn lacking(&self) -> bool {
        LATER.into_iter().any(|i| !matches!(i, STILL | ACCUMULATE) && self.lacked(i) && self.made[i].get().is_none())
    }

    /// Begin to make one. What this gives back waits for it.
    pub fn start(self: &Rc<Self>, i: usize) -> impl Future<Output = ()> + use<> {
        let me = self.clone();
        #[cfg(target_arch = "wasm32")]
        let job = self.aside.as_ref().and_then(|f| {
            use wasm_bindgen::{JsCast, prelude::*};
            let made: Rc<Cell<Option<RenderPipeline>>> = Default::default();
            let (me, to) = (self.clone(), made.clone());
            let ask = Closure::<dyn FnMut()>::new(move || to.set(Some(me.kit.make(&me.device, i))));
            let p = f.call1(&JsValue::NULL, ask.as_ref()).ok()?.dyn_into::<js_sys::Promise>().ok()?;
            Some((p, ask, made))
        });
        async move {
            #[cfg(target_arch = "wasm32")]
            if let Some((p, _ask, made)) = job {
                if wasm_bindgen_futures::JsFuture::from(p).await.is_ok() {
                    if let Some(p) = made.take() {
                        let _ = me.made[i].set(p);
                    }
                }
            }
            me.now(i);
            if me.lacked(i) {
                me.fresh.set(true);
            }
        }
    }
}

impl Gpu {
    /// Pipelines take a moment, most of all on a phone. `step` is awaited after each, so a page can show
    /// how far it has come. It hears whether the chip was given something to draw.
    pub async fn new(device: Device, queue: Queue, out_format: TextureFormat, gl: bool, shadow_size: u32, systems: usize, aside: Aside, step: impl AsyncFn(bool)) -> Gpu {
        let module = |label: &str, src: &str| device.create_shader_module(ShaderModuleDescriptor { label: Some(label), source: ShaderSource::Wgsl(source(gl, src).into()) });
        let body = module("body", include_str!("shaders/body.wgsl"));
        let light = module("light", include_str!("shaders/light.wgsl"));
        let post = module("post", include_str!("shaders/post.wgsl"));

        let uniform = |label: &str, size: u64| device.create_buffer(&BufferDescriptor { label: Some(label), size, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
        let frame = uniform("frame", size_of::<Frame>() as u64);
        let joints = uniform("joints", 136 * 4 * 16);
        let marks = uniform("marks", (MARKS as u64 * 3 + 2) * 16);
        let parts = device.create_texture(&TextureDescriptor {
            label: Some("parts"),
            // Four texels a part, then the stations of all tracks
            size: Extent3d { width: ROW, height: PART_ROWS + 8, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba32Float,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let rep = device.create_sampler(&SamplerDescriptor {
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            address_mode_w: AddressMode::Repeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        let lin = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() });
        let cmp = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, compare: Some(CompareFunction::LessEqual), ..Default::default() });

        let vf = ShaderStages::VERTEX_FRAGMENT;
        let fs = ShaderStages::FRAGMENT;
        let ubo = |binding: u32, visibility: ShaderStages| BindGroupLayoutEntry { binding, visibility, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let tex = |binding: u32, visibility: ShaderStages, sample_type: TextureSampleType, view_dimension: TextureViewDimension| BindGroupLayoutEntry { binding, visibility, ty: BindingType::Texture { sample_type, view_dimension, multisampled: false }, count: None };
        let smp = |binding: u32, ty: SamplerBindingType| BindGroupLayoutEntry { binding, visibility: fs, ty: BindingType::Sampler(ty), count: None };
        let both = |e: BindGroupLayoutEntry| BindGroupLayoutEntry { visibility: vf, ..e };
        let (filt, raw) = (TextureSampleType::Float { filterable: true }, TextureSampleType::Float { filterable: false });
        use TextureViewDimension::{D2, D3};
        let layout = |label: &str, e: &[BindGroupLayoutEntry]| device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some(label), entries: e });
        let body_layout = layout("body", &[ubo(0, vf), ubo(1, ShaderStages::VERTEX), tex(2, vf, raw, D2), both(smp(3, SamplerBindingType::Filtering)), tex(4, fs, filt, D2), tex(5, fs, filt, D3), tex(6, fs, filt, D3), ubo(7, fs), tex(8, ShaderStages::VERTEX, filt, D3)]);
        let tile_layout = layout("tile", &[ubo(0, ShaderStages::VERTEX)]);
        let scene_layout = layout("scene", &[tex(0, fs, raw, D2)]);
        let light_layout = layout(
            "light",
            &[ubo(0, vf), tex(1, fs, raw, D2), tex(2, fs, raw, D2), tex(3, fs, raw, D2), tex(4, fs, TextureSampleType::Uint, D2), tex(5, fs, raw, D2), tex(6, fs, TextureSampleType::Depth, D2), smp(7, SamplerBindingType::Comparison), tex(8, fs, raw, D2)],
        );
        let post_layout = layout("post", &[ubo(0, vf), tex(1, fs, filt, D2), tex(2, fs, filt, D2), tex(3, fs, filt, D2), smp(4, SamplerBindingType::Filtering), tex(5, fs, filt, D2)]);

        let tile_bg = (0..4u32)
            .map(|i| {
                let b = uniform("tile", 16);
                queue.write_buffer(&b, 0, bytemuck::bytes_of(&[i, 0, 0, 0]));
                device.create_bind_group(&BindGroupDescriptor { label: None, layout: &tile_layout, entries: &[BindGroupEntry { binding: 0, resource: b.as_entire_binding() }] })
            })
            .collect();

        let pl = |label: &str, l: &[&BindGroupLayout]| device.create_pipeline_layout(&PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: &l.iter().map(|x| Some(*x)).collect::<Vec<_>>(), immediate_size: 0 });
        let kit = Kit {
            out: out_format,
            solid: pl("body", &[&body_layout]),
            shadow: pl("shadow", &[&body_layout, &tile_layout]),
            ghost: pl("ghost", &[&body_layout, &tile_layout, &scene_layout]),
            screen: [pl("light", &[&light_layout]), pl("post", &[&post_layout])],
            body,
            light,
            post,
        };

        let pipes = Rc::new(Pipes { kit, device: device.clone(), made: Default::default(), aside, lacks: Cell::new(0), fresh: Cell::new(false) });
        // The browser may work on several at once
        for job in FIRST.map(|i| pipes.start(i)) {
            job.await;
            step(false).await;
        }
        // Even tones: what the grain of tissue comes to on average
        let plain = [noise::plain([1, 1, 1], 0.5), noise::plain([2; 3], 0.5), noise::plain([2; 3], 1.0)].map(|t| texture(&device, &queue, t));
        let shape = texture(&device, &queue, noise::plain([2; 3], 0.0));
        let body_bg = body_group(&device, &body_layout, [&frame, &joints, &marks], &parts, &rep, &plain, &shape);

        let shadow_view = device
            .create_texture(&TextureDescriptor {
                label: Some("shadow"),
                size: Extent3d { width: shadow_size, height: shadow_size, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: DEPTH,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());

        let mut gpu = Gpu {
            gl,
            out_format,
            frame,
            joints,
            marks,
            parts,
            rep,
            body_layout,
            body_bg,
            grain: vec![],
            plain,
            shape,
            tile_bg,
            shadow_size,
            shadow_view,
            lin,
            cmp,
            light_layout,
            post_layout,
            scene_layout,
            pipes,
            sys: (0..systems).map(|_| None).collect(),
            targets: None,
            flip: 0,
            part_data: vec![[Vec4::ZERO; 4]; (PART_ROWS * ROW / 4) as usize],
            device,
            queue,
        };
        if gl {
            gpu.warm_up(step).await;
        }
        gpu
    }

    /// Whether a picture at rest can be refined yet
    pub fn rests(&self) -> bool {
        self.pipes.there(STILL) && self.pipes.there(ACCUMULATE)
    }

    /// The body stands still, so this is wanted now
    pub fn want_rest(&self) {
        let _ = (self.pipes.get(STILL), self.pipes.get(ACCUMULATE));
    }

    /// Something that the last frame did without has arrived
    pub fn fresh(&self) -> bool {
        self.pipes.fresh.take()
    }

    /// Draw one more of the textures that give tissue its grain: seen from afar, the first picture does
    /// without. They are put to use together. `false` when all are there.
    pub fn grain(&mut self) -> bool {
        let make = [noise::fibre, noise::cloud, noise::cells];
        if let Some(f) = make.get(self.grain.len()) {
            self.grain.push(texture(&self.device, &self.queue, f()));
            if self.grain.len() == make.len() {
                self.bind_body();
            }
        }
        self.grain.len() < make.len()
    }

    fn bind_body(&mut self) {
        let grain = if self.grain.len() == self.plain.len() { &self.grain } else { &self.plain[..] };
        self.body_bg = body_group(&self.device, &self.body_layout, [&self.frame, &self.joints, &self.marks], &self.parts, &self.rep, grain, &self.shape);
    }

    /// The fields that turn one body into the other, four half floats for each place
    pub fn set_shape(&mut self, [width, height, depth]: [u32; 3], texels: &[u8]) {
        let size = Extent3d { width, height, depth_or_array_layers: depth };
        let tex = self.device.create_texture(&TextureDescriptor {
            label: Some("shape"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D3,
            format: TextureFormat::Rgba16Float,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.queue.write_texture(
            TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: Origin3d::ZERO, aspect: TextureAspect::All },
            texels,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 8), rows_per_image: Some(height) },
            size,
        );
        let old = std::mem::replace(&mut self.shape, tex.create_view(&Default::default()));
        self.bind_body();
        old.texture().destroy();
    }

    /// The same for a pipeline that comes later: draw next to nothing with all there is by now
    pub fn try_out(&mut self) {
        let Some(s) = self.sys.iter().position(|s| s.is_some()) else { return };
        let (targets, flip, lacks) = (self.targets.take(), self.flip, self.pipes.lacks.get());
        let one = || vec![(s, 0..3)];
        let l = Lists { solid: std::array::from_fn(|_| std::array::from_fn(|_| std::array::from_fn(|_| one()))), ghost: [one(), one()], pulse: [one(), one()], ..Default::default() };
        let (out, frame) = self.nothing();
        self.render(&out, &frame, &l, self.rests(), true, 1, true);
        out.texture().destroy();
        (self.targets, self.flip) = (targets, flip);
        self.pipes.lacks.set(lacks);
    }

    fn nothing(&self) -> (TextureView, Frame) {
        let out = self
            .device
            .create_texture(&TextureDescriptor {
                label: Some("warm up"),
                size: Extent3d { width: 16, height: 16, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: self.out_format,
                usage: TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        (out, Frame { size: Vec4::new(16.0, 16.0, 1.0 / 16.0, 1.0 / 16.0), ..Zeroable::zeroed() })
    }

    /// With WebGL much of the work on a pipeline is put off until it is first used, which would hold up the
    /// first picture without a word. So use each that it needs once, on next to nothing.
    async fn warm_up(&mut self, step: impl AsyncFn(bool)) {
        let (out, frame) = self.nothing();
        // One triangle without any extent, in place of a system that has not arrived yet
        self.grow_system(0, 3, 3);
        let one: Vec<Draw> = vec![(0, 0..3)];
        for i in 0..STEPS[1] {
            let mut l = Lists::default();
            match i {
                0 => {}
                1 => l.shadow[0] = [one.clone(), one.clone()],
                _ => l.solid.iter_mut().for_each(|m| m[i as usize - 2][0] = one.clone()),
            }
            self.render(&out, &frame, &l, false, true, 1, false);
            step(true).await;
        }
        out.texture().destroy();
        self.sys[0] = None;
        self.targets = None;
    }

    pub fn out_format(&self) -> TextureFormat {
        self.out_format
    }

    pub fn shadow_size(&self) -> u32 {
        self.shadow_size
    }

    /// Make room for so many vertices and indices, keeping what is there
    pub fn grow_system(&mut self, s: usize, verts: usize, indices: usize) {
        let (v, i) = (BufferUsages::VERTEX, BufferUsages::INDEX);
        let b = |label: &str, size: usize, usage: BufferUsages| {
            self.device.create_buffer(&BufferDescriptor { label: Some(label), size: (size as u64).next_multiple_of(4).max(16), usage: usage | BufferUsages::COPY_DST | BufferUsages::COPY_SRC, mapped_at_creation: false })
        };
        let new = SysBuffers { vtx: [b("pos", verts * 8, v), b("skin", verts * 8, v), b("surface", verts * 8, v), b("aux", verts * 4, v)], idx: b("index", indices * 4, i) };
        if let Some(old) = &self.sys[s] {
            let mut enc = self.device.create_command_encoder(&Default::default());
            for (from, to) in old.vtx.iter().zip(&new.vtx).chain([(&old.idx, &new.idx)]) {
                enc.copy_buffer_to_buffer(from, 0, to, 0, from.size().min(to.size()));
            }
            self.queue.submit([enc.finish()]);
        }
        self.sys[s] = Some(new);
    }

    /// One stream of a system: position, skin, surface and shade by vertex, or 4 for the indices
    pub fn write_stream(&self, s: usize, stream: usize, first: usize, d: &[u8]) {
        let b = self.sys[s].as_ref().unwrap();
        if !d.is_empty() {
            self.queue.write_buffer(b.vtx.get(stream).unwrap_or(&b.idx), (first * STRIDE[stream]) as u64, d);
        }
    }

    /// Joints, and eight rows of stations
    pub fn write_joints(&self, j: &[Vec4], tracks: &[Vec4]) {
        self.queue.write_buffer(&self.joints, 0, bytemuck::cast_slice(j));
        self.write_rows(PART_ROWS, 8, bytemuck::cast_slice(tracks));
    }

    /// Marked places, as the shader lays them out
    pub fn write_marks(&self, m: &[Vec4]) {
        self.queue.write_buffer(&self.marks, 0, bytemuck::cast_slice(m));
    }

    /// The first `n` parts
    pub fn write_parts(&self, n: usize) {
        let rows = (n as u32 * 4).div_ceil(ROW);
        self.write_rows(0, rows, bytemuck::cast_slice(&self.part_data[..(rows * ROW / 4) as usize]));
    }

    fn write_rows(&self, first: u32, n: u32, bytes: &[u8]) {
        self.queue.write_texture(
            TexelCopyTextureInfo { texture: &self.parts, mip_level: 0, origin: Origin3d { x: 0, y: first, z: 0 }, aspect: TextureAspect::All },
            bytes,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(ROW * 16), rows_per_image: Some(n) },
            Extent3d { width: ROW, height: n, depth_or_array_layers: 1 },
        );
    }

    fn ensure_targets(&mut self, w: u32, h: u32) {
        if self.targets.as_ref().is_some_and(|t| t.size == (w, h)) {
            return;
        }
        let mk = |label: &str, format: TextureFormat, w: u32, h: u32| {
            self.device
                .create_texture(&TextureDescriptor {
                    label: Some(label),
                    size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        };
        let gb = [0, 1, 2, 3].map(|i| mk("gbuffer", GB[i], w, h));
        let depth = mk("depth", DEPTH, w, h);
        let ghost_depth = mk("ghost depth", DEPTH, w, h);
        let hdr = mk("moving", HDR, w, h);
        let now = mk("sample", HDR, w, h);
        let acc = [mk("mean a", HDR, w, h), mk("mean b", HDR, w, h)];
        let mut glow = vec![(mk("glow", HDR, w, h), (w, h))];
        for k in 1..6 {
            let (x, y) = ((w >> k).max(2), (h >> k).max(2));
            glow.push((mk("glow mip", HDR, x, y), (x, y)));
        }
        let ao = mk("occlusion", TextureFormat::R8Unorm, w.div_ceil(2), h.div_ceil(2));
        let light_bg = [&gb[2], &ao].map(|ao| self.device.create_bind_group(&BindGroupDescriptor {
            label: Some("light"),
            layout: &self.light_layout,
            entries: &[
                BindGroupEntry { binding: 0, resource: self.frame.as_entire_binding() },
                BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&gb[0]) },
                BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&gb[1]) },
                BindGroupEntry { binding: 3, resource: BindingResource::TextureView(&gb[2]) },
                BindGroupEntry { binding: 4, resource: BindingResource::TextureView(&gb[3]) },
                BindGroupEntry { binding: 5, resource: BindingResource::TextureView(&self.parts.create_view(&Default::default())) },
                BindGroupEntry { binding: 6, resource: BindingResource::TextureView(&self.shadow_view) },
                BindGroupEntry { binding: 7, resource: BindingResource::Sampler(&self.cmp) },
                BindGroupEntry { binding: 8, resource: BindingResource::TextureView(ao) },
            ],
        }));
        let scene_bg = self.device.create_bind_group(&BindGroupDescriptor { label: Some("scene"), layout: &self.scene_layout, entries: &[BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&gb[2]) }] });
        let post = |a: &TextureView, b: &TextureView, g: &TextureView, core: &TextureView| {
            self.device.create_bind_group(&BindGroupDescriptor {
                label: Some("post"),
                layout: &self.post_layout,
                entries: &[
                    BindGroupEntry { binding: 0, resource: self.frame.as_entire_binding() },
                    BindGroupEntry { binding: 1, resource: BindingResource::TextureView(a) },
                    BindGroupEntry { binding: 2, resource: BindingResource::TextureView(b) },
                    BindGroupEntry { binding: 3, resource: BindingResource::TextureView(g) },
                    BindGroupEntry { binding: 4, resource: BindingResource::Sampler(&self.lin) },
                    BindGroupEntry { binding: 5, resource: BindingResource::TextureView(core) },
                ],
            })
        };
        // glow[1] holds the summed blur; hdr stands in where a slot is unused
        let acc_bg = [post(&now, &acc[1], &hdr, &hdr), post(&now, &acc[0], &hdr, &hdr)];
        let out_bg = [post(&hdr, &acc[0], &glow[1].0, &glow[0].0), post(&hdr, &acc[1], &glow[1].0, &glow[0].0)];
        let down_bg = glow.iter().map(|g| post(&g.0, &hdr, &hdr, &hdr)).collect();
        self.targets = Some(Targets { size: (w, h), gb, depth, ghost_depth, hdr, now, acc, glow, light_bg, ao, scene_bg, acc_bg, out_bg, down_bg });
    }

    /// `half`: 0 for what is stored, 1 for its mirror image. The vertex shader knows it by the instance.
    fn draw(&self, p: &mut RenderPass, list: &[Draw], half: usize) {
        let mut cur = usize::MAX;
        for (s, r) in list {
            let Some(b) = &self.sys[*s] else { continue };
            if cur != *s {
                for k in 0..4 {
                    p.set_vertex_buffer(k as u32, b.vtx[k].slice(..));
                }
                p.set_index_buffer(b.idx.slice(..), IndexFormat::Uint32);
                cur = *s;
            }
            p.draw_indexed(r.clone(), 0, half as u32..half as u32 + 1);
        }
    }

    /// Renders one frame. `sample` accumulates into the still image; otherwise the moving image
    /// is redrawn. With `redraw` false only the overlay and the final composite run.
    pub fn render(&mut self, out: &TextureView, f: &Frame, lists: &Lists, sample: bool, redraw: bool, lights: usize, pulse: bool) {
        let (w, h) = (f.size.x as u32, f.size.y as u32);
        self.ensure_targets(w, h);
        self.queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(f));
        if sample && redraw {
            self.flip ^= 1;
        }
        let t = self.targets.as_ref().unwrap();
        let mut enc = self.device.create_command_encoder(&Default::default());
        fn col(v: &TextureView, load: LoadOp<Color>) -> Option<RenderPassColorAttachment<'_>> {
            Some(RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: None, ops: Operations { load, store: StoreOp::Store } })
        }
        fn dep(v: &TextureView, load: LoadOp<f32>) -> Option<RenderPassDepthStencilAttachment<'_>> {
            Some(RenderPassDepthStencilAttachment { view: v, depth_ops: Some(Operations { load, store: StoreOp::Store }), stencil_ops: None })
        }
        let clear = LoadOp::Clear(Color::TRANSPARENT);
        let pipe = |i: usize| self.pipes.get(i);
        self.pipes.lacks.set(0);
        let ghosts = lists.ghost.iter().any(|l| !l.is_empty()).then(|| (pipe(GHOST_Z), pipe(GHOST)));
        let pulses = pulse.then(|| (pipe(PULSE), pipe(DOWN), pipe(UP)));
        if redraw {
            {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("shadow"), color_attachments: &[], depth_stencil_attachment: dep(&self.shadow_view, LoadOp::Clear(1.0)), ..Default::default() });
                p.set_bind_group(0, &self.body_bg, &[]);
                let s = self.shadow_size as f32;
                for i in 0..lights.max(1) {
                    if lights > 1 {
                        let q = s * 0.5;
                        p.set_viewport((i & 1) as f32 * q, (i >> 1) as f32 * q, q, q, 0.0, 1.0);
                    }
                    p.set_bind_group(1, &self.tile_bg[i], &[]);
                    p.set_pipeline(self.pipes.now(SHADOW));
                    for m in 0..2 {
                        self.draw(&mut p, &lists.shadow[i][m], m);
                    }
                }
            }
            {
                let c = [col(&t.gb[0], clear), col(&t.gb[1], clear), col(&t.gb[2], clear), col(&t.gb[3], clear)];
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("solid"), color_attachments: &c, depth_stencil_attachment: dep(&t.depth, LoadOp::Clear(0.0)), ..Default::default() });
                p.set_bind_group(0, &self.body_bg, &[]);
                for (f, m, d) in [0, 1].into_iter().flat_map(|f| [(f, 0, 0), (f, 0, 1), (f, 1, 0), (f, 1, 1)]) {
                    if !lists.solid[m][d][f].is_empty() {
                        // Until parts can fade they come and go at once
                        let f1 = if self.pipes.there(solid(m, d, f)) { f } else { 0 };
                        p.set_pipeline(self.pipes.now(solid(m, d, f1)));
                        self.draw(&mut p, &lists.solid[m][d][f], m);
                    }
                }
            }
            let dst = if sample { &t.now } else { &t.hdr };
            if !sample {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("occlusion"), color_attachments: &[col(&t.ao, clear)], ..Default::default() });
                p.set_pipeline(self.pipes.now(OCCLUSION));
                p.set_bind_group(0, &t.light_bg[0], &[]);
                p.draw(0..3, 0..1);
            }
            {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("light"), color_attachments: &[col(dst, clear)], ..Default::default() });
                p.set_pipeline(self.pipes.now(if sample { STILL } else { MOVING }));
                p.set_bind_group(0, &t.light_bg[1], &[]);
                p.draw(0..3, 0..1);
            }
            if let Some((Some(depth), Some(ghost))) = ghosts {
                {
                    let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("ghost depth"), color_attachments: &[], depth_stencil_attachment: dep(&t.ghost_depth, LoadOp::Clear(0.0)), ..Default::default() });
                    p.set_bind_group(0, &self.body_bg, &[]);
                    p.set_pipeline(depth);
                    for m in 0..2 {
                        self.draw(&mut p, &lists.ghost[m], m);
                    }
                }
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("ghost"), color_attachments: &[col(dst, LoadOp::Load)], depth_stencil_attachment: dep(&t.ghost_depth, LoadOp::Load), ..Default::default() });
                p.set_bind_group(0, &self.body_bg, &[]);
                p.set_bind_group(1, &self.tile_bg[0], &[]);
                p.set_bind_group(2, &t.scene_bg, &[]);
                p.set_pipeline(ghost);
                for m in 0..2 {
                    self.draw(&mut p, &lists.ghost[m], m);
                }
            }
            if sample {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("accumulate"), color_attachments: &[col(&t.acc[self.flip], clear)], ..Default::default() });
                p.set_pipeline(self.pipes.now(ACCUMULATE));
                p.set_bind_group(0, &t.acc_bg[self.flip], &[]);
                p.draw(0..3, 0..1);
            }
        }
        if let Some((Some(tubes), Some(down), Some(up))) = pulses {
            {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("pulse"), color_attachments: &[col(&t.glow[0].0, clear)], depth_stencil_attachment: dep(&t.depth, LoadOp::Load), ..Default::default() });
                p.set_bind_group(0, &self.body_bg, &[]);
                p.set_pipeline(tubes);
                for m in 0..2 {
                    self.draw(&mut p, &lists.pulse[m], m);
                }
            }
            for k in 1..t.glow.len() {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("glow down"), color_attachments: &[col(&t.glow[k].0, clear)], ..Default::default() });
                p.set_pipeline(down);
                p.set_bind_group(0, &t.down_bg[k - 1], &[]);
                p.draw(0..3, 0..1);
            }
            for k in (1..t.glow.len() - 1).rev() {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("glow up"), color_attachments: &[col(&t.glow[k].0, LoadOp::Load)], ..Default::default() });
                p.set_pipeline(up);
                p.set_bind_group(0, &t.down_bg[k + 1], &[]);
                p.draw(0..3, 0..1);
            }
        }
        {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("final"), color_attachments: &[col(out, clear)], ..Default::default() });
            p.set_pipeline(self.pipes.now(FINAL));
            p.set_bind_group(0, &t.out_bg[self.flip], &[]);
            p.draw(0..3, 0..1);
        }
        self.queue.submit([enc.finish()]);
    }
}
