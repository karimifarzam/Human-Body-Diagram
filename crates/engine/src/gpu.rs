//! Device, pipelines, textures and the passes of one frame.
use crate::noise;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec4};
use std::ops::Range;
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
}

pub struct SysBuffers {
    pub vtx: [Buffer; 4],
    pub idx: Buffer,
}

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

pub struct Gpu {
    pub device: Device,
    pub queue: Queue,
    pub gl: bool,
    out_format: TextureFormat,
    frame: Buffer,
    joints: Buffer,
    parts: Texture,
    body_bg: BindGroup,
    tile_bg: Vec<BindGroup>,
    shadow_size: u32,
    shadow_view: TextureView,
    lin: Sampler,
    cmp: Sampler,
    light_layout: BindGroupLayout,
    post_layout: BindGroupLayout,
    scene_layout: BindGroupLayout,
    solid: [[[RenderPipeline; 2]; 2]; 2],
    shadow: [RenderPipeline; 2],
    ghost_z: [RenderPipeline; 2],
    ghost: [RenderPipeline; 2],
    pulse: [RenderPipeline; 2],
    occlusion: RenderPipeline,
    moving: RenderPipeline,
    still: RenderPipeline,
    accumulate: RenderPipeline,
    down: RenderPipeline,
    up: RenderPipeline,
    fin: RenderPipeline,
    pub sys: Vec<Option<SysBuffers>>,
    targets: Option<Targets>,
    flip: usize,
    pub part_data: Vec<[Vec4; 4]>,
}

/// How often `Gpu::new` calls `step`: quick ones, then slow ones that draw something
pub const STEPS: [u32; 2] = [26, 6];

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

impl Gpu {
    /// Textures and pipelines take a moment, most of all on a phone. `step` is awaited after each, so a
    /// page can show how far it has come. It hears whether the chip was given something to draw.
    pub async fn new(device: Device, queue: Queue, out_format: TextureFormat, gl: bool, shadow_size: u32, systems: usize, step: impl AsyncFn(bool)) -> Gpu {
        let module = |label: &str, src: &str| device.create_shader_module(ShaderModuleDescriptor { label: Some(label), source: ShaderSource::Wgsl(source(gl, src).into()) });
        let body = module("body", include_str!("shaders/body.wgsl"));
        let light = module("light", include_str!("shaders/light.wgsl"));
        let post = module("post", include_str!("shaders/post.wgsl"));

        let uniform = |label: &str, size: u64| device.create_buffer(&BufferDescriptor { label: Some(label), size, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
        let frame = uniform("frame", size_of::<Frame>() as u64);
        let joints = uniform("joints", 136 * 4 * 16);
        let parts = device.create_texture(&TextureDescriptor {
            label: Some("parts"),
            // Four texels a part, then the stations of all tracks
            size: Extent3d { width: 1024, height: 24, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba32Float,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let upload = |label: &str, t: noise::Tex| {
            let d3 = t.size[2] > 1;
            let tex = device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d { width: t.size[0], height: t.size[1], depth_or_array_layers: t.size[2] },
                mip_level_count: t.mips.len() as u32,
                sample_count: 1,
                dimension: if d3 { TextureDimension::D3 } else { TextureDimension::D2 },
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
        };
        let fibre = upload("fibre", noise::fibre());
        step(false).await;
        let cloud = upload("cloud", noise::cloud());
        step(false).await;
        let cells = upload("cells", noise::cells());
        step(false).await;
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
        let (filt, raw) = (TextureSampleType::Float { filterable: true }, TextureSampleType::Float { filterable: false });
        use TextureViewDimension::{D2, D3};
        let layout = |label: &str, e: &[BindGroupLayoutEntry]| device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some(label), entries: e });
        let body_layout = layout("body", &[ubo(0, vf), ubo(1, ShaderStages::VERTEX), tex(2, vf, raw, D2), smp(3, SamplerBindingType::Filtering), tex(4, fs, filt, D2), tex(5, fs, filt, D3), tex(6, fs, filt, D3)]);
        let tile_layout = layout("tile", &[ubo(0, ShaderStages::VERTEX)]);
        let scene_layout = layout("scene", &[tex(0, fs, raw, D2)]);
        let light_layout = layout(
            "light",
            &[ubo(0, vf), tex(1, fs, raw, D2), tex(2, fs, raw, D2), tex(3, fs, raw, D2), tex(4, fs, TextureSampleType::Uint, D2), tex(5, fs, raw, D2), tex(6, fs, TextureSampleType::Depth, D2), smp(7, SamplerBindingType::Comparison), tex(8, fs, raw, D2)],
        );
        let post_layout = layout("post", &[ubo(0, vf), tex(1, fs, filt, D2), tex(2, fs, filt, D2), tex(3, fs, filt, D2), smp(4, SamplerBindingType::Filtering), tex(5, fs, filt, D2)]);

        let body_bg = device.create_bind_group(&BindGroupDescriptor {
            label: Some("body"),
            layout: &body_layout,
            entries: &[
                BindGroupEntry { binding: 0, resource: frame.as_entire_binding() },
                BindGroupEntry { binding: 1, resource: joints.as_entire_binding() },
                BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&parts.create_view(&Default::default())) },
                BindGroupEntry { binding: 3, resource: BindingResource::Sampler(&rep) },
                BindGroupEntry { binding: 4, resource: BindingResource::TextureView(&fibre) },
                BindGroupEntry { binding: 5, resource: BindingResource::TextureView(&cloud) },
                BindGroupEntry { binding: 6, resource: BindingResource::TextureView(&cells) },
            ],
        });
        let tile_bg = (0..4u32)
            .map(|i| {
                let b = uniform("tile", 16);
                queue.write_buffer(&b, 0, bytemuck::bytes_of(&[i, 0, 0, 0]));
                device.create_bind_group(&BindGroupDescriptor { label: None, layout: &tile_layout, entries: &[BindGroupEntry { binding: 0, resource: b.as_entire_binding() }] })
            })
            .collect();

        // Pipelines
        let pl = |label: &str, l: &[&BindGroupLayout]| device.create_pipeline_layout(&PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: &l.iter().map(|x| Some(*x)).collect::<Vec<_>>(), immediate_size: 0 });
        let body_pl = pl("body", &[&body_layout]);
        let shadow_pl = pl("shadow", &[&body_layout, &tile_layout]);
        let ghost_pl = pl("ghost", &[&body_layout, &tile_layout, &scene_layout]);
        let light_pl = pl("light", &[&light_layout]);
        let post_pl = pl("post", &[&post_layout]);
        const A0: [VertexAttribute; 1] = vertex_attr_array![0 => Uint16x4];
        const A1: [VertexAttribute; 2] = vertex_attr_array![1 => Uint8x4, 2 => Unorm8x4];
        const A2: [VertexAttribute; 2] = vertex_attr_array![3 => Snorm16x2, 4 => Uint16x2];
        const A3: [VertexAttribute; 1] = vertex_attr_array![5 => Unorm8x4];
        let vb = |stride: u64, attributes: &'static [VertexAttribute]| Some(VertexBufferLayout { array_stride: stride, step_mode: VertexStepMode::Vertex, attributes });
        let buffers = [vb(8, &A0), vb(8, &A1), vb(8, &A2), vb(4, &A3)];
        let body_pipe = |label: &str, layout: &PipelineLayout, vs: &str, fsm: Option<(&str, &[Option<ColorTargetState>])>, mirror: usize, cull: bool, fade: usize, ds: DepthStencilState| {
            let fading = [("FADE", fade as f64)];
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: VertexState { module: &body, entry_point: Some(vs), compilation_options: PipelineCompilationOptions { constants: &[("MIRROR", mirror as f64)], ..Default::default() }, buffers: &buffers },
                primitive: PrimitiveState { front_face: if mirror == 1 { FrontFace::Cw } else { FrontFace::Ccw }, cull_mode: cull.then_some(Face::Back), ..Default::default() },
                depth_stencil: Some(ds),
                multisample: Default::default(),
                fragment: fsm.map(|(e, t)| FragmentState { module: &body, entry_point: Some(e), compilation_options: PipelineCompilationOptions { constants: &fading, ..Default::default() }, targets: t }),
                multiview_mask: None,
                cache: None,
            })
        };
        let ds = |write: bool, c: CompareFunction| DepthStencilState { format: DEPTH, depth_write_enabled: Some(write), depth_compare: Some(c), stencil: Default::default(), bias: Default::default() };
        let gbt: Vec<Option<ColorTargetState>> = GB.iter().map(|f| Some(ColorTargetState { format: *f, blend: None, write_mask: ColorWrites::ALL })).collect();
        let premul = [Some(ColorTargetState { format: HDR, blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: ColorWrites::COLOR })];
        let one = BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
        let add = [Some(ColorTargetState { format: HDR, blend: Some(BlendState { color: one, alpha: one }), write_mask: ColorWrites::ALL })];
        let mut made = vec![];
        for i in 0..8 {
            // Left or right half, culled or not, fading or not
            made.push(body_pipe("solid", &body_pl, "vs", Some(("fs", &gbt)), i >> 2, i & 2 == 0, i & 1, ds(true, CompareFunction::GreaterEqual)));
            step(false).await;
        }
        for i in 0..8 {
            let m = i & 1;
            made.push(match i >> 1 {
                0 => body_pipe("shadow", &shadow_pl, "vs_shadow", None, m, false, 0, ds(true, CompareFunction::Less)),
                1 => body_pipe("ghost depth", &body_pl, "vs", None, m, false, 0, ds(true, CompareFunction::Greater)),
                2 => body_pipe("ghost", &ghost_pl, "vs", Some(("fs_ghost", &premul)), m, false, 0, ds(false, CompareFunction::Equal)),
                _ => body_pipe("pulse", &body_pl, "vs_pulse", Some(("fs_pulse", &add)), m, true, 0, ds(false, CompareFunction::GreaterEqual)),
            });
            step(false).await;
        }
        let mut made = made.into_iter();
        let mut two = || [0, 1].map(|_| made.next().unwrap());
        let solid = [0, 1].map(|_| [0, 1].map(|_| two()));
        let [shadow, ghost_z, ghost, pulse] = [0; 4].map(|_| two());
        let screen = |label: &str, m: &ShaderModule, layout: &PipelineLayout, e: &str, format: TextureFormat, blend: Option<BlendState>| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: VertexState { module: m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState { module: m, entry_point: Some(e), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format, blend, write_mask: ColorWrites::ALL })] }),
                multiview_mask: None,
                cache: None,
            })
        };
        let occlusion = screen("occlusion", &light, &light_pl, "fs_ao", TextureFormat::R8Unorm, None);
        step(false).await;
        let moving = screen("moving", &light, &light_pl, "fs_moving", HDR, None);
        step(false).await;
        let still = screen("still", &light, &light_pl, "fs_still", HDR, None);
        step(false).await;
        let accumulate = screen("accumulate", &post, &post_pl, "fs_accumulate", HDR, None);
        step(false).await;
        let down = screen("down", &post, &post_pl, "fs_down", HDR, None);
        step(false).await;
        let up = screen("up", &post, &post_pl, "fs_down", HDR, Some(BlendState { color: one, alpha: one }));
        step(false).await;
        let fin = screen("final", &post, &post_pl, "fs_final", out_format, None);
        step(false).await;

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
            parts,
            body_bg,
            tile_bg,
            shadow_size,
            shadow_view,
            lin,
            cmp,
            light_layout,
            post_layout,
            scene_layout,
            solid,
            shadow,
            ghost_z,
            ghost,
            pulse,
            occlusion,
            moving,
            still,
            accumulate,
            down,
            up,
            fin,
            sys: (0..systems).map(|_| None).collect(),
            targets: None,
            flip: 0,
            part_data: vec![[Vec4::ZERO; 4]; 4096],
            device,
            queue,
        };
        gpu.warm_up(step).await;
        gpu
    }

    /// Drivers put off much of the work on a pipeline until it is first used, which would hold up the
    /// first picture without a word. So use each that it needs once, on next to nothing.
    async fn warm_up(&mut self, step: impl AsyncFn(bool)) {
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
        let frame = Frame { size: Vec4::new(16.0, 16.0, 1.0 / 16.0, 1.0 / 16.0), ..Zeroable::zeroed() };
        // One triangle without any extent, in place of a system that has not arrived yet
        self.alloc_system(0, 3, 3);
        let one: Vec<Draw> = vec![(0, 0..3)];
        for i in 0..6 {
            let mut l = Lists::default();
            match i {
                0 => {}
                1 => l.shadow[0] = [one.clone(), one.clone()],
                _ => l.solid.iter_mut().for_each(|m| m[(i - 2) >> 1][i & 1] = one.clone()),
            }
            self.render(&out, &frame, &l, false, true, 1, false);
            step(true).await;
        }
        self.sys[0] = None;
        self.targets = None;
    }

    pub fn out_format(&self) -> TextureFormat {
        self.out_format
    }

    pub fn shadow_size(&self) -> u32 {
        self.shadow_size
    }

    pub fn alloc_system(&mut self, s: usize, verts: usize, indices: usize) {
        let b = |label: &str, size: usize, usage: BufferUsages| self.device.create_buffer(&BufferDescriptor { label: Some(label), size: (size as u64).next_multiple_of(4).max(16), usage: usage | BufferUsages::COPY_DST, mapped_at_creation: false });
        let v = BufferUsages::VERTEX;
        self.sys[s] = Some(SysBuffers { vtx: [b("pos", verts * 8, v), b("skin", verts * 8, v), b("surface", verts * 8, v), b("aux", verts * 4, v)], idx: b("index", indices * 4, BufferUsages::INDEX) });
    }

    pub fn write_vertices(&self, s: usize, first: usize, streams: [&[u8]; 4]) {
        let b = self.sys[s].as_ref().unwrap();
        for (k, d) in streams.iter().enumerate() {
            if !d.is_empty() {
                self.queue.write_buffer(&b.vtx[k], (first * [8, 8, 8, 4][k]) as u64, d);
            }
        }
    }

    pub fn write_indices(&self, s: usize, first: usize, d: &[u8]) {
        self.queue.write_buffer(&self.sys[s].as_ref().unwrap().idx, first as u64 * 4, d);
    }

    /// Joints, and eight rows of stations
    pub fn write_joints(&self, j: &[Vec4], tracks: &[Vec4]) {
        self.queue.write_buffer(&self.joints, 0, bytemuck::cast_slice(j));
        self.write_rows(16, 8, bytemuck::cast_slice(tracks));
    }

    pub fn write_parts(&self) {
        self.write_rows(0, 16, bytemuck::cast_slice(&self.part_data));
    }

    fn write_rows(&self, first: u32, n: u32, bytes: &[u8]) {
        self.queue.write_texture(
            TexelCopyTextureInfo { texture: &self.parts, mip_level: 0, origin: Origin3d { x: 0, y: first, z: 0 }, aspect: TextureAspect::All },
            bytes,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(1024 * 16), rows_per_image: Some(n) },
            Extent3d { width: 1024, height: n, depth_or_array_layers: 1 },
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

    fn draw(&self, p: &mut RenderPass, list: &[Draw]) {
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
            p.draw_indexed(r.clone(), 0, 0..1);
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
        let has_ghost = lists.ghost.iter().any(|l| !l.is_empty());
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
                    for m in 0..2 {
                        p.set_pipeline(&self.shadow[m]);
                        self.draw(&mut p, &lists.shadow[i][m]);
                    }
                }
            }
            {
                let c = [col(&t.gb[0], clear), col(&t.gb[1], clear), col(&t.gb[2], clear), col(&t.gb[3], clear)];
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("solid"), color_attachments: &c, depth_stencil_attachment: dep(&t.depth, LoadOp::Clear(0.0)), ..Default::default() });
                p.set_bind_group(0, &self.body_bg, &[]);
                for (f, m, d) in [0, 1].into_iter().flat_map(|f| [(f, 0, 0), (f, 0, 1), (f, 1, 0), (f, 1, 1)]) {
                    if !lists.solid[m][d][f].is_empty() {
                        p.set_pipeline(&self.solid[m][d][f]);
                        self.draw(&mut p, &lists.solid[m][d][f]);
                    }
                }
            }
            let dst = if sample { &t.now } else { &t.hdr };
            if !sample {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("occlusion"), color_attachments: &[col(&t.ao, clear)], ..Default::default() });
                p.set_pipeline(&self.occlusion);
                p.set_bind_group(0, &t.light_bg[0], &[]);
                p.draw(0..3, 0..1);
            }
            {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("light"), color_attachments: &[col(dst, clear)], ..Default::default() });
                p.set_pipeline(if sample { &self.still } else { &self.moving });
                p.set_bind_group(0, &t.light_bg[1], &[]);
                p.draw(0..3, 0..1);
            }
            if has_ghost {
                {
                    let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("ghost depth"), color_attachments: &[], depth_stencil_attachment: dep(&t.ghost_depth, LoadOp::Clear(0.0)), ..Default::default() });
                    p.set_bind_group(0, &self.body_bg, &[]);
                    for m in 0..2 {
                        p.set_pipeline(&self.ghost_z[m]);
                        self.draw(&mut p, &lists.ghost[m]);
                    }
                }
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("ghost"), color_attachments: &[col(dst, LoadOp::Load)], depth_stencil_attachment: dep(&t.ghost_depth, LoadOp::Load), ..Default::default() });
                p.set_bind_group(0, &self.body_bg, &[]);
                p.set_bind_group(1, &self.tile_bg[0], &[]);
                p.set_bind_group(2, &t.scene_bg, &[]);
                for m in 0..2 {
                    p.set_pipeline(&self.ghost[m]);
                    self.draw(&mut p, &lists.ghost[m]);
                }
            }
            if sample {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("accumulate"), color_attachments: &[col(&t.acc[self.flip], clear)], ..Default::default() });
                p.set_pipeline(&self.accumulate);
                p.set_bind_group(0, &t.acc_bg[self.flip], &[]);
                p.draw(0..3, 0..1);
            }
        }
        if pulse {
            {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("pulse"), color_attachments: &[col(&t.glow[0].0, clear)], depth_stencil_attachment: dep(&t.depth, LoadOp::Load), ..Default::default() });
                p.set_bind_group(0, &self.body_bg, &[]);
                for m in 0..2 {
                    p.set_pipeline(&self.pulse[m]);
                    self.draw(&mut p, &lists.pulse[m]);
                }
            }
            for k in 1..t.glow.len() {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("glow down"), color_attachments: &[col(&t.glow[k].0, clear)], ..Default::default() });
                p.set_pipeline(&self.down);
                p.set_bind_group(0, &t.down_bg[k - 1], &[]);
                p.draw(0..3, 0..1);
            }
            for k in (1..t.glow.len() - 1).rev() {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("glow up"), color_attachments: &[col(&t.glow[k].0, LoadOp::Load)], ..Default::default() });
                p.set_pipeline(&self.up);
                p.set_bind_group(0, &t.down_bg[k + 1], &[]);
                p.draw(0..3, 0..1);
            }
        }
        {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("final"), color_attachments: &[col(out, clear)], ..Default::default() });
            p.set_pipeline(&self.fin);
            p.set_bind_group(0, &t.out_bg[self.flip], &[]);
            p.draw(0..3, 0..1);
        }
        self.queue.submit([enc.finish()]);
    }
}
